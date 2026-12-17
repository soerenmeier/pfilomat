//! Users, their sessions and portraits, like in achtomat
//!
//! There is no registration: the first admin is added with `pfilomat
//! add-user --admin`, admins add the others in the webui. Guests have no
//! login, the device creates them (see `matches`). A login returns a
//! session token, the webui keeps it in localStorage and sends it as the
//! `session-token` header. Handlers that need a user take [`Authed`],
//! admin pages [`Admin`].

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{
	ConnectInfo, DefaultBodyLimit, FromRef, FromRequestParts, Path, State,
};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::AppState;
use crate::db::{Db, now, random_token, sha256_hex};
use crate::error::{Error, Result};
use crate::limit::{Fails, Limit, client_ip, ip_group};

/// Sessions stored their token as it was before, they have to log in again
/// (the table is made again by the schema)
fn migrate(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
	let plain: bool = conn.query_row(
		"SELECT COUNT(*) > 0 FROM pragma_table_info('sessions') \
		 WHERE name = 'token'",
		[],
		|r| r.get(0),
	)?;
	if plain {
		conn.execute_batch("DROP TABLE sessions")?;
		conn.execute_batch(SCHEMA)?;
	}
	Ok(())
}

/// How long a session lasts without being used
const SESSION_DURATION: i64 = 30 * 24 * 3600;
/// A session with less left is renewed when the webui loads
const RENEW_BELOW: i64 = 10 * 24 * 3600;
/// Renewed sessions end after this anyway, a stolen token stops working
const MAX_SESSION_AGE: i64 = 180 * 24 * 3600;
/// Wrong passwords from an ip before it has to wait
const MAX_FAILS_IP: u32 = 10;
/// Wrong passwords of a username from all ips, higher so others can't
/// easily lock us out
const MAX_FAILS_USER: u32 = 50;
const MAX_USERNAME_LEN: usize = 64;
/// How long a login waits for bcrypt before it gives up
const BCRYPT_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
/// bcrypt only uses the first 72 bytes
pub const MAX_PASSWORD_LEN: usize = 72;

/// A hash to verify against for unknown usernames, so they take as long
static DUMMY_HASH: OnceLock<String> = OnceLock::new();

/// portraits up to 2 MB, the webui shrinks them before
const MAX_AVATAR: usize = 2 * 1024 * 1024;
const MAX_NAME_LEN: usize = 40;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
	id INTEGER PRIMARY KEY,
	username TEXT NOT NULL UNIQUE,
	name TEXT NOT NULL,
	password_hash TEXT NOT NULL,
	is_admin INTEGER NOT NULL DEFAULT 0,
	created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS avatars (
	user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
	mime TEXT NOT NULL,
	data BLOB NOT NULL,
	updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
	-- sha256 of the token, hex
	token_hash TEXT PRIMARY KEY,
	user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
	created_at INTEGER NOT NULL,
	expires_at INTEGER NOT NULL
);
";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
	pub id: i64,
	pub username: String,
	pub name: String,
	pub is_admin: bool,
	/// seconds of the last change, None without a portrait
	pub avatar: Option<i64>,
}

const USER_COLUMNS: &str = "u.id, u.username, u.name, u.is_admin, a.updated_at \
	FROM users u LEFT JOIN avatars a ON a.user_id = u.id";

