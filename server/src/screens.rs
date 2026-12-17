//! Screens that show a bit of Pfilomat elsewhere, like the office display
//! with the winner of the week
//!
//! An admin makes a screen in the webui (or with `add-screen` on the
//! command line) and gets its token once; only its hash is stored. A new
//! token replaces the old one (on the command line: the same name again). The screen sends it as
//! `Authorization: Bearer <token>` and can read `GET /api/screen/darts`,
//! nothing else.

use axum::extract::{FromRef, FromRequestParts, Path, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::db::{Db, now, random_token, sha256_hex as hash};
use crate::error::{Error, Result};
use crate::matches::{Matches, WeekWinner};
use crate::users::{Admin, Users, check_name};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS screens (
	id INTEGER PRIMARY KEY,
	name TEXT NOT NULL UNIQUE,
	-- sha256 of the token, hex
	token_hash TEXT NOT NULL UNIQUE,
	created_at INTEGER NOT NULL,
	last_seen INTEGER
);
";

const SELECT_SCREEN: &str =
	"SELECT id, name, created_at, last_seen FROM screens WHERE id = ?";

/// last_seen is written at most this often, in seconds
const SEEN_EVERY: i64 = 60;

/// the week starts on Monday at midnight here
const TIME_ZONE: &str = "Europe/Zurich";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
	pub id: i64,
	pub name: String,
	/// seconds, when its token was made
	pub created_at: i64,
	pub last_seen: Option<i64>,
}

#[derive(Clone)]
pub struct Screens {
	db: Db,
}

impl Screens {
	pub fn new(db: Db) -> Self {
		Self { db }
	}

	/// A new screen with its token, a name that exists is refused
	pub fn create(&self, name: &str) -> Result<(Screen, String)> {
		let name = check_name(name)?;
		let token = random_token();
		let conn = self.db.conn();
		let n = conn.execute(
			"INSERT INTO screens (name, token_hash, created_at) \
			 VALUES (?1, ?2, ?3) ON CONFLICT (name) DO NOTHING",
			params![name, hash(&token), now()],
		)?;
		if n == 0 {
			return Err(Error::Invalid(
				"A screen with this name exists, use New token".into(),
			));
		}
		let screen = conn.query_row(
			SELECT_SCREEN,
			[conn.last_insert_rowid()],
			screen_row,
		)?;
		Ok((screen, token))
	}

	/// The screen with a new token, the old one stops working
	pub fn new_token(&self, id: i64) -> Result<(Screen, String)> {
		let token = random_token();
		let conn = self.db.conn();
		let n = conn.execute(
			"UPDATE screens SET token_hash = ?1, created_at = ?2, \
			 last_seen = NULL WHERE id = ?3",
			params![hash(&token), now(), id],
		)?;
		if n == 0 {
			return Err(Error::NotFound);
		}
		let screen = conn.query_row(SELECT_SCREEN, [id], screen_row)?;
		Ok((screen, token))
	}

	/// A new screen or a new token for the one of this name, for an admin
	/// on the server (`add-screen`)
	pub fn create_or_renew(&self, name: &str) -> Result<(Screen, String)> {
		let name = check_name(name)?;
		let token = random_token();
		let conn = self.db.conn();
		let id: i64 = conn.query_row(
			"INSERT INTO screens (name, token_hash, created_at) \
			 VALUES (?1, ?2, ?3) ON CONFLICT (name) DO UPDATE SET \
			 token_hash = ?2, created_at = ?3, last_seen = NULL \
			 RETURNING id",
			params![name, hash(&token), now()],
			|r| r.get(0),
		)?;
		let screen = conn.query_row(SELECT_SCREEN, [id], screen_row)?;
		Ok((screen, token))
	}

	fn all(&self) -> Result<Vec<Screen>> {
		let conn = self.db.conn();
		let mut stmt = conn.prepare(
			"SELECT id, name, created_at, last_seen FROM screens \
			 ORDER BY name",
		)?;
		let screens = stmt
			.query_map([], screen_row)?
			.collect::<rusqlite::Result<_>>()?;
		Ok(screens)
	}

	fn remove(&self, id: i64) -> Result<()> {
		let n = self
			.db
			.conn()
			.execute("DELETE FROM screens WHERE id = ?", [id])?;
		if n == 0 {
			return Err(Error::NotFound);
		}
		Ok(())
	}

	/// The screen of a token, notes that it was seen
	fn by_token(&self, token: &str) -> Result<i64> {
		let conn = self.db.conn();
		let (id, seen): (i64, Option<i64>) = conn
			.query_row(
				"SELECT id, last_seen FROM screens WHERE token_hash = ?",
				[hash(token)],
				|r| Ok((r.get(0)?, r.get(1)?)),
			)
			.optional()?
			.ok_or(Error::InvalidScreenToken)?;
		if seen.is_none_or(|s| s + SEEN_EVERY < now()) {
			conn.execute(
				"UPDATE screens SET last_seen = ? WHERE id = ?",
				params![now(), id],
			)?;
		}
		Ok(id)
	}
}

fn screen_row(r: &rusqlite::Row) -> rusqlite::Result<Screen> {
	Ok(Screen {
		id: r.get(0)?,
		name: r.get(1)?,
		created_at: r.get(2)?,
		last_seen: r.get(3)?,
	})
}

