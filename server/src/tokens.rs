//! API tokens: other programs read Pfilomat with them, like the office
//! display that shows the winner of the week
//!
//! An admin makes a token in the webui and sees it once; only its hash is
//! stored. A token's kind says what it reads: `week` only the winner of
//! the week, `stats` what a logged in user reads (players, matches, the
//! week), never the archived matches. A token that isn't active reads
//! nothing. It is sent as `Authorization: Bearer <token>`.
//!
//! Every change (made, kind, on or off, removed) goes into `api_token_log`
//! with the admin and the ip; rows are never deleted, also not with their
//! token. The webui doesn't show it, `GET /api/admin/tokens/log` returns it
//! for looking into something that seems off.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts, Path, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::db::{Db, add_columns, now, random_token, sha256_hex as hash};
use crate::error::{Error, Result};
use crate::limit::client_ip;
use crate::users::{Admin, Authed, check_name};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS api_tokens (
	id INTEGER PRIMARY KEY,
	name TEXT NOT NULL UNIQUE,
	-- sha256 of the token, hex
	token_hash TEXT NOT NULL UNIQUE,
	-- 'week' or 'stats', see Kind
	kind TEXT NOT NULL DEFAULT 'week',
	active INTEGER NOT NULL DEFAULT 1,
	created_at INTEGER NOT NULL,
	last_seen INTEGER
);

-- what admins did with the tokens, never deleted
CREATE TABLE IF NOT EXISTS api_token_log (
	id INTEGER PRIMARY KEY,
	-- no foreign key: the rows stay when the token is removed
	token_id INTEGER NOT NULL,
	token_name TEXT NOT NULL,
	-- 'created', 'kind', 'active', 'inactive' or 'removed'
	action TEXT NOT NULL,
	-- the kind after 'created' and 'kind'
	kind TEXT,
	user_id INTEGER NOT NULL,
	ip TEXT NOT NULL,
	at INTEGER NOT NULL
);
";

fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
	// the first version had one switch, read_stats: everything or nothing;
	// one transaction, a half done migration wouldn't be found again
	let tx = conn.transaction()?;
	let old: bool = tx.query_row(
		"SELECT COUNT(*) > 0 FROM pragma_table_info('api_tokens') \
		 WHERE name = 'read_stats'",
		[],
		|r| r.get(0),
	)?;
	if old {
		tx.execute_batch(
			"ALTER TABLE api_tokens RENAME COLUMN read_stats TO active",
		)?;
		add_columns(
			&tx,
			&[("api_tokens", "kind", "TEXT NOT NULL DEFAULT 'stats'")],
		)?;
	}
	tx.commit()
}

const SELECT: &str = "SELECT id, name, kind, active, created_at, last_seen \
	FROM api_tokens";

/// last_seen is written at most this often, in seconds
const SEEN_EVERY: i64 = 60;

/// What a token reads
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
	/// only the winner of the week
	Week,
	/// what a logged in user reads
	Stats,
}

impl Kind {
	fn as_str(self) -> &'static str {
		match self {
			Self::Week => "week",
			Self::Stats => "stats",
		}
	}

	fn parse(s: &str) -> Self {
		match s {
			"stats" => Self::Stats,
			_ => Self::Week,
		}
	}
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiToken {
	pub id: i64,
	pub name: String,
	pub kind: Kind,
	pub active: bool,
	/// seconds, when the token was made
	pub created_at: i64,
	pub last_seen: Option<i64>,
}

/// Who changes a token, for the log
pub struct By {
	user_id: i64,
	ip: String,
}

/// One line of the log
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
	token_id: i64,
	token_name: String,
	action: String,
	kind: Option<String>,
	user_id: i64,
	ip: String,
	/// seconds
	at: i64,
}

#[derive(Clone)]
pub struct Tokens {
	db: Db,
}

impl Tokens {
	pub fn new(db: Db) -> Self {
		migrate(&mut db.conn()).expect("could not migrate the api tokens");
		Self { db }
	}

	/// A new token, a name that exists is refused
	fn create(
		&self,
		name: &str,
		kind: Kind,
		by: &By,
	) -> Result<(ApiToken, String)> {
		let name = check_name(name)?;
		let token = random_token();
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		let n = tx.execute(
			// active given: a migrated table has the old default 0
			"INSERT INTO api_tokens (name, token_hash, kind, active, \
			 created_at) VALUES (?, ?, ?, 1, ?) ON CONFLICT (name) DO NOTHING",
			params![name, hash(&token), kind.as_str(), now()],
		)?;
		if n == 0 {
			return Err(Error::Invalid("A token with this name exists".into()));
		}
		let t = by_id(&tx, tx.last_insert_rowid())?;
		log(&tx, &t, "created", Some(kind), by)?;
		tx.commit()?;
		Ok((t, token))
	}