fn user_row(r: &rusqlite::Row) -> rusqlite::Result<User> {
	Ok(User {
		id: r.get(0)?,
		username: r.get(1)?,
		name: r.get(2)?,
		is_admin: r.get(3)?,
		avatar: r.get(4)?,
	})
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
	pub token: String,
	/// in seconds
	pub expires_at: i64,
	#[serde(skip)]
	pub user_id: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Authenticated {
	pub user: User,
	pub session: Session,
}

#[derive(Clone)]
pub struct Users {
	db: Db,
	/// failed logins per username and per ip
	fails: Fails,
	bcrypt: Arc<Semaphore>,
}

impl Users {
	pub fn new(db: Db) -> Self {
		migrate(&db.conn()).expect("could not migrate the sessions");
		DUMMY_HASH.get_or_init(|| {
			bcrypt::hash("not a password", bcrypt::DEFAULT_COST).unwrap()
		});

		Self {
			db,
			fails: Fails::default(),
			bcrypt: Arc::new(Semaphore::new(4)),
		}
	}

	fn conn(&self) -> std::sync::MutexGuard<'_, rusqlite::Connection> {
		self.db.conn()
	}

	/// Adds a user or sets a new name, password and role, for the cli
	pub fn add(
		&self,
		username: &str,
		name: &str,
		password: &str,
		is_admin: bool,
	) -> Result<()> {
		let username = check_username(username)?;
		let hash = hash_password(password)?;
		self.conn().execute(
			"INSERT INTO users \
			 (username, name, password_hash, is_admin, created_at) \
			 VALUES (?, ?, ?, ?, ?) \
			 ON CONFLICT (username) DO UPDATE SET name = excluded.name, \
			 password_hash = excluded.password_hash, \
			 is_admin = excluded.is_admin",
			params![username, check_name(name)?, hash, is_admin, now()],
		)?;
		// a new password ends the sessions
		self.conn().execute(
			"DELETE FROM sessions WHERE user_id = \
			 (SELECT id FROM users WHERE username = ?)",
			[&username],
		)?;
		Ok(())
	}

	/// A new user from the webui, fails when the username is taken
	pub async fn create(&self, req: NewUser) -> Result<User> {
		let user = req.check().await?;
		let id = insert_user(&self.conn(), &user)?;
		self.user(id)
	}

	/// Changes what is set, all or nothing; a new password ends the
	/// sessions except `keep` (the admin's own when they change their own)
	async fn update(
		&self,
		id: i64,
		req: UpdateUser,
		keep: Option<&str>,
	) -> Result<User> {
		let user = self.user(id)?;
		let name = req.name.as_deref().map(check_name).transpose()?;
		let hash = match req.password {
			Some(p) => Some(hash_password_blocking(p).await?),
			None => None,
		};

		let mut conn = self.conn();
		let tx = conn.transaction()?;
		// someone has to stay admin; counted under the lock, so two admins
		// can't take it from each other at once
		if req.is_admin == Some(false) && user.is_admin && admins(&tx)? <= 1 {
			return Err(last_admin());
		}
		if let Some(name) = name {
			tx.execute(
				"UPDATE users SET name = ? WHERE id = ?",
				params![name, id],
			)?;
		}
		if let Some(is_admin) = req.is_admin {
			tx.execute(
				"UPDATE users SET is_admin = ? WHERE id = ?",
				params![is_admin, id],
			)?;
		}
		if let Some(hash) = hash {
			store_password(&tx, id, &hash, keep)?;
		}
		tx.commit()?;
		drop(conn);
		self.user(id)
	}

	/// Only users without matches can go, their stats would be lost
	fn remove(&self, id: i64, by: i64) -> Result<()> {
		let user = self.user(id)?;
		if id == by {
			return Err(Error::Invalid(
				"Du kannst dich nicht selbst löschen".into(),
			));
		}
		let conn = self.conn();
		if user.is_admin && admins(&conn)? <= 1 {
			return Err(last_admin());
		}
		let played: i64 = conn.query_row(
			"SELECT COUNT(*) FROM match_players WHERE user_id = ?",
			[id],
			|r| r.get(0),
		)?;
		if played > 0 {
			let games = crate::matches::in_games(played);
			return Err(Error::Invalid(format!(
				"{} hat in {games} mitgespielt, die Statistik ginge \
				 verloren",
				user.name
			)));
		}
		conn.execute("DELETE FROM users WHERE id = ?", [id])?;
		Ok(())
	}

	/// Ends the sessions of the user, except `keep` (who changed it)
	async fn set_password(
		&self,
		id: i64,
		password: String,
		keep: Option<&str>,
	) -> Result<()> {
		let hash = hash_password_blocking(password).await?;
		store_password(&self.conn(), id, &hash, keep)
	}

	fn set_avatar(&self, id: i64, mime: &str, data: &[u8]) -> Result<User> {
		self.user(id)?;
		self.conn().execute(
			"INSERT INTO avatars (user_id, mime, data, updated_at) \
			 VALUES (?, ?, ?, ?) ON CONFLICT (user_id) DO UPDATE SET \
			 mime = excluded.mime, data = excluded.data, \
			 updated_at = excluded.updated_at",
			params![id, mime, data, now()],
		)?;
		self.user(id)
	}

	pub fn avatar(&self, id: i64) -> Result<(String, Vec<u8>)> {
		self.conn()
			.query_row(
				"SELECT mime, data FROM avatars WHERE user_id = ?",
				[id],
				|r| Ok((r.get(0)?, r.get(1)?)),
			)
			.optional()?
			.ok_or(Error::NotFound)
	}

	/// Checks the password, returns the user id
	async fn login(
		&self,
		username: &str,
		password: &str,
		ip: &str,
	) -> Result<i64> {
		let username = username.trim().to_lowercase();
		// can't be right, not worth counting or hashing
		if username.len() > MAX_USERNAME_LEN
			|| password.len() > MAX_PASSWORD_LEN
		{
			return Err(Error::LoginIncorrect);
		}
		let user: Option<(i64, String)> = self
			.conn()
			.query_row(
				"SELECT id, password_hash FROM users WHERE username = ?",
				[&username],
				|r| Ok((r.get(0)?, r.get(1)?)),
			)
			.optional()?;
		let known = user.is_some();

		let user_key = format!("user:{username}");
		let ip_key = format!("ip:{}", ip_group(ip, 64));
		let keys = &login_limits(&user_key, &ip_key, known);
		if !self.fails.try_begin(keys) {
			return Err(Error::TooManyFails);
		}

		// made in open
		let (id, hash) = user.unwrap_or_else(|| {
			(0, DUMMY_HASH.get().cloned().unwrap_or_default())
		});

		// bcrypt takes a while: not on the async threads and only a few
		// at once, so parallel logins can't use all the cpu
		// too many at once: give up instead of queueing without end
		let _permit = tokio::time::timeout(BCRYPT_WAIT, self.bcrypt.acquire())
			.await
			.map_err(|_| Error::Busy)?
			.map_err(|e| Error::Internal(e.to_string()))?;
		let password = password.to_string();
		let ok = tokio::task::spawn_blocking(move || {
			password.len() <= MAX_PASSWORD_LEN
				&& bcrypt::verify(password, &hash).unwrap_or(false)
		})
		.await
		.map_err(|e| Error::Internal(e.to_string()))?;

		if !ok || !known {
			return Err(Error::LoginIncorrect);
		}
		// only the user's count: the ip's stays, else logging into an own
		// account between guesses would reset it
		self.fails.succeeded(&keys[..1]);
		Ok(id)
	}

	fn new_session(&self, user_id: i64) -> Result<Session> {
		let conn = self.conn();
		conn.execute(
			"DELETE FROM sessions WHERE expires_at < ? OR created_at < ?",
			params![now(), now() - MAX_SESSION_AGE],
		)?;
		let session = Session {
			token: random_token(),
			expires_at: now() + SESSION_DURATION,
			user_id,
		};
		conn.execute(
			"INSERT INTO sessions \
			 (token_hash, user_id, created_at, expires_at) \
			 VALUES (?, ?, ?, ?)",
			params![
				sha256_hex(&session.token),
				user_id,
				now(),
				session.expires_at
			],
		)?;
		Ok(session)
	}

	/// The valid session of a token
	fn session(&self, token: &str) -> Result<Session> {
		self.conn()
			.query_row(
				"SELECT expires_at, user_id FROM sessions \
				 WHERE token_hash = ? AND expires_at > ? AND created_at > ?",
				params![sha256_hex(token), now(), now() - MAX_SESSION_AGE],
				|r| {
					Ok(Session {
						token: token.to_string(),
						expires_at: r.get(0)?,
						user_id: r.get(1)?,
					})
				},
			)
			.optional()?
			.ok_or(Error::InvalidSessionToken)
	}

	/// The session renewed when less than [`RENEW_BELOW`] is left, who uses
	/// the site stays logged in
	fn renew(&self, token: &str) -> Result<Session> {
		let mut s = self.session(token)?;
		if s.expires_at - now() < RENEW_BELOW {
			s.expires_at = now() + SESSION_DURATION;
			self.conn().execute(
				"UPDATE sessions SET expires_at = ? WHERE token_hash = ?",
				params![s.expires_at, sha256_hex(token)],
			)?;
		}
		Ok(s)
	}

	pub fn user(&self, id: i64) -> Result<User> {
		self.conn()
			.query_row(
				&format!("SELECT {USER_COLUMNS} WHERE u.id = ?"),
				[id],
				user_row,
			)
			.optional()?
			.ok_or(Error::NotFound)
	}

	/// Every user, the players the device offers
	pub fn all(&self) -> Result<Vec<User>> {
		let conn = self.conn();
		let mut stmt =
			conn.prepare(&format!("SELECT {USER_COLUMNS} ORDER BY u.name"))?;
		let users = stmt
			.query_map([], user_row)?
			.collect::<rusqlite::Result<_>>()?;
		Ok(users)
	}

	fn authenticated(&self, session: Session) -> Result<Authenticated> {
		Ok(Authenticated {
			user: self.user(session.user_id)?,
			session,
		})
	}

	fn delete_session(&self, token: &str) -> Result<()> {
		self.conn().execute(
			"DELETE FROM sessions WHERE token_hash = ?",
			[sha256_hex(token)],
		)?;
		Ok(())
	}
}