/// Extractor that only succeeds with the token of a screen
pub struct ScreenAuth;

impl<S> FromRequestParts<S> for ScreenAuth
where
	Screens: FromRef<S>,
	S: Send + Sync,
{
	type Rejection = Error;

	async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
		let token = parts
			.headers
			.get(AUTHORIZATION)
			.and_then(|v| v.to_str().ok())
			.and_then(|v| v.split_once(' '))
			.filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
			.ok_or(Error::InvalidScreenToken)?
			.1;
		Screens::from_ref(state).by_token(token.trim())?;
		Ok(Self)
	}
}

/// Monday 00:00 in Zurich of the week of `at`, in seconds
fn week_start(at: Timestamp) -> Result<i64> {
	let tz = TimeZone::get(TIME_ZONE)
		.map_err(|e| Error::Internal(format!("time zone: {e}")))?;
	let today = at.to_zoned(tz.clone()).date();
	let monday = today
		.checked_sub((today.weekday().to_monday_zero_offset() as i64).days())
		.and_then(|d| d.to_zoned(tz))
		.map_err(|e| Error::Internal(format!("week start: {e}")))?;
	Ok(monday.timestamp().as_second())
}

#[derive(Debug, Serialize)]
struct Darts {
	week: Option<WeekWinner>,
}

/// The winner of the week, `{"week": null}` without one
async fn darts(
	State(matches): State<Matches>,
	State(users): State<Users>,
	_screen: ScreenAuth,
) -> Result<Json<Darts>> {
	let since = week_start(Timestamp::now())?;
	Ok(Json(Darts {
		week: matches.week_winner(&users, since)?,
	}))
}

#[derive(Debug, Deserialize)]
struct NewScreen {
	name: String,
}

#[derive(Debug, Serialize)]
struct Created {
	screen: Screen,
	/// only shown now
	token: String,
}

async fn list(
	State(screens): State<Screens>,
	_admin: Admin,
) -> Result<Json<Vec<Screen>>> {
	Ok(Json(screens.all()?))
}

async fn create(
	State(screens): State<Screens>,
	_admin: Admin,
	Json(req): Json<NewScreen>,
) -> Result<Json<Created>> {
	let (screen, token) = screens.create(&req.name)?;
	Ok(Json(Created { screen, token }))
}

async fn new_token(
	State(screens): State<Screens>,
	_admin: Admin,
	Path(id): Path<i64>,
) -> Result<Json<Created>> {
	let (screen, token) = screens.new_token(id)?;
	Ok(Json(Created { screen, token }))
}

async fn remove(
	State(screens): State<Screens>,
	_admin: Admin,
	Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>> {
	screens.remove(id)?;
	Ok(Json(serde_json::json!({})))
}

pub fn routes() -> Router<AppState> {
	Router::new()
		.route("/admin/screens", get(list).post(create))
		.route("/admin/screens/{id}", delete(remove))
		.route("/admin/screens/{id}/token", post(new_token))
		.route("/screen/darts", get(darts))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn setup() -> Screens {
		Screens::new(Db::open(":memory:", &[SCHEMA]))
	}

	#[test]
	fn token_and_replace() {
		let screens = setup();
		let (a, old) = screens.create("Hagen").unwrap();
		assert_eq!(screens.by_token(&old).unwrap(), a.id);
		// the same name again is refused, the token stays
		assert!(matches!(screens.create("Hagen"), Err(Error::Invalid(_))));
		assert_eq!(screens.by_token(&old).unwrap(), a.id);
		// a new token: the old one stops working
		let (b, new) = screens.new_token(a.id).unwrap();
		assert_eq!(a.id, b.id);
		assert!(screens.by_token(&old).is_err());
		assert_eq!(screens.by_token(&new).unwrap(), a.id);
		// the command line replaces it by name
		let (c, cli) = screens.create_or_renew("Hagen").unwrap();
		assert_eq!(a.id, c.id);
		assert!(screens.by_token(&new).is_err());
		assert_eq!(screens.by_token(&cli).unwrap(), a.id);
		assert_eq!(screens.all().unwrap().len(), 1);
		screens.remove(a.id).unwrap();
		assert!(screens.by_token(&cli).is_err());
		assert!(matches!(screens.new_token(a.id), Err(Error::NotFound)));
	}

	#[test]
	fn week_starts_monday_in_zurich() {
		// Thursday 17.12.2026 21:00 UTC: Monday 14.12. 00:00 in Zurich is
		// Sunday 13.12. 23:00 UTC
		let at: Timestamp = "2026-12-17T21:00:00Z".parse().unwrap();
		let start: Timestamp = "2026-12-13T23:00:00Z".parse().unwrap();
		assert_eq!(week_start(at).unwrap(), start.as_second());
		// Sunday night in Zurich still belongs to that week
		let at: Timestamp = "2026-12-20T22:30:00Z".parse().unwrap();
		assert_eq!(week_start(at).unwrap(), start.as_second());
		// Monday 00:30 in Zurich is the next one
		let at: Timestamp = "2026-12-20T23:30:00Z".parse().unwrap();
		let next: Timestamp = "2026-12-20T23:00:00Z".parse().unwrap();
		assert_eq!(week_start(at).unwrap(), next.as_second());
	}
}
