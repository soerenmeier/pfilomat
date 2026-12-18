//! API tokens: other programs read Pfilomat with them, like the office
//! display that shows the winner of the week
//!
//! An admin makes a token in the webui and sees it once; only its hash is
//! stored. A token has rights, each a switch: `read_stats` lets it read
//! what a logged in user reads (players, matches, the week), without the
//! archived matches. It is sent as `Authorization: Bearer <token>`.
//!
//! Every change (made, switched, removed) goes into `api_token_log` with
//! the admin and the ip; rows are never deleted, also not with their
//! token. The webui doesn't show it, `GET /api/admin/tokens/log` returns it
//! for looking into something that seems off.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts, Path, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::db::{Db, now, random_token, sha256_hex as hash};
use crate::error::{Error, Result};
use crate::limit::client_ip;
use crate::users::{Admin, Authed, check_name};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS api_tokens (
	id INTEGER PRIMARY KEY,
	name TEXT NOT NULL UNIQUE,
	-- sha256 of the token, hex
	token_hash TEXT NOT NULL UNIQUE,
	-- the rights, a new one is a column with default 0
	read_stats INTEGER NOT NULL DEFAULT 0,
	created_at INTEGER NOT NULL,
	last_seen INTEGER
);

-- what admins did with the tokens, never deleted
CREATE TABLE IF NOT EXISTS api_token_log (
	id INTEGER PRIMARY KEY,
	-- no foreign key: the rows stay when the token is removed
	token_id INTEGER NOT NULL,
	token_name TEXT NOT NULL,
	-- 'created', 'on', 'off' or 'removed'
	action TEXT NOT NULL,
	user_id INTEGER NOT NULL,
	ip TEXT NOT NULL,
	at INTEGER NOT NULL
);
";

const SELECT: &str =
	"SELECT id, name, read_stats, created_at, last_seen FROM api_tokens";

/// last_seen is written at most this often, in seconds
const SEEN_EVERY: i64 = 60;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiToken {
	pub id: i64,
	pub name: String,
	/// may read players, matches and the week
	pub read_stats: bool,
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
	user_id: i64,
	ip: String,
	/// seconds
	at: i64,
}

/// Notes a change in the log, in the transaction of the change
fn log(
	conn: &rusqlite::Connection,
	id: i64,
	name: &str,
	action: &str,
	by: &By,
) -> rusqlite::Result<()> {
	conn.execute(
		"INSERT INTO api_token_log (token_id, token_name, action, user_id, \
		 ip, at) VALUES (?, ?, ?, ?, ?, ?)",
		params![id, name, action, by.user_id, by.ip, now()],
	)?;
	Ok(())
}

#[derive(Clone)]
pub struct Tokens {
	db: Db,
}

impl Tokens {
	pub fn new(db: Db) -> Self {
		Self { db }
	}

	fn get(&self, id: i64) -> Result<ApiToken> {
		self.db
			.conn()
			.query_row(&format!("{SELECT} WHERE id = ?"), [id], row)
			.optional()?
			.ok_or(Error::NotFound)
	}

	/// A new token, a name that exists is refused
	fn create(
		&self,
		name: &str,
		read_stats: bool,
		by: &By,
	) -> Result<(ApiToken, String)> {
		let name = check_name(name)?;
		let token = random_token();
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		let n = tx.execute(
			"INSERT INTO api_tokens (name, token_hash, read_stats, created_at) \
			 VALUES (?, ?, ?, ?) ON CONFLICT (name) DO NOTHING",
			params![name, hash(&token), read_stats, now()],
		)?;
		if n == 0 {
			return Err(Error::Invalid("A token with this name exists".into()));
		}
		let id = tx.last_insert_rowid();
		log(&tx, id, &name, "created", by)?;
		tx.commit()?;
		drop(conn);
		Ok((self.get(id)?, token))
	}

	fn set_rights(
		&self,
		id: i64,
		read_stats: bool,
		by: &By,
	) -> Result<ApiToken> {
		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		// only a real change goes into the log
		let name: Option<String> = tx
			.query_row(
				"UPDATE api_tokens SET read_stats = ?1 \
				 WHERE id = ?2 AND read_stats != ?1 RETURNING name",
				params![read_stats, id],
				|r| r.get(0),
			)
			.optional()?;
		if let Some(name) = name {
			let action = if read_stats { "on" } else { "off" };
			log(&tx, id, &name, action, by)?;
		}
		tx.commit()?;
		drop(conn);
		self.get(id)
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
		let name: String = tx
			.query_row(
				"DELETE FROM api_tokens WHERE id = ? RETURNING name",
				[id],
				|r| r.get(0),
			)
			.optional()?
			.ok_or(Error::NotFound)?;
		log(&tx, id, &name, "removed", by)?;
		tx.commit()?;
		Ok(())
	}