/// The token of a request, its `session-token` header
fn token_of(headers: &HeaderMap) -> Result<&str> {
	headers
		.get("session-token")
		.ok_or(Error::MissingSessionToken)?
		.to_str()
		.map_err(|_| Error::InvalidSessionToken)
}

/// Extractor that only succeeds with a valid `session-token` header
pub struct Authed {
	pub token: String,
	pub user_id: i64,
}

impl<S> FromRequestParts<S> for Authed
where
	Users: FromRef<S>,
	S: Send + Sync,
{
	type Rejection = Error;

	async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
		let users = Users::from_ref(state);
		let token = token_of(&parts.headers)?;
		let session = users.session(token)?;
		Ok(Self {
			token: session.token,
			user_id: session.user_id,
		})
	}
}

/// Extractor for a logged in admin
pub struct Admin {
	pub token: String,
	pub user_id: i64,
}

impl<S> FromRequestParts<S> for Admin
where
	Users: FromRef<S>,
	S: Send + Sync,
{
	type Rejection = Error;

	async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
		let authed = Authed::from_request_parts(parts, state).await?;
		let users = Users::from_ref(state);
		if !users.user(authed.user_id)?.is_admin {
			return Err(Error::Forbidden);
		}
		Ok(Self {
			token: authed.token,
			user_id: authed.user_id,
		})
	}
}