	/// The kind or the switch; what changed goes into the log, in the same
	/// transaction, so no change goes unlogged
	fn change(&self, id: i64, change: &Change, by: &By) -> Result<ApiToken> {
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		let before = by_id(&tx, id)?;
		tx.execute(
			"UPDATE api_tokens SET kind = ?, active = ? WHERE id = ?",
			params![change.kind.as_str(), change.active, id],
		)?;
		let t = by_id(&tx, id)?;
		if t.kind != before.kind {
			log(&tx, &t, "kind", Some(t.kind), by)?;
		}
		if t.active != before.active {
			let action = if t.active { "active" } else { "inactive" };
			log(&tx, &t, action, None, by)?;
		}
		tx.commit()?;
		Ok(t)
	}

	fn all(&self) -> Result<Vec<ApiToken>> {
		let conn = self.db.conn();
		let mut stmt = conn.prepare(&format!("{SELECT} ORDER BY name"))?;
		let all = stmt.query_map([], row)?.collect::<rusqlite::Result<_>>()?;
		Ok(all)
	}

	fn remove(&self, id: i64, by: &By) -> Result<()> {
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		let t = by_id(&tx, id)?;
		tx.execute("DELETE FROM api_tokens WHERE id = ?", [id])?;
		log(&tx, &t, "removed", None, by)?;
		tx.commit()?;
		Ok(())
	}

	/// Everything that was done with the tokens, newest first
	fn history(&self) -> Result<Vec<LogEntry>> {
		let conn = self.db.conn();
		let mut stmt = conn.prepare(
			"SELECT token_id, token_name, action, kind, user_id, ip, at \
			 FROM api_token_log ORDER BY id DESC",
		)?;
		let all = stmt
			.query_map([], |r| {
				Ok(LogEntry {
					token_id: r.get(0)?,
					token_name: r.get(1)?,
					action: r.get(2)?,
					kind: r.get(3)?,
					user_id: r.get(4)?,
					ip: r.get(5)?,
					at: r.get(6)?,
				})
			})?
			.collect::<rusqlite::Result<_>>()?;
		Ok(all)
	}

	/// The active token's row, notes that it was used
	fn by_token(&self, token: &str) -> Result<ApiToken> {
		let t = self
			.db
			.conn()
			.query_row(
				&format!("{SELECT} WHERE token_hash = ?"),
				[hash(token)],
				row,
			)
			.optional()?
			.ok_or(Error::InvalidApiToken)?;
		if !t.active {
			return Err(Error::Forbidden);
		}
		if t.last_seen.is_none_or(|s| s + SEEN_EVERY < now()) {
			self.db.conn().execute(
				"UPDATE api_tokens SET last_seen = ? WHERE id = ?",
				params![now(), t.id],
			)?;
		}
		Ok(t)
	}
}

fn by_id(conn: &Connection, id: i64) -> Result<ApiToken> {
	conn.query_row(&format!("{SELECT} WHERE id = ?"), [id], row)
		.optional()?
		.ok_or(Error::NotFound)
}

fn log(
	conn: &Connection,
	t: &ApiToken,
	action: &str,
	kind: Option<Kind>,
	by: &By,
) -> Result<()> {
	conn.execute(
		"INSERT INTO api_token_log (token_id, token_name, action, kind, \
		 user_id, ip, at) VALUES (?, ?, ?, ?, ?, ?, ?)",
		params![
			t.id,
			t.name,
			action,
			kind.map(Kind::as_str),
			by.user_id,
			by.ip,
			now()
		],
	)?;
	Ok(())
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<ApiToken> {
	Ok(ApiToken {
		id: r.get(0)?,
		name: r.get(1)?,
		kind: Kind::parse(&r.get::<_, String>(2)?),
		active: r.get(3)?,
		created_at: r.get(4)?,
		last_seen: r.get(5)?,
	})
}

/// The token of the `Authorization: Bearer` header, None without one
fn bearer(parts: &Parts, state: &AppState) -> Option<Result<ApiToken>> {
	let (_, token) = parts
		.headers
		.get(AUTHORIZATION)
		.and_then(|v| v.to_str().ok())
		.and_then(|v| v.split_once(' '))
		.filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))?;
	Some(state.tokens.by_token(token.trim()))
}

/// A logged in user (is it an admin?), else the session's error
async fn user(parts: &mut Parts, state: &AppState) -> Result<bool> {
	let authed = Authed::from_request_parts(parts, state).await?;
	Ok(state.users.user(authed.user_id)?.is_admin)
}

/// Who reads the stats: a logged in user, or a `stats` token. Only admins
/// see archived matches.
pub struct StatsReader {
	pub admin: bool,
}

impl FromRequestParts<AppState> for StatsReader {
	type Rejection = Error;