	/// Everything that was done with the tokens, newest first
	fn history(&self) -> Result<Vec<LogEntry>> {
		let conn = self.db.conn();
		let mut stmt = conn.prepare(
			"SELECT token_id, token_name, action, user_id, ip, at \
			 FROM api_token_log ORDER BY id DESC",
		)?;
		let all = stmt
			.query_map([], |r| {
				Ok(LogEntry {
					token_id: r.get(0)?,
					token_name: r.get(1)?,
					action: r.get(2)?,
					user_id: r.get(3)?,
					ip: r.get(4)?,
					at: r.get(5)?,
				})
			})?
			.collect::<rusqlite::Result<_>>()?;
		Ok(all)
	}

	/// The token's row, notes that it was used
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
		if t.last_seen.is_none_or(|s| s + SEEN_EVERY < now()) {
			self.db.conn().execute(
				"UPDATE api_tokens SET last_seen = ? WHERE id = ?",
				params![now(), t.id],
			)?;
		}
		Ok(t)
	}
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<ApiToken> {
	Ok(ApiToken {
		id: r.get(0)?,
		name: r.get(1)?,
		read_stats: r.get(2)?,
		created_at: r.get(3)?,
		last_seen: r.get(4)?,
	})
}

/// Who reads the stats: a logged in user, or an API token with the right
/// to. Only admins see archived matches.
pub struct StatsReader {
	pub admin: bool,
}

impl FromRequestParts<AppState> for StatsReader {
	type Rejection = Error;

	async fn from_request_parts(
		parts: &mut Parts,
		state: &AppState,
	) -> Result<Self> {
		let bearer = parts
			.headers
			.get(AUTHORIZATION)
			.and_then(|v| v.to_str().ok())
			.and_then(|v| v.split_once(' '))
			.filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"));
		if let Some((_, token)) = bearer {
			let t = state.tokens.by_token(token.trim())?;
			if !t.read_stats {
				return Err(Error::Forbidden);
			}
			return Ok(Self { admin: false });
		}
		let authed = Authed::from_request_parts(parts, state).await?;
		Ok(Self {
			admin: state.users.user(authed.user_id)?.is_admin,
		})
	}
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewToken {
	name: String,
	read_stats: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rights {
	read_stats: bool,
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
	let (api_token, token) = tokens.create(&req.name, req.read_stats, &by)?;
	Ok(Json(Created { api_token, token }))
}

async fn set_rights(
	State(tokens): State<Tokens>,
	admin: Admin,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	Path(id): Path<i64>,
	Json(req): Json<Rights>,
) -> Result<Json<ApiToken>> {
	let by = by(&admin, peer, &headers);
	Ok(Json(tokens.set_rights(id, req.read_stats, &by)?))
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
		.route("/admin/tokens/{id}", post(set_rights).delete(remove))
}

#[cfg(test)]
mod tests {
	use super::*;

	const BY: By = By {
		user_id: 1,
		ip: String::new(),
	};

	#[test]
	fn tokens() {
		let tokens = Tokens::new(Db::open(":memory:", &[SCHEMA]));
		let (a, old) = tokens.create("Hagen", true, &BY).unwrap();
		assert!(tokens.by_token(&old).unwrap().read_stats);
		// the same name again is refused, the token stays
		assert!(matches!(
			tokens.create("Hagen", false, &BY),
			Err(Error::Invalid(_))
		));
		// the switch; the same state twice is no change
		assert!(!tokens.set_rights(a.id, false, &BY).unwrap().read_stats);
		tokens.set_rights(a.id, false, &BY).unwrap();
		assert!(!tokens.by_token(&old).unwrap().read_stats);
		tokens.remove(a.id, &BY).unwrap();
		assert!(tokens.by_token(&old).is_err());
		assert!(matches!(
			tokens.set_rights(a.id, true, &BY),
			Err(Error::NotFound)
		));
		assert!(matches!(tokens.remove(a.id, &BY), Err(Error::NotFound)));

		// the log stays, newest first
		let log: Vec<_> = tokens
			.history()
			.unwrap()
			.into_iter()
			.map(|e| e.action)
			.collect();
		assert_eq!(log, ["removed", "off", "created"]);
	}
}