/// A new user checked and its password hashed, before the database is
/// locked: bcrypt takes a while
pub struct CheckedUser {
	username: String,
	name: String,
	password_hash: String,
	is_admin: bool,
}

impl NewUser {
	/// bcrypt runs on a blocking thread, not on the async ones
	pub async fn check(self) -> Result<CheckedUser> {
		tokio::task::spawn_blocking(move || {
			Ok(CheckedUser {
				username: check_username(&self.username)?,
				name: check_name(&self.name)?,
				password_hash: hash_password(&self.password)?,
				is_admin: self.is_admin,
			})
		})
		.await
		.map_err(|e| Error::Internal(e.to_string()))?
	}
}

/// Inserts the user, also in a transaction (a guest that becomes a user),
/// fails when the username is taken
pub fn insert_user(
	conn: &rusqlite::Connection,
	u: &CheckedUser,
) -> Result<i64> {
	let taken = conn
		.query_row(
			"SELECT 1 FROM users WHERE username = ?",
			[&u.username],
			|_| Ok(()),
		)
		.optional()?
		.is_some();
	if taken {
		return Err(Error::Invalid("Den Benutzernamen gibt es schon".into()));
	}
	conn.execute(
		"INSERT INTO users \
		 (username, name, password_hash, is_admin, created_at) \
		 VALUES (?, ?, ?, ?, ?)",
		params![u.username, u.name, u.password_hash, u.is_admin, now()],
	)?;
	Ok(conn.last_insert_rowid())
}

/// The limits of a login. A username that exists keeps its count, so
/// many ips can't push it out of the full map and guess again. Unknown
/// ones count the same, else "too many" would tell which exist, but may be
/// forgotten: there is nothing to guess behind them.
///
/// The ip is its /64: neighbours in a shared /48 (a hoster) still get in,
/// and the count of the username stops guessing from many networks.
fn login_limits<'a>(
	user_key: &'a str,
	ip_key: &'a str,
	known: bool,
) -> [Limit<'a>; 2] {
	let user = if known {
		Limit::kept(user_key, MAX_FAILS_USER)
	} else {
		Limit::new(user_key, MAX_FAILS_USER)
	};
	[user, Limit::new(ip_key, MAX_FAILS_IP)]
}

