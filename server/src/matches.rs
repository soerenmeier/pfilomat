//! The matches: what the device typed, and what the webui reads from it
//!
//! A device sends a whole match whenever it changed (settings, players,
//! every input with its time), the server keeps it as it came. The clock
//! of a device can be off, so the server also notes when it first got the
//! match and each input (`received_at`); the webui shows those. Legs, visits
//! and stats are made from the inputs when they are read
//! (`pfilomat_core::replay`), so nothing derived can get out of date.
//!
//! A device can only delete a match before a leg was won; after that the
//! players count on it. An admin can archive a match instead: it stays but
//! is left out of the stats and lists, only admins can still open it.
//!
//! Guests have no login: the device makes them with an id of its own and
//! sends their name with the match. An admin can turn a guest into a user
//! (or give their matches to one); the guest is then remembered as merged,
//! so a match the device still sends with the guest goes to the user.

use std::collections::HashMap;

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use pfilomat_core::{Game, GameKind, Input, Settings, Stats, replay};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::db::{Db, add_columns, now};
use crate::devices::{DeviceAuth, Reader};
use crate::error::{Error, Result};
mod read;
pub use read::WeekWinner;

use crate::users::{
	Admin, Authed, CheckedUser, NewUser, Users, check_name, insert_user,
};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS guests (
	-- made by the device
	id TEXT PRIMARY KEY,
	name TEXT NOT NULL,
	device_id INTEGER REFERENCES devices(id) ON DELETE SET NULL,
	created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS matches (
	-- made by the device
	id TEXT PRIMARY KEY,
	device_id INTEGER REFERENCES devices(id) ON DELETE SET NULL,
	-- what is played: x01
	game TEXT NOT NULL DEFAULT 'x01',
	start INTEGER NOT NULL,
	double_out INTEGER NOT NULL,
	-- milliseconds, the clock of the device
	started_at INTEGER NOT NULL,
	-- seconds, when the server first got it
	received_at INTEGER NOT NULL DEFAULT 0,
	ended INTEGER NOT NULL DEFAULT 0,
	-- seconds, when the server got the last change
	updated_at INTEGER NOT NULL,
	-- left out of the stats and lists, by an admin
	archived INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS match_players (
	match_id TEXT NOT NULL REFERENCES matches(id) ON DELETE CASCADE,
	-- the throwing order
	position INTEGER NOT NULL,
	user_id INTEGER REFERENCES users(id),
	guest_id TEXT REFERENCES guests(id),
	PRIMARY KEY (match_id, position),
	CHECK ((user_id IS NULL) != (guest_id IS NULL))
);

-- guests that became a user
CREATE TABLE IF NOT EXISTS merged_guests (
	guest_id TEXT PRIMARY KEY,
	user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
	name TEXT NOT NULL,
	merged_at INTEGER NOT NULL
);

-- everything typed on the device, in order, undos included
CREATE TABLE IF NOT EXISTS inputs (
	match_id TEXT NOT NULL REFERENCES matches(id) ON DELETE CASCADE,
	seq INTEGER NOT NULL,
	-- dart, undo, nextLeg, end
	kind TEXT NOT NULL,
	segment INTEGER,
	mult INTEGER,
	-- milliseconds, the clock of the device
	at INTEGER NOT NULL,
	-- seconds, when the server first got it
	received_at INTEGER NOT NULL DEFAULT 0,
	PRIMARY KEY (match_id, seq)
);
";

/// Columns added after the first release, for databases made before
fn migrate(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
	let added = add_columns(
		conn,
		&[
			("matches", "game", "TEXT NOT NULL DEFAULT 'x01'"),
			("matches", "received_at", "INTEGER NOT NULL DEFAULT 0"),
			("inputs", "received_at", "INTEGER NOT NULL DEFAULT 0"),
			("matches", "archived", "INTEGER NOT NULL DEFAULT 0"),
		],
	)?;
	// the server didn't note it before: the device's start when its clock
	// looks right (after 2024, not after the last change), else the last
	// change
	if added.contains(&("matches", "received_at")) {
		conn.execute_batch(
			"UPDATE matches SET received_at = CASE \
			 WHEN started_at / 1000 BETWEEN 1704067200 AND updated_at \
			 THEN started_at / 1000 ELSE updated_at END",
		)?;
	}
	// the device's time, but not before the match nor after its last change
	if added.contains(&("inputs", "received_at")) {
		conn.execute_batch(
			"UPDATE inputs SET received_at = (SELECT \
			 MAX(m.received_at, MIN(m.updated_at, inputs.at / 1000)) \
			 FROM matches m WHERE m.id = inputs.match_id)",
		)?;
	}
	Ok(())
}

const MAX_PLAYERS: usize = 8;
/// a long evening of legs, far more than one match needs
const MAX_INPUTS: usize = 20_000;
const MAX_ID_LEN: usize = 64;

/// A player of a match
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayerRef {
	User(i64),
	Guest(String),
}

impl PlayerRef {
	/// `u3` or `g<id>`, for urls
	fn key(&self) -> String {
		match self {
			Self::User(id) => format!("u{id}"),
			Self::Guest(id) => format!("g{id}"),
		}
	}

	fn parse(key: &str) -> Result<Self> {
		match key.split_at_checked(1) {
			Some(("u", id)) => {
				Ok(Self::User(id.parse().map_err(|_| Error::NotFound)?))
			}
			Some(("g", id)) if !id.is_empty() => Ok(Self::Guest(id.into())),
			_ => Err(Error::NotFound),
		}
	}
}

/// An input with the time it was typed
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Timed {
	#[serde(flatten)]
	pub input: Input,
	/// milliseconds, the clock of the device
	pub at: i64,
	/// seconds, when the server first got it; the device doesn't set it
	#[serde(rename = "receivedAt", skip_deserializing)]
	pub received_at: i64,
}

/// A match as the device sends it
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncMatch {
	settings: Settings,
	/// milliseconds
	started_at: i64,
	players: Vec<SyncPlayer>,
	inputs: Vec<Timed>,
}

/// A player of a match as the device sends it, and gets the open match
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum SyncPlayer {
	User(i64),
	Guest { id: String, name: String },
}

/// A stored match
#[derive(Debug, Clone)]
struct Stored {
	id: String,
	settings: Settings,
	/// milliseconds, the clock of the device
	started_at: i64,
	/// seconds, the clock of the server
	received_at: i64,
	archived: bool,
	players: Vec<PlayerRef>,
	inputs: Vec<Timed>,
}

impl Stored {
	fn game(&self) -> Option<Game> {
		let inputs: Vec<Input> = self.inputs.iter().map(|t| t.input).collect();
		replay(self.settings, self.players.len(), &inputs).ok()
	}

	/// Whether `m` is this match with the same players and inputs, maybe
	/// more of them
	fn goes_on_with(&self, m: &SyncMatch) -> bool {
		let same_players = self.players.len() == m.players.len()
			&& self.players.iter().zip(&m.players).all(|p| match p {
				(PlayerRef::User(a), SyncPlayer::User(b)) => a == b,
				(PlayerRef::Guest(a), SyncPlayer::Guest { id, .. }) => a == id,
				// a guest an admin turned into a user
				(PlayerRef::User(_), SyncPlayer::Guest { .. }) => true,
				_ => false,
			});
		self.settings == m.settings
			&& self.started_at == m.started_at
			&& same_players
			&& self.inputs.len() <= m.inputs.len()
			&& self
				.inputs
				.iter()
				.zip(&m.inputs)
				.all(|(a, b)| a.input == b.input && a.at == b.at)
	}
}

#[derive(Clone)]
pub struct Matches {
	db: Db,
}

/// "one match", "3 matches"
pub fn in_games(n: i64) -> String {
	if n == 1 {
		"one match".into()
	} else {
		format!("{n} matches")
	}
}

fn check_id(id: &str) -> Result<()> {
	let ok = !id.is_empty()
		&& id.len() <= MAX_ID_LEN
		&& id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
	if ok {
		Ok(())
	} else {
		Err(Error::Invalid("invalid id".into()))
	}
}

impl Matches {
	pub fn new(db: Db) -> Self {
		migrate(&db.conn()).expect("could not migrate the tables");
		Self { db }
	}

	/// Stores the match as the device sent it, replaces what was there
	fn sync(&self, device_id: i64, id: &str, m: &SyncMatch) -> Result<()> {
		check_id(id)?;
		if m.players.is_empty() || m.players.len() > MAX_PLAYERS {
			return Err(Error::Invalid(format!("1 to {MAX_PLAYERS} players")));
		}
		if m.inputs.len() > MAX_INPUTS {
			return Err(Error::Invalid("too many inputs".into()));
		}
		let inputs: Vec<Input> = m.inputs.iter().map(|t| t.input).collect();
		let game = replay(m.settings, m.players.len(), &inputs)
			.map_err(|e| Error::Invalid(e.to_string()))?;
		// once a leg was won the match counts: it can only go on, else a
		// device could take it back by sending it empty and deleting it
		if let Some(old) = self.load(Some(id))?.pop()
			&& old.game().is_some_and(|g| g.won_a_leg())
			&& !old.goes_on_with(m)
		{
			return Err(Error::Invalid(
				"A leg is already won, the match can only go on".into(),
			));
		}

		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		let owner: Option<Option<i64>> = tx
			.query_row(
				"SELECT device_id FROM matches WHERE id = ?",
				[id],
				|r| r.get(0),
			)
			.optional()?;
		// only the device that started a match changes it
		if owner.is_some_and(|o| o != Some(device_id)) {
			return Err(Error::Forbidden);
		}

		let now = now();
		tx.execute(
			"INSERT INTO matches (id, device_id, game, start, double_out, \
			 started_at, received_at, ended, updated_at) \
			 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (id) DO UPDATE SET \
			 game = excluded.game, start = excluded.start, \
			 double_out = excluded.double_out, \
			 started_at = excluded.started_at, ended = excluded.ended, \
			 updated_at = excluded.updated_at",
			params![
				id,
				device_id,
				m.settings.game.as_str(),
				m.settings.start,
				m.settings.double_out,
				m.started_at,
				now,
				game.ended,
				now
			],
		)?;

		tx.execute("DELETE FROM match_players WHERE match_id = ?", [id])?;
		let mut seen = Vec::new();
		for (pos, p) in m.players.iter().enumerate() {
			let (user, guest) = match p {
				SyncPlayer::User(uid) => {
					let exists = tx
						.query_row(
							"SELECT 1 FROM users WHERE id = ?",
							[uid],
							|_| Ok(()),
						)
						.optional()?
						.is_some();
					if !exists {
						return Err(Error::Invalid("unknown user".into()));
					}
					(Some(*uid), None)
				}
				SyncPlayer::Guest { id: gid, name } => {
					check_id(gid)?;
					let merged: Option<i64> = tx
						.query_row(
							"SELECT user_id FROM merged_guests \
							 WHERE guest_id = ?",
							[gid],
							|r| r.get(0),
						)
						.optional()?;
					match merged {
						Some(uid) => (Some(uid), None),
						None => {
							upsert_guest(&tx, device_id, gid, name)?;
							(None, Some(gid.clone()))
						}
					}
				}
			};
			let key = (user, guest.clone());
			if seen.contains(&key) {
				return Err(Error::Invalid("a player twice".into()));
			}
			seen.push(key);
			tx.execute(
				"INSERT INTO match_players \
				 (match_id, position, user_id, guest_id) VALUES (?, ?, ?, ?)",
				params![id, pos as i64, user, guest],
			)?;
		}

		// the inputs the server had keep the time they first came
		let before: Vec<Timed> = {
			let mut stmt = tx.prepare(
				"SELECT kind, segment, mult, at, received_at FROM inputs \
				 WHERE match_id = ? ORDER BY seq",
			)?;
			stmt.query_map([id], |r| input_row(r, 0))?
				.collect::<rusqlite::Result<_>>()?
		};
		tx.execute("DELETE FROM inputs WHERE match_id = ?", [id])?;
		{
			let mut stmt = tx.prepare(
				"INSERT INTO inputs \
				 (match_id, seq, kind, segment, mult, at, received_at) \
				 VALUES (?, ?, ?, ?, ?, ?, ?)",
			)?;
			for (seq, t) in m.inputs.iter().enumerate() {
				let (kind, segment, mult) = match t.input {
					Input::Dart { segment, mult } => {
						("dart", Some(segment), Some(mult))
					}
					Input::Undo => ("undo", None, None),
					Input::NextLeg => ("nextLeg", None, None),
					Input::End => ("end", None, None),
				};
				let received = match before.get(seq) {
					Some(b) if b.input == t.input && b.at == t.at => {
						b.received_at
					}
					_ => now,
				};
				stmt.execute(params![
					id, seq as i64, kind, segment, mult, t.at, received
				])?;
			}
		}
		tx.commit()?;
		Ok(())
	}

	/// The device takes a match back ("Delete game"), only until a leg
	/// was won: then it counts, an admin can still archive it
	fn remove(&self, device_id: i64, id: &str) -> Result<()> {
		let owner: Option<Option<i64>> = self
			.db
			.conn()
			.query_row(
				"SELECT device_id FROM matches WHERE id = ?",
				[id],
				|r| r.get(0),
			)
			.optional()?;
		if owner != Some(Some(device_id)) {
			return Err(Error::NotFound);
		}
		let won = self
			.load(Some(id))?
			.first()
			.and_then(Stored::game)
			.is_some_and(|g| g.won_a_leg());
		if won {
			return Err(Error::Invalid(
				"A leg is already won, the match can only be ended".into(),
			));
		}
		self.db.conn().execute(
			"DELETE FROM matches WHERE id = ? AND device_id = ?",
			params![id, device_id],
		)?;
		Ok(())
	}

	/// The newest match of the device that didn't end, so the device can
	/// go on with it after a restart
	fn open(&self, device_id: i64) -> Result<Option<Stored>> {
		let id: Option<String> = self
			.db
			.conn()
			.query_row(
				"SELECT id FROM matches WHERE device_id = ? AND ended = 0 \
				 AND archived = 0 \
				 ORDER BY received_at DESC, started_at DESC LIMIT 1",
				[device_id],
				|r| r.get(0),
			)
			.optional()?;
		let Some(id) = id else { return Ok(None) };
		Ok(self.load(Some(&id))?.into_iter().next())
	}

	fn archive(&self, id: &str, archived: bool) -> Result<()> {
		let n = self.db.conn().execute(
			"UPDATE matches SET archived = ? WHERE id = ?",
			params![archived, id],
		)?;
		if n == 0 {
			return Err(Error::NotFound);
		}
		Ok(())
	}

	fn guests(&self) -> Result<Vec<Guest>> {
		let conn = self.db.conn();
		let mut stmt =
			conn.prepare("SELECT id, name FROM guests ORDER BY created_at")?;
		let guests = stmt
			.query_map([], |r| {
				Ok(Guest {
					id: r.get(0)?,
					name: r.get(1)?,
				})
			})?
			.collect::<rusqlite::Result<_>>()?;
		Ok(guests)
	}

	fn add_guest(&self, device_id: i64, g: &Guest) -> Result<()> {
		check_id(&g.id)?;
		let conn = self.db.conn();
		let merged = conn
			.query_row(
				"SELECT 1 FROM merged_guests WHERE guest_id = ?",
				[&g.id],
				|_| Ok(()),
			)
			.optional()?
			.is_some();
		if merged {
			return Ok(());
		}
		upsert_guest(&conn, device_id, &g.id, &g.name)
	}

	fn admin_guests(&self) -> Result<Vec<AdminGuest>> {
		let conn = self.db.conn();
		let mut stmt = conn.prepare(
			"SELECT g.id, g.name, g.created_at, \
			 (SELECT COUNT(*) FROM match_players p WHERE p.guest_id = g.id) \
			 FROM guests g ORDER BY g.name",
		)?;
		let guests = stmt
			.query_map([], |r| {
				Ok(AdminGuest {
					id: r.get(0)?,
					name: r.get(1)?,
					created_at: r.get(2)?,
					matches: r.get(3)?,
				})
			})?
			.collect::<rusqlite::Result<_>>()?;
		Ok(guests)
	}

	/// Gives every match of the guest to the user, returns how many
	fn merge_guest(&self, guest_id: &str, user_id: i64) -> Result<i64> {
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		let n = merge_guest_in(&tx, guest_id, user_id)?;
		tx.commit()?;
		Ok(n)
	}

	/// The guest becomes a new user, both or nothing: a user without the
	/// guest's matches would block making it again (the username is taken)
	fn guest_to_user(
		&self,
		guest_id: &str,
		user: &CheckedUser,
	) -> Result<(i64, i64)> {
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		// without the guest the merge fails and the user is rolled back
		let user_id = insert_user(&tx, user)?;
		let n = merge_guest_in(&tx, guest_id, user_id)?;
		tx.commit()?;
		Ok((user_id, n))
	}

	/// Every match with its players and inputs, oldest first
	fn load(&self, only: Option<&str>) -> Result<Vec<Stored>> {
		self.load_where(only, None)
	}

	/// Like `load`, only `only` and the matches received since `since`
	/// (seconds), so a poll of the week doesn't read the whole history
	fn load_where(
		&self,
		only: Option<&str>,
		since: Option<i64>,
	) -> Result<Vec<Stored>> {
		let conn = self.db.conn();
		let mut matches: Vec<Stored> = {
			let mut stmt = conn.prepare(
				"SELECT id, game, start, double_out, started_at, \
				 received_at, archived FROM matches \
				 WHERE (?1 IS NULL OR id = ?1) \
				 AND (?2 IS NULL OR received_at >= ?2) \
				 ORDER BY received_at, started_at",
			)?;
			stmt.query_map(params![only, since], |r| {
				let game: String = r.get(1)?;
				Ok(Stored {
					id: r.get(0)?,
					settings: Settings {
						// only kinds this version knows were stored
						game: GameKind::parse(&game).unwrap_or_default(),
						start: r.get(2)?,
						double_out: r.get(3)?,
					},
					started_at: r.get(4)?,
					received_at: r.get(5)?,
					archived: r.get(6)?,
					players: vec![],
					inputs: vec![],
				})
			})?
			.collect::<rusqlite::Result<_>>()?
		};
		let index: HashMap<String, usize> = matches
			.iter()
			.enumerate()
			.map(|(i, m)| (m.id.clone(), i))
			.collect();

		let mut stmt = conn.prepare(
			"SELECT match_id, user_id, guest_id FROM match_players \
			 WHERE (?1 IS NULL OR match_id = ?1) AND (?2 IS NULL OR \
			 match_id IN (SELECT id FROM matches WHERE received_at >= ?2)) \
			 ORDER BY match_id, position",
		)?;
		let rows = stmt.query_map(params![only, since], |r| {
			let user: Option<i64> = r.get(1)?;
			let guest: Option<String> = r.get(2)?;
			Ok((
				r.get::<_, String>(0)?,
				match (user, guest) {
					(Some(u), _) => PlayerRef::User(u),
					(None, g) => PlayerRef::Guest(g.unwrap_or_default()),
				},
			))
		})?;
		for row in rows {
			let (mid, p) = row?;
			if let Some(&i) = index.get(&mid) {
				matches[i].players.push(p);
			}
		}

		let mut stmt = conn.prepare(
			"SELECT match_id, kind, segment, mult, at, received_at \
			 FROM inputs WHERE (?1 IS NULL OR match_id = ?1) AND (?2 IS NULL \
			 OR match_id IN (SELECT id FROM matches WHERE received_at >= ?2)) \
			 ORDER BY match_id, seq",
		)?;
		let rows = stmt.query_map(params![only, since], |r| {
			Ok((r.get::<_, String>(0)?, input_row(r, 1)?))
		})?;
		for row in rows {
			let (mid, t) = row?;
			if let Some(&i) = index.get(&mid) {
				matches[i].inputs.push(t);
			}
		}
		Ok(matches)
	}
}

/// An input from the columns kind, segment, mult, at, received_at,
/// starting at `first`
fn input_row(r: &rusqlite::Row, first: usize) -> rusqlite::Result<Timed> {
	let kind: String = r.get(first)?;
	let input = match kind.as_str() {
		"dart" => Input::Dart {
			segment: r.get(first + 1)?,
			mult: r.get(first + 2)?,
		},
		"undo" => Input::Undo,
		"nextLeg" => Input::NextLeg,
		_ => Input::End,
	};
	Ok(Timed {
		input,
		at: r.get(first + 3)?,
		received_at: r.get(first + 4)?,
	})
}

/// Gives every match of the guest to the user in the transaction
fn merge_guest_in(
	tx: &rusqlite::Transaction,
	guest_id: &str,
	user_id: i64,
) -> Result<i64> {
	let name: String = tx
		.query_row("SELECT name FROM guests WHERE id = ?", [guest_id], |r| {
			r.get(0)
		})
		.optional()?
		.ok_or(Error::NotFound)?;
	let user = tx
		.query_row("SELECT 1 FROM users WHERE id = ?", [user_id], |_| Ok(()))
		.optional()?;
	if user.is_none() {
		return Err(Error::NotFound);
	}
	// a match can't have the same player twice
	let together: i64 = tx.query_row(
		"SELECT COUNT(*) FROM match_players a JOIN match_players b \
		 ON a.match_id = b.match_id \
		 WHERE a.guest_id = ? AND b.user_id = ?",
		params![guest_id, user_id],
		|r| r.get(0),
	)?;
	if together > 0 {
		let games = in_games(together);
		return Err(Error::Invalid(format!(
			"{name} already played in {games} with this user, that \
			 wouldn't add up"
		)));
	}
	let n = tx.execute(
		"UPDATE match_players SET user_id = ?, guest_id = NULL \
		 WHERE guest_id = ?",
		params![user_id, guest_id],
	)?;
	tx.execute(
		"INSERT INTO merged_guests (guest_id, user_id, name, merged_at) \
		 VALUES (?, ?, ?, ?)",
		params![guest_id, user_id, name, now()],
	)?;
	tx.execute("DELETE FROM guests WHERE id = ?", [guest_id])?;
	Ok(n as i64)
}

/// A device only renames its own guests, the others are shared to play
fn upsert_guest(
	conn: &rusqlite::Connection,
	device_id: i64,
	id: &str,
	name: &str,
) -> Result<()> {
	conn.execute(
		"INSERT INTO guests (id, name, device_id, created_at) \
		 VALUES (?, ?, ?, ?) ON CONFLICT (id) DO UPDATE SET \
		 name = excluded.name WHERE guests.device_id = excluded.device_id",
		params![id, check_name(name)?, device_id, now()],
	)?;
	Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guest {
	pub id: String,
	pub name: String,
}

// ---------- the device ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DevicePlayer {
	id: i64,
	name: String,
	avatar: Option<i64>,
}

#[derive(Debug, Serialize)]
struct DevicePlayers {
	users: Vec<DevicePlayer>,
	guests: Vec<Guest>,
}

/// Who can play: the users and the guests made so far
async fn device_players(
	State(state): State<AppState>,
	_device: DeviceAuth,
) -> Result<Json<DevicePlayers>> {
	let users = state
		.users
		.all()?
		.into_iter()
		.map(|u| DevicePlayer {
			id: u.id,
			name: u.name,
			avatar: u.avatar,
		})
		.collect();
	Ok(Json(DevicePlayers {
		users,
		guests: state.matches.guests()?,
	}))
}

async fn device_guest(
	State(matches): State<Matches>,
	device: DeviceAuth,
	Json(guest): Json<Guest>,
) -> Result<Json<serde_json::Value>> {
	matches.add_guest(device.device_id, &guest)?;
	Ok(Json(serde_json::json!({})))
}

async fn device_sync(
	State(matches): State<Matches>,
	device: DeviceAuth,
	Path(id): Path<String>,
	Json(m): Json<SyncMatch>,
) -> Result<Json<serde_json::Value>> {
	matches.sync(device.device_id, &id, &m)?;
	Ok(Json(serde_json::json!({})))
}

/// Like the device sends it, with the id
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenMatch {
	id: String,
	settings: Settings,
	/// milliseconds, the clock of the device
	started_at: i64,
	players: Vec<SyncPlayer>,
	inputs: Vec<Timed>,
}

/// The match to go on with after a restart, null when there is none
async fn device_open(
	State(matches): State<Matches>,
	device: DeviceAuth,
) -> Result<Json<Option<OpenMatch>>> {
	let Some(m) = matches.open(device.device_id)? else {
		return Ok(Json(None));
	};
	let guests: HashMap<String, String> = matches
		.guests()?
		.into_iter()
		.map(|g| (g.id, g.name))
		.collect();
	Ok(Json(Some(OpenMatch {
		id: m.id,
		settings: m.settings,
		started_at: m.started_at,
		players: m
			.players
			.into_iter()
			.map(|p| match p {
				PlayerRef::User(id) => SyncPlayer::User(id),
				PlayerRef::Guest(id) => SyncPlayer::Guest {
					name: guests.get(&id).cloned().unwrap_or_default(),
					id,
				},
			})
			.collect(),
		inputs: m.inputs,
	})))
}

async fn device_remove(
	State(matches): State<Matches>,
	device: DeviceAuth,
	Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
	matches.remove(device.device_id, &id)?;
	Ok(Json(serde_json::json!({})))
}

// ---------- admin: guests ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AdminGuest {
	id: String,
	name: String,
	created_at: i64,
	matches: i64,
}

async fn admin_guests(
	State(matches): State<Matches>,
	_admin: Admin,
) -> Result<Json<Vec<AdminGuest>>> {
	Ok(Json(matches.admin_guests()?))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MergeReq {
	user_id: i64,
}

/// The guest's matches go to an existing user
async fn admin_merge(
	State(matches): State<Matches>,
	_admin: Admin,
	Path(id): Path<String>,
	Json(req): Json<MergeReq>,
) -> Result<Json<serde_json::Value>> {
	let n = matches.merge_guest(&id, req.user_id)?;
	Ok(Json(serde_json::json!({ "matches": n })))
}

/// The guest becomes a new user with a login
async fn admin_to_user(
	State(state): State<AppState>,
	_admin: Admin,
	Path(id): Path<String>,
	Json(req): Json<NewUser>,
) -> Result<Json<serde_json::Value>> {
	let user = req.check().await?;
	let (user_id, n) = state.matches.guest_to_user(&id, &user)?;
	let user = state.users.user(user_id)?;
	Ok(Json(serde_json::json!({ "user": user, "matches": n })))
}

#[derive(Debug, Deserialize)]
struct ArchiveReq {
	archived: bool,
}

/// Leaves a match out of the stats and lists, or takes it back
async fn admin_archive(
	State(matches): State<Matches>,
	_admin: Admin,
	Path(id): Path<String>,
	Json(req): Json<ArchiveReq>,
) -> Result<Json<serde_json::Value>> {
	matches.archive(&id, req.archived)?;
	Ok(Json(serde_json::json!({})))
}

/// So the webui and the device can tell they reach the server
async fn whoami(reader: Reader) -> Json<serde_json::Value> {
	Json(match reader {
		Reader::User(id) => serde_json::json!({ "user": id }),
		Reader::Device(id) => serde_json::json!({ "device": id }),
	})
}

pub fn routes() -> Router<AppState> {
	Router::new()
		.route("/whoami", get(whoami))
		.route("/device/players", get(device_players))
		.route("/device/guests", post(device_guest))
		.route("/device/matches/open", get(device_open))
		.route(
			"/device/matches/{id}",
			put(device_sync)
				.delete(device_remove)
				// every input of a long match
				.layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
		)
		.route("/admin/guests", get(admin_guests))
		.route("/admin/guests/{id}/merge", post(admin_merge))
		.route("/admin/guests/{id}/user", post(admin_to_user))
		.route("/admin/matches/{id}/archive", post(admin_archive))
		.merge(read::routes())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{devices, users};

	fn setup() -> (Db, Matches, i64) {
		let db =
			Db::open(":memory:", &[users::SCHEMA, devices::SCHEMA, SCHEMA]);
		db.conn()
			.execute_batch(
				"INSERT INTO users (id, username, name, password_hash, \
				 created_at) VALUES (1, 'soeren', 'Sören', 'x', 0); \
				 INSERT INTO devices (id, name, key_hash, created_at) \
				 VALUES (1, 'Surface', 'h', 0), (2, 'Other', 'h2', 0);",
			)
			.unwrap();
		(db.clone(), Matches::new(db), 1)
	}

	fn sync_json(inputs: &str) -> SyncMatch {
		serde_json::from_str(&format!(
			r#"{{"settings":{{"start":501,"doubleOut":true}},
			"startedAt":1000,
			"players":[{{"user":1}},{{"guest":{{"id":"g-1","name":"Gast 1"}}}}],
			"inputs":[{inputs}]}}"#
		))
		.unwrap()
	}

	/// A 101 single-out match of Sören and Gast 1, `inputs` as darts
	fn short_match(darts: &[(u8, u8)]) -> SyncMatch {
		let mut inputs: Vec<String> = darts
			.iter()
			.enumerate()
			.map(|(i, (segment, mult))| {
				format!(
					r#"{{"kind":"dart","segment":{segment},"mult":{mult},"at":{i}}}"#
				)
			})
			.collect();
		inputs.push(r#"{"kind":"end","at":99}"#.into());
		serde_json::from_str(&format!(
			r#"{{"settings":{{"start":101,"doubleOut":false}},
			"startedAt":1000,
			"players":[{{"user":1}},{{"guest":{{"id":"g-1","name":"Gast 1"}}}}],
			"inputs":[{}]}}"#,
			inputs.join(",")
		))
		.unwrap()
	}

	#[test]
	fn week_winner() {
		let (db, matches, device) = setup();
		let users = Users::new(db.clone());
		// Sören checks 101 in three darts
		let soeren = [(20, 3), (13, 3), (2, 1)];
		// Sören misses, Gast 1 checks
		let guest = [(0, 1), (0, 1), (0, 1), (20, 3), (13, 3), (2, 1)];
		matches.sync(device, "m-1", &short_match(&soeren)).unwrap();
		matches.sync(device, "m-2", &short_match(&guest)).unwrap();
		matches.sync(device, "m-3", &short_match(&soeren)).unwrap();
		// not ended: doesn't count
		let mut open = short_match(&[(20, 1)]);
		open.inputs.pop();
		matches.sync(device, "m-4", &open).unwrap();

		let w = matches.week_winner(&users, 0).unwrap().unwrap();
		assert_eq!(w.name, "Sören");
		assert_eq!((w.wins, w.matches), (2, 3));
		// 202 points in 9 darts
		assert_eq!(w.average, 67.3);

		// a tie on wins: the better average wins
		matches.sync(device, "m-5", &short_match(&guest)).unwrap();
		let w = matches.week_winner(&users, 0).unwrap().unwrap();
		assert_eq!((w.name.as_str(), w.wins), ("Gast 1", 2));

		// archived matches and those before the week don't count
		db.conn()
			.execute("UPDATE matches SET archived = 1 WHERE id = 'm-5'", [])
			.unwrap();
		assert_eq!(
			matches.week_winner(&users, 0).unwrap().unwrap().name,
			"Sören"
		);
		assert_eq!(matches.week_winner(&users, now() + 10).unwrap(), None);
	}

	#[test]
	fn sync_and_load() {
		let (_db, matches, device) = setup();
		let m = sync_json(
			r#"{"kind":"dart","segment":20,"mult":3,"at":1},
			{"kind":"undo","at":2},{"kind":"dart","segment":19,"mult":3,"at":3}"#,
		);
		matches.sync(device, "m-1", &m).unwrap();
		// again with more: replaces
		let m = sync_json(
			r#"{"kind":"dart","segment":20,"mult":3,"at":1},
			{"kind":"undo","at":2},{"kind":"dart","segment":19,"mult":3,"at":3},
			{"kind":"end","at":4}"#,
		);
		matches.sync(device, "m-1", &m).unwrap();

		let all = matches.load(None).unwrap();
		assert_eq!(all.len(), 1);
		assert_eq!(all[0].inputs.len(), 4);
		assert_eq!(
			all[0].players,
			vec![PlayerRef::User(1), PlayerRef::Guest("g-1".into())]
		);
		let game = all[0].game().unwrap();
		assert!(game.ended);
		assert_eq!(game.legs[0].visits[0].points(), 57);
		assert_eq!(matches.guests().unwrap()[0].name, "Gast 1");
	}

	#[test]
	fn only_the_own_device() {
		let (_db, matches, device) = setup();
		let m = sync_json("");
		matches.sync(device, "m-1", &m).unwrap();
		assert!(matches!(matches.sync(2, "m-1", &m), Err(Error::Forbidden)));
		assert!(matches.remove(2, "m-1").is_err());
		matches.remove(device, "m-1").unwrap();
		assert!(matches.load(None).unwrap().is_empty());
	}

	/// sync_json plays 501 double out: Sören wins with 180, 180, 141
	const WON_LEG: &str = r#"{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":0,"mult":1,"at":1},
		{"kind":"dart","segment":0,"mult":1,"at":1},
		{"kind":"dart","segment":0,"mult":1,"at":1},
		{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":0,"mult":1,"at":1},
		{"kind":"dart","segment":0,"mult":1,"at":1},
		{"kind":"dart","segment":0,"mult":1,"at":1},
		{"kind":"dart","segment":20,"mult":3,"at":1},
		{"kind":"dart","segment":19,"mult":3,"at":1},
		{"kind":"dart","segment":12,"mult":2,"at":1}"#;

	#[test]
	fn no_delete_after_a_won_leg() {
		let (_db, matches, device) = setup();
		let m = sync_json(WON_LEG);
		matches.sync(device, "m-1", &m).unwrap();
		let game = matches.load(None).unwrap()[0].game().unwrap();
		assert_eq!(game.legs[0].winner, Some(0));
		assert!(matches!(
			matches.remove(device, "m-1"),
			Err(Error::Invalid(_))
		));
		assert_eq!(matches.load(None).unwrap().len(), 1);
		// can't be taken back by sending it shorter
		let shorter = sync_json(&WON_LEG[..WON_LEG.rfind(",\n").unwrap()]);
		assert!(matches!(
			matches.sync(device, "m-1", &shorter),
			Err(Error::Invalid(_))
		));
		// undone: no leg won anymore
		let undone = format!(r#"{WON_LEG},{{"kind":"undo","at":2}}"#);
		matches.sync(device, "m-1", &sync_json(&undone)).unwrap();
		matches.remove(device, "m-1").unwrap();
	}

	#[test]
	fn the_open_match() {
		let (db, matches, device) = setup();
		assert!(matches.open(device).unwrap().is_none());
		matches.sync(device, "old", &sync_json("")).unwrap();
		matches.sync(device, "new", &sync_json(WON_LEG)).unwrap();
		matches
			.sync(device, "ended", &sync_json(r#"{"kind":"end","at":1}"#))
			.unwrap();
		db.conn()
			.execute_batch(
				"UPDATE matches SET received_at = 1 WHERE id = 'old'; \
				 UPDATE matches SET received_at = 2 WHERE id = 'new'; \
				 UPDATE matches SET received_at = 3 WHERE id = 'ended';",
			)
			.unwrap();
		// another device's
		assert!(matches.open(2).unwrap().is_none());
		let open = matches.open(device).unwrap().unwrap();
		assert_eq!(open.id, "new");
		assert_eq!(open.inputs.len(), 15);
		matches.archive("new", true).unwrap();
		assert_eq!(matches.open(device).unwrap().unwrap().id, "old");
	}

	#[test]
	fn archive_keeps_it_out() {
		let (_db, matches, device) = setup();
		matches.sync(device, "m-1", &sync_json(WON_LEG)).unwrap();
		matches.archive("m-1", true).unwrap();
		assert!(matches.load(None).unwrap()[0].archived);
		// a device sending it again doesn't take it back
		matches.sync(device, "m-1", &sync_json(WON_LEG)).unwrap();
		assert!(matches.load(None).unwrap()[0].archived);
		matches.archive("m-1", false).unwrap();
		assert!(!matches.load(None).unwrap()[0].archived);
		assert!(matches!(
			matches.archive("nope", true),
			Err(Error::NotFound)
		));
	}

	#[test]
	fn only_the_own_device_renames_a_guest() {
		let (_db, matches, device) = setup();
		let guest = |name: &str| Guest {
			id: "g-1".into(),
			name: name.into(),
		};
		matches.add_guest(device, &guest("Gast 1")).unwrap();
		matches.add_guest(device, &guest("Gast A")).unwrap();
		// the other device may play with it but not rename it
		matches.add_guest(2, &guest("Bösewicht")).unwrap();
		let mut m = sync_json("");
		m.players[1] = SyncPlayer::Guest {
			id: "g-1".into(),
			name: "Bösewicht".into(),
		};
		matches.sync(2, "m-2", &m).unwrap();
		let guests = matches.guests().unwrap();
		assert_eq!(guests.len(), 1);
		assert_eq!(guests[0].name, "Gast A");
	}

	#[tokio::test]
	async fn guest_to_user_is_all_or_nothing() {
		let (db, matches, device) = setup();
		matches.sync(device, "m-1", &sync_json("")).unwrap();
		let req = |username: &str| -> NewUser {
			serde_json::from_value(serde_json::json!({
				"username": username,
				"name": "Gast",
				"password": "testtest1",
			}))
			.unwrap()
		};
		// the username is taken: no user, the guest stays
		let taken = req("soeren").check().await.unwrap();
		assert!(matches.guest_to_user("g-1", &taken).is_err());
		assert_eq!(matches.guests().unwrap().len(), 1);
		assert!(
			matches
				.guest_to_user("nope", &req("x").check().await.unwrap())
				.is_err()
		);
		let users: i64 = db
			.conn()
			.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
			.unwrap();
		assert_eq!(users, 1);
		let (id, n) = matches
			.guest_to_user("g-1", &req("gast").check().await.unwrap())
			.unwrap();
		assert_eq!(n, 1);
		let all = matches.load(None).unwrap();
		assert_eq!(all[0].players[1], PlayerRef::User(id));
		assert!(matches.guests().unwrap().is_empty());
	}

	#[test]
	fn merge_a_guest() {
		let (db, matches, device) = setup();
		matches.sync(device, "m-1", &sync_json("")).unwrap();
		db.conn()
			.execute(
				"INSERT INTO users (id, username, name, password_hash, \
				 created_at) VALUES (2, 'gast', 'Gast', 'x', 0)",
				[],
			)
			.unwrap();
		// Sören played with the guest, can't become them
		assert!(matches.merge_guest("g-1", 1).is_err());
		assert_eq!(matches.merge_guest("g-1", 2).unwrap(), 1);
		let all = matches.load(None).unwrap();
		assert_eq!(all[0].players[1], PlayerRef::User(2));
		assert!(matches.guests().unwrap().is_empty());
		// the device still sends the guest: goes to the user
		matches.sync(device, "m-2", &sync_json("")).unwrap();
		let all = matches.load(None).unwrap();
		assert_eq!(all[1].players[1], PlayerRef::User(2));
		assert!(matches.guests().unwrap().is_empty());
	}

	#[test]
	fn the_game_kind() {
		let (db, matches, device) = setup();
		// devices before the kind send none: x01
		matches.sync(device, "m-1", &sync_json("")).unwrap();
		let game: String = db
			.conn()
			.query_row("SELECT game FROM matches", [], |r| r.get(0))
			.unwrap();
		assert_eq!(game, "x01");
		let all = matches.load(None).unwrap();
		assert_eq!(all[0].settings.game, GameKind::X01);
	}

	#[test]
	fn migrates_an_old_database() {
		let db = Db::open(":memory:", &[users::SCHEMA, devices::SCHEMA]);
		db.conn()
			.execute_batch(
				"CREATE TABLE matches (id TEXT PRIMARY KEY, \
				 device_id INTEGER, start INTEGER NOT NULL, \
				 double_out INTEGER NOT NULL, started_at INTEGER NOT NULL, \
				 ended INTEGER NOT NULL DEFAULT 0, \
				 updated_at INTEGER NOT NULL); \
				 CREATE TABLE inputs (match_id TEXT NOT NULL, \
				 seq INTEGER NOT NULL, kind TEXT NOT NULL, segment INTEGER, \
				 mult INTEGER, at INTEGER NOT NULL, \
				 PRIMARY KEY (match_id, seq)); \
				 INSERT INTO matches VALUES \
				 ('m', NULL, 301, 0, 1780000000000, 1, 1790000500), \
				 ('wrong-clock', NULL, 501, 1, 5000, 0, 1790000000); \
				 INSERT INTO inputs VALUES \
				 ('m', 0, 'dart', 20, 1, 1780000001000), \
				 ('m', 1, 'dart', 20, 1, 1790000900000), \
				 ('wrong-clock', 0, 'dart', 20, 1, 6000);",
			)
			.unwrap();
		db.conn().execute_batch(SCHEMA).unwrap();
		let matches = Matches::new(db.clone());
		// twice is fine
		migrate(&db.conn()).unwrap();
		let all = matches.load(None).unwrap();
		// sent long after it started (seeded, or offline): the start
		let m = &all[0];
		assert_eq!(m.settings, Settings::x01(301, false));
		assert_eq!(m.received_at, 1780000000);
		assert_eq!(m.inputs[0].received_at, 1780000001);
		// not after the last change
		assert_eq!(m.inputs[1].received_at, 1790000500);
		let wrong = &all[1];
		assert_eq!(wrong.id, "wrong-clock");
		assert_eq!(wrong.received_at, 1790000000);
		assert_eq!(wrong.inputs[0].received_at, 1790000000);
	}

	#[test]
	fn inputs_keep_when_they_came() {
		let (db, matches, device) = setup();
		let two = r#"{"kind":"dart","segment":20,"mult":3,"at":1},
			{"kind":"dart","segment":19,"mult":3,"at":2}"#;
		matches.sync(device, "m-1", &sync_json(two)).unwrap();
		db.conn()
			.execute_batch(
				"UPDATE matches SET received_at = 5; \
				 UPDATE inputs SET received_at = 5;",
			)
			.unwrap();
		// the second dart was undone on the device and typed again
		let again = r#"{"kind":"dart","segment":20,"mult":3,"at":1},
			{"kind":"dart","segment":18,"mult":3,"at":3},
			{"kind":"end","at":4}"#;
		matches.sync(device, "m-1", &sync_json(again)).unwrap();
		let m = &matches.load(None).unwrap()[0];
		assert_eq!(m.received_at, 5);
		assert_eq!(m.started_at, 1000);
		let received: Vec<i64> =
			m.inputs.iter().map(|t| t.received_at).collect();
		assert_eq!(received[0], 5);
		assert!(received[1] > 5 && received[2] > 5);
	}

	#[test]
	fn rejects_what_doesnt_replay() {
		let (_db, matches, device) = setup();
		let m = sync_json(r#"{"kind":"nextLeg","at":1}"#);
		assert!(matches.sync(device, "m-1", &m).is_err());
		let m = sync_json(r#"{"kind":"dart","segment":21,"mult":1,"at":1}"#);
		assert!(matches.sync(device, "m-1", &m).is_err());
		assert!(matches.sync(device, "bad id!", &sync_json("")).is_err());
	}
}