	async fn from_request_parts(
		parts: &mut Parts,
		state: &AppState,
	) -> Result<Self> {
		if let Some(t) = bearer(parts, state) {
			if t?.kind != Kind::Stats {
				return Err(Error::Forbidden);
			}
			return Ok(Self { admin: false });
		}
		Ok(Self {
			admin: user(parts, state).await?,
		})
	}
}

/// Who reads the winner of the week: a logged in user or any token
pub struct WeekReader;

impl FromRequestParts<AppState> for WeekReader {
	type Rejection = Error;

	async fn from_request_parts(
		parts: &mut Parts,
		state: &AppState,
	) -> Result<Self> {
		match bearer(parts, state) {
			Some(t) => t.map(|_| Self),
			None => user(parts, state).await.map(|_| Self),
		}
	}
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewToken {
	name: String,
	kind: Kind,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
	kind: Kind,
	active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Created {
	api_token: ApiToken,
	/// only shown now
	token: String,
}

fn by(admin: &Admin, peer: SocketAddr, headers: &HeaderMap) -> By {
	By {
		user_id: admin.user_id,
		ip: client_ip(peer, headers),
	}
}

async fn list(
	State(tokens): State<Tokens>,
	_admin: Admin,
) -> Result<Json<Vec<ApiToken>>> {
	Ok(Json(tokens.all()?))
}

async fn create(
	State(tokens): State<Tokens>,
	admin: Admin,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	Json(req): Json<NewToken>,
) -> Result<Json<Created>> {
	let by = by(&admin, peer, &headers);
	let (api_token, token) = tokens.create(&req.name, req.kind, &by)?;
	Ok(Json(Created { api_token, token }))
}

async fn change(
	State(tokens): State<Tokens>,
	admin: Admin,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	Path(id): Path<i64>,
	Json(req): Json<Change>,
) -> Result<Json<ApiToken>> {
	let by = by(&admin, peer, &headers);
	Ok(Json(tokens.change(id, &req, &by)?))
}

async fn remove(
	State(tokens): State<Tokens>,
	admin: Admin,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>> {
	tokens.remove(id, &by(&admin, peer, &headers))?;
	Ok(Json(serde_json::json!({})))
}

async fn history(
	State(tokens): State<Tokens>,
	_admin: Admin,
) -> Result<Json<Vec<LogEntry>>> {
	Ok(Json(tokens.history()?))
}

pub fn routes() -> Router<AppState> {
	Router::new()
		.route("/admin/tokens", get(list).post(create))
		.route("/admin/tokens/log", get(history))
		.route("/admin/tokens/{id}", post(change).delete(remove))
}

#[cfg(test)]
mod tests {
	use super::*;

	const BY: By = By {
		user_id: 1,
		ip: String::new(),
	};

	fn change(kind: Kind, active: bool) -> Change {
		Change { kind, active }
	}

	#[test]
	fn tokens() {
		let tokens = Tokens::new(Db::open(":memory:", &[SCHEMA]));
		let (a, token) = tokens.create("Hagen", Kind::Week, &BY).unwrap();
		assert_eq!(tokens.by_token(&token).unwrap().kind, Kind::Week);
		// the same name again is refused, the token stays
		assert!(matches!(
			tokens.create("Hagen", Kind::Stats, &BY),
			Err(Error::Invalid(_))
		));

		tokens
			.change(a.id, &change(Kind::Stats, true), &BY)
			.unwrap();
		assert_eq!(tokens.by_token(&token).unwrap().kind, Kind::Stats);
		tokens
			.change(a.id, &change(Kind::Stats, false), &BY)
			.unwrap();
		assert!(matches!(tokens.by_token(&token), Err(Error::Forbidden)));
		tokens.remove(a.id, &BY).unwrap();
		assert!(matches!(
			tokens.by_token(&token),
			Err(Error::InvalidApiToken)
		));

		// the log stays, newest first
		let log: Vec<_> = tokens
			.history()
			.unwrap()
			.into_iter()
			.map(|e| e.action)
			.collect();
		assert_eq!(log, ["removed", "inactive", "kind", "created"]);
	}

	#[test]
	fn migrates_the_first_version() {
		let db = Db::open(
			":memory:",
			&[
				"CREATE TABLE api_tokens (id INTEGER PRIMARY KEY, name TEXT \
			 NOT NULL UNIQUE, token_hash TEXT NOT NULL UNIQUE, read_stats \
			 INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL, \
			 last_seen INTEGER); INSERT INTO api_tokens (name, token_hash, \
			 read_stats, created_at) VALUES ('Hagen', 'h', 1, 0)",
				// as at startup: the schemas first, then the migration
				SCHEMA,
			],
		);
		let tokens = Tokens::new(db);
		let t = tokens.all().unwrap().remove(0);
		// it could read everything before
		assert_eq!((t.kind, t.active), (Kind::Stats, true));
		// a new one is active, the renamed column has the old default 0
		let (t, _) = tokens.create("New", Kind::Week, &BY).unwrap();
		assert!(t.active);
	}
}