fn check_username(username: &str) -> Result<String> {
	let username = username.trim().to_lowercase();
	let ok = !username.is_empty()
		&& username.len() <= MAX_USERNAME_LEN
		&& username.chars().all(|c| {
			c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'
		});
	if !ok {
		return Err(Error::Invalid(
			"Der Benutzername darf nur Buchstaben, Zahlen, - _ und . haben"
				.into(),
		));
	}
	Ok(username)
}

pub fn check_name(name: &str) -> Result<String> {
	let name = name.trim();
	if name.is_empty() || name.chars().count() > MAX_NAME_LEN {
		return Err(Error::Invalid(format!(
			"Der Name braucht 1 bis {MAX_NAME_LEN} Zeichen"
		)));
	}
	Ok(name.to_string())
}

fn admins(conn: &rusqlite::Connection) -> Result<i64> {
	Ok(conn.query_row(
		"SELECT COUNT(*) FROM users WHERE is_admin = 1",
		[],
		|r| r.get(0),
	)?)
}

fn last_admin() -> Error {
	Error::Invalid("Es braucht mindestens einen Admin".into())
}

/// Stores the hash and ends the sessions of the user, except `keep`
fn store_password(
	conn: &rusqlite::Connection,
	id: i64,
	hash: &str,
	keep: Option<&str>,
) -> Result<()> {
	conn.execute(
		"UPDATE users SET password_hash = ? WHERE id = ?",
		params![hash, id],
	)?;
	conn.execute(
		"DELETE FROM sessions WHERE user_id = ? AND token_hash IS NOT ?",
		params![id, keep.map(sha256_hex)],
	)?;
	Ok(())
}

/// bcrypt takes a while, not on the async threads
async fn hash_password_blocking(password: String) -> Result<String> {
	tokio::task::spawn_blocking(move || hash_password(&password))
		.await
		.map_err(|e| Error::Internal(e.to_string()))?
}

fn hash_password(password: &str) -> Result<String> {
	if password.len() < 8 || password.len() > MAX_PASSWORD_LEN {
		return Err(Error::Invalid(format!(
			"Das Passwort braucht 8 bis {MAX_PASSWORD_LEN} Zeichen"
		)));
	}
	bcrypt::hash(password, bcrypt::DEFAULT_COST)
		.map_err(|e| Error::Internal(e.to_string()))
}

#[derive(Debug, Deserialize)]
struct LoginReq {
	username: String,
	password: String,
}

async fn login(
	State(users): State<Users>,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	Json(req): Json<LoginReq>,
) -> Result<Json<Authenticated>> {
	let ip = client_ip(peer, &headers);
	let user_id = users.login(&req.username, &req.password, &ip).await?;
	let session = users.new_session(user_id)?;
	Ok(Json(users.authenticated(session)?))
}

/// The user of the session, renews the session
async fn session(
	State(users): State<Users>,
	headers: HeaderMap,
) -> Result<Json<Authenticated>> {
	let session = users.renew(token_of(&headers)?)?;
	Ok(Json(users.authenticated(session)?))
}

async fn logout(
	State(users): State<Users>,
	authed: Authed,
) -> Result<Json<serde_json::Value>> {
	users.delete_session(&authed.token)?;
	Ok(Json(serde_json::json!({})))
}

#[derive(Debug, Deserialize)]
struct PasswordReq {
	old: String,
	new: String,
}

/// Changes the own password, needs the old one
async fn change_password(
	State(users): State<Users>,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	authed: Authed,
	Json(req): Json<PasswordReq>,
) -> Result<Json<serde_json::Value>> {
	let user = users.user(authed.user_id)?;
	users
		.login(&user.username, &req.old, &client_ip(peer, &headers))
		.await
		.map_err(|e| match e {
			Error::LoginIncorrect => {
				Error::Invalid("Das alte Passwort stimmt nicht".into())
			}
			e => e,
		})?;
	// the other devices are logged out, this one stays
	users
		.set_password(user.id, req.new, Some(&authed.token))
		.await?;
	Ok(Json(serde_json::json!({})))
}

const MAX_AVATAR_SIDE: usize = 2048;

/// The portrait, a jpeg, png or webp as the body
async fn upload_avatar(
	users: &Users,
	id: i64,
	headers: &HeaderMap,
	body: &[u8],
) -> Result<Json<User>> {
	let mime = headers
		.get(header::CONTENT_TYPE)
		.and_then(|v| v.to_str().ok())
		.unwrap_or("");
	let ok_mime = matches!(mime, "image/jpeg" | "image/png" | "image/webp");
	// the content has to match, the type alone is what the client says
	let ok_magic = body.starts_with(&[0xff, 0xd8, 0xff])
		|| body.starts_with(b"\x89PNG")
		|| (body.len() > 12 && &body[8..12] == b"WEBP");
	if !ok_mime || !ok_magic {
		return Err(Error::Invalid("Nur JPEG, PNG oder WebP".into()));
	}
	// the webui makes it 512px, bigger ones are not decoded by every viewer
	// and the board: a small file can say it is huge
	let size = imagesize::blob_size(body)
		.map_err(|_| Error::Invalid("Das Bild ist kaputt".into()))?;
	if size.width > MAX_AVATAR_SIDE || size.height > MAX_AVATAR_SIDE {
		return Err(Error::Invalid(format!(
			"Das Bild darf höchstens {MAX_AVATAR_SIDE} Pixel breit und hoch \
			 sein"
		)));
	}
	Ok(Json(users.set_avatar(id, mime, body)?))
}

async fn own_avatar(
	State(users): State<Users>,
	authed: Authed,
	headers: HeaderMap,
	body: Bytes,
) -> Result<Json<User>> {
	upload_avatar(&users, authed.user_id, &headers, &body).await
}

/// The portrait of a user, for the webui and the device
pub async fn avatar(
	State(users): State<Users>,
	_reader: crate::devices::Reader,
	Path(id): Path<i64>,
) -> Result<Response> {
	let (mime, data) = users.avatar(id)?;
	let mut resp = data.into_response();
	let headers = resp.headers_mut();
	headers.insert(
		header::CONTENT_TYPE,
		HeaderValue::from_str(&mime)
			.map_err(|e| Error::Internal(e.to_string()))?,
	);
	// the webui and the app add the time of the change to the url (?v=),
	// so it can be kept
	headers.insert(
		header::CACHE_CONTROL,
		HeaderValue::from_static("private, max-age=31536000"),
	);
	Ok(resp)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewUser {
	username: String,
	name: String,
	password: String,
	#[serde(default)]
	is_admin: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateUser {
	name: Option<String>,
	password: Option<String>,
	is_admin: Option<bool>,
}

async fn admin_users(
	State(users): State<Users>,
	_admin: Admin,
) -> Result<Json<Vec<User>>> {
	Ok(Json(users.all()?))
}

async fn admin_create(
	State(users): State<Users>,
	_admin: Admin,
	Json(req): Json<NewUser>,
) -> Result<Json<User>> {
	Ok(Json(users.create(req).await?))
}

async fn admin_update(
	State(users): State<Users>,
	admin: Admin,
	Path(id): Path<i64>,
	Json(req): Json<UpdateUser>,
) -> Result<Json<User>> {
	// an admin who changes their own password stays logged in
	let keep = (id == admin.user_id).then_some(admin.token.as_str());
	Ok(Json(users.update(id, req, keep).await?))
}

async fn admin_remove(
	State(users): State<Users>,
	admin: Admin,
	Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>> {
	users.remove(id, admin.user_id)?;
	Ok(Json(serde_json::json!({})))
}

async fn admin_avatar(
	State(users): State<Users>,
	_admin: Admin,
	Path(id): Path<i64>,
	headers: HeaderMap,
	body: Bytes,
) -> Result<Json<User>> {
	upload_avatar(&users, id, &headers, &body).await
}

pub fn routes() -> Router<AppState> {
	Router::new()
		.route("/auth/login", post(login))
		.route("/auth/session", post(session))
		.route("/auth/logout", post(logout))
		.route("/auth/password", post(change_password))
		.route(
			"/auth/avatar",
			post(own_avatar).layer(DefaultBodyLimit::max(MAX_AVATAR)),
		)
		.route("/avatars/{id}", get(avatar))
		.route("/admin/users", get(admin_users).post(admin_create))
		.route("/admin/users/{id}", post(admin_update).delete(admin_remove))
		.route(
			"/admin/users/{id}/avatar",
			post(admin_avatar).layer(DefaultBodyLimit::max(MAX_AVATAR)),
		)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// the start of a png that says how big it is
	fn png(width: u32, height: u32) -> Vec<u8> {
		let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
		b.extend(width.to_be_bytes());
		b.extend(height.to_be_bytes());
		b.extend([8, 6, 0, 0, 0]);
		b
	}

	#[tokio::test]
	async fn no_huge_avatars() {
		let db = Db::open(":memory:", &[SCHEMA]);
		let users = Users::new(db);
		users.add("a", "A", "testtest1", false).unwrap();
		let mut headers = HeaderMap::new();
		headers.insert(header::CONTENT_TYPE, "image/png".parse().unwrap());
		assert!(
			upload_avatar(&users, 1, &headers, &png(512, 512))
				.await
				.is_ok()
		);
		assert!(matches!(
			upload_avatar(&users, 1, &headers, &png(30000, 30000)).await,
			Err(Error::Invalid(_))
		));
	}

	#[test]
	fn remove_only_without_matches() {
		let db = Db::open(
			":memory:",
			&[SCHEMA, crate::devices::SCHEMA, crate::matches::SCHEMA],
		);
		let users = Users::new(db.clone());
		users.add("admin", "Admin", "testtest1", true).unwrap();
		users.add("a", "A", "testtest1", false).unwrap();
		users.add("b", "B", "testtest1", false).unwrap();
		db.conn()
			.execute_batch(
				"INSERT INTO matches (id, start, double_out, started_at, \
				 updated_at) VALUES ('m', 501, 1, 0, 0); \
				 INSERT INTO match_players (match_id, position, user_id) \
				 VALUES ('m', 0, 3);",
			)
			.unwrap();
		// not oneself, not who played
		assert!(users.remove(1, 1).is_err());
		assert!(users.remove(3, 1).is_err());
		users.remove(2, 1).unwrap();
		assert!(users.user(2).is_err());
	}

	fn users() -> (Db, Users) {
		let db = Db::open(":memory:", &[SCHEMA]);
		(db.clone(), Users::new(db))
	}

	#[test]
	fn sessions_store_only_a_hash() {
		let (db, users) = users();
		users.add("a", "A", "testtest1", false).unwrap();
		let s = users.new_session(1).unwrap();
		let stored: String = db
			.conn()
			.query_row("SELECT token_hash FROM sessions", [], |r| r.get(0))
			.unwrap();
		assert_eq!(stored, sha256_hex(&s.token));
		assert_eq!(users.session(&s.token).unwrap().user_id, 1);
		assert!(users.session(&stored).is_err());
		// a new password ends the others, the own stays
		let other = users.new_session(1).unwrap();
		store_password(
			&db.conn(),
			1,
			&hash_password("testtest2").unwrap(),
			Some(&s.token),
		)
		.unwrap();
		assert!(users.session(&other.token).is_err());
		users.renew(&s.token).unwrap();
		users.delete_session(&s.token).unwrap();
		assert!(users.session(&s.token).is_err());
	}

	#[test]
	fn plain_sessions_are_dropped() {
		let db = Db::open(
			":memory:",
			&["CREATE TABLE sessions (token TEXT PRIMARY KEY, \
			   user_id INTEGER, created_at INTEGER, expires_at INTEGER); \
			   INSERT INTO sessions VALUES ('t', 1, 0, 0);"],
		);
		let users = Users::new(db.clone());
		let n: i64 = db
			.conn()
			.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
			.unwrap();
		assert_eq!(n, 0);
		users.add("a", "A", "testtest1", false).unwrap();
		assert!(users.new_session(1).is_ok());
	}

	#[tokio::test]
	async fn too_many_fails_says_nothing_about_the_name() {
		let (_db, users) = users();
		users.add("a", "A", "testtest1", false).unwrap();
		// many ips tried both, the known and the unknown name
		for name in ["a", "nobody"] {
			let user_key = format!("user:{name}");
			for i in 0..MAX_FAILS_USER {
				let ip = format!("ip:{i}");
				let keys = login_limits(&user_key, &ip, name == "a");
				assert!(users.fails.try_begin(&keys));
			}
		}
		for name in ["a", "nobody"] {
			assert!(matches!(
				users.login(name, "wrong", "ip-new").await,
				Err(Error::TooManyFails)
			));
		}
	}
}
