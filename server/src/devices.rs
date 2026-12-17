//! The devices that enter the scores, like the Surface at the board
//!
//! An admin adds a device in the webui and gets a 6 digit setup code, valid
//! for an hour and only once. The device types it (`POST /api/device/pair`)
//! and gets its key back; only hashes of codes and keys are stored. The
//! device sends the key as the `device-key` header. With it the device can
//! read the players and write its own matches, nothing else. A new code for
//! a device ends its old key.
//!
//! A million codes are few: wrong codes are counted per ip like wrong
//! passwords (see `limit`, an ipv6 client per /48) and a code lives only an
//! hour. Many ips together are stopped by the count over all: after
//! `MAX_CODE_FAILS` wrong codes in the window every open code ends and has
//! to be made again in the webui. That is a bother, but no lock-out: a new
//! code works right away.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::{ConnectInfo, FromRef, FromRequestParts, Path, State};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::db::{Db, add_columns, now, random_token, sha256_hex as hash};
use crate::error::{Error, Result};
use crate::limit::{FAIL_WINDOW, Fails, Limit, client_ip, ip_group};
use crate::users::{Admin, Authed, check_name};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS devices (
	id INTEGER PRIMARY KEY,
	name TEXT NOT NULL,
	-- sha256 of the key, hex
	key_hash TEXT NOT NULL UNIQUE,
	created_at INTEGER NOT NULL,
	last_seen INTEGER,
	-- sha256 of the setup code, hex, until it is used or a new one is made
	code_hash TEXT,
	-- seconds
	code_expires INTEGER
);
";

/// a setup code works this long, in seconds: enough to walk to the board
const CODE_VALID: i64 = 3600;
/// wrong codes from an ip before it has to wait (see `limit::FAIL_WINDOW`)
const MAX_CODE_FAILS_IP: u32 = 10;
/// wrong codes from all ips before every open code ends: a guess over all
/// of them has 50 tries in a million per code
const MAX_CODE_FAILS: u32 = 50;

fn migrate(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
	add_columns(
		conn,
		&[
			("devices", "code_hash", "TEXT"),
			("devices", "code_expires", "INTEGER"),
		],
	)?;
	Ok(())
}

/// last_seen is written at most this often, in seconds
const SEEN_EVERY: i64 = 60;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
	pub id: i64,
	pub name: String,
	pub created_at: i64,
	pub last_seen: Option<i64>,
	/// seconds, when the open setup code ends, None without one
	pub code_expires: Option<i64>,
}

/// A setup code, only shown when it is made
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
	pub code: String,
	/// seconds
	pub expires_at: i64,
}

#[derive(Clone)]
pub struct Devices {
	db: Db,
	/// wrong codes per ip
	fails: Fails,
	/// wrong codes from all ips and the first of them
	all_fails: Arc<Mutex<(u32, i64)>>,
}

impl Devices {
	pub fn new(db: Db) -> Self {
		migrate(&db.conn()).expect("could not migrate the devices");
		Self {
			db,
			fails: Fails::default(),
			all_fails: Arc::default(),
		}
	}

	/// A new device and its setup code; it has no key until it pairs
	fn create(&self, name: &str) -> Result<(Device, Code)> {
		let name = check_name(name)?;
		let conn = self.db.conn();
		// a key nobody knows, the column needs one
		conn.execute(
			"INSERT INTO devices (name, key_hash, created_at) VALUES (?, ?, ?)",
			params![name, hash(&random_token()), now()],
		)?;
		let id = conn.last_insert_rowid();
		drop(conn);
		let code = self.new_code(id)?;
		Ok((self.get(id)?, code))
	}

	/// A new setup code, the old key and code stop working
	fn new_code(&self, id: i64) -> Result<Code> {
		use rand::Rng as _;

		let mut conn = self.db.conn();
		let tx = conn.transaction()?;
		tx.execute(
			"UPDATE devices SET code_hash = NULL, code_expires = NULL \
			 WHERE code_expires <= ?",
			[now()],
		)?;
		// two open codes can't be the same
		let code = loop {
			let code = format!("{:06}", rand::rng().random_range(0..1_000_000));
			let taken = tx
				.query_row(
					"SELECT 1 FROM devices WHERE code_hash = ?",
					[hash(&code)],
					|_| Ok(()),
				)
				.optional()?
				.is_some();
			if !taken {
				break code;
			}
		};
		let expires_at = now() + CODE_VALID;
		let n = tx.execute(
			"UPDATE devices SET key_hash = ?, code_hash = ?, \
			 code_expires = ? WHERE id = ?",
			params![hash(&random_token()), hash(&code), expires_at, id],
		)?;
		if n == 0 {
			return Err(Error::NotFound);
		}
		tx.commit()?;
		Ok(Code { code, expires_at })
	}

	/// The device typed its code: returns its key, once
	fn pair(&self, code: &str, ip: &str) -> Result<String> {
		let ip_key = format!("pair-ip:{}", ip_group(ip, 48));
		let keys = &[Limit::new(&ip_key, MAX_CODE_FAILS_IP)];
		// counted before it is checked, parallel tries can't get past it
		if !self.fails.try_begin(keys) {
			return Err(Error::TooManyCodes);
		}
		let wrong = || {
			Error::Invalid("Der Code stimmt nicht oder ist abgelaufen".into())
		};
		let code = code.trim();
		if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
			return Err(wrong());
		}
		let key = random_token();
		// the code goes with the key, a second try with it finds nothing
		let n = self.db.conn().execute(
			"UPDATE devices SET key_hash = ?, code_hash = NULL, \
			 code_expires = NULL WHERE code_hash = ? AND code_expires > ?",
			params![hash(&key), hash(code), now()],
		)?;
		if n == 0 {
			self.count_wrong()?;
			return Err(wrong());
		}
		self.fails.succeeded(keys);
		Ok(key)
	}

	/// A wrong code from any ip, too many end all open codes
	fn count_wrong(&self) -> Result<()> {
		let mut all = self
			.all_fails
			.lock()
			.unwrap_or_else(PoisonError::into_inner);
		if all.1 + FAIL_WINDOW <= now() {
			*all = (0, now());
		}
		all.0 += 1;
		if all.0 < MAX_CODE_FAILS {
			return Ok(());
		}
		*all = (0, now());
		let n = self.db.conn().execute(
			"UPDATE devices SET code_hash = NULL, code_expires = NULL \
			 WHERE code_hash IS NOT NULL",
			[],
		)?;
		tracing::warn!(
			"{MAX_CODE_FAILS} wrong setup codes within {} minutes, \
			 ended {n} open codes",
			FAIL_WINDOW / 60
		);
		Ok(())
	}

	fn get(&self, id: i64) -> Result<Device> {
		self.db
			.conn()
			.query_row(
				"SELECT id, name, created_at, last_seen, \
				 CASE WHEN code_expires > ?2 THEN code_expires END \
				 FROM devices WHERE id = ?1",
				params![id, now()],
				device_row,
			)
			.optional()?
			.ok_or(Error::NotFound)
	}

	fn all(&self) -> Result<Vec<Device>> {
		let conn = self.db.conn();
		let mut stmt = conn.prepare(
			"SELECT id, name, created_at, last_seen, \
			 CASE WHEN code_expires > ? THEN code_expires END \
			 FROM devices ORDER BY id",
		)?;
		let devices = stmt
			.query_map([now()], device_row)?
			.collect::<rusqlite::Result<_>>()?;
		Ok(devices)
	}

	/// The matches stay, they just don't have a device anymore
	fn remove(&self, id: i64) -> Result<()> {
		let n = self
			.db
			.conn()
			.execute("DELETE FROM devices WHERE id = ?", [id])?;
		if n == 0 {
			return Err(Error::NotFound);
		}
		Ok(())
	}

	/// The device of a key, notes that it was seen
	fn by_key(&self, key: &str) -> Result<i64> {
		let conn = self.db.conn();
		let (id, seen): (i64, Option<i64>) = conn
			.query_row(
				"SELECT id, last_seen FROM devices WHERE key_hash = ?",
				[hash(key)],
				|r| Ok((r.get(0)?, r.get(1)?)),
			)
			.optional()?
			.ok_or(Error::InvalidDeviceKey)?;
		if seen.is_none_or(|s| s + SEEN_EVERY < now()) {
			conn.execute(
				"UPDATE devices SET last_seen = ? WHERE id = ?",
				params![now(), id],
			)?;
		}
		Ok(id)
	}
}

fn device_row(r: &rusqlite::Row) -> rusqlite::Result<Device> {
	Ok(Device {
		id: r.get(0)?,
		name: r.get(1)?,
		created_at: r.get(2)?,
		last_seen: r.get(3)?,
		code_expires: r.get(4)?,
	})
}

/// Extractor that only succeeds with a valid `device-key` header
pub struct DeviceAuth {
	pub device_id: i64,
}

impl<S> FromRequestParts<S> for DeviceAuth
where
	Devices: FromRef<S>,
	S: Send + Sync,
{
	type Rejection = Error;

	async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
		let key = parts
			.headers
			.get("device-key")
			.and_then(|v| v.to_str().ok())
			.ok_or(Error::InvalidDeviceKey)?;
		let devices = Devices::from_ref(state);
		Ok(Self {
			device_id: devices.by_key(key)?,
		})
	}
}

/// A logged in user or a device, both may see the players
pub enum Reader {
	User(i64),
	Device(i64),
}

impl FromRequestParts<AppState> for Reader {
	type Rejection = Error;

	async fn from_request_parts(
		parts: &mut Parts,
		state: &AppState,
	) -> Result<Self> {
		if parts.headers.contains_key("device-key") {
			let d = DeviceAuth::from_request_parts(parts, state).await?;
			return Ok(Self::Device(d.device_id));
		}
		let authed = Authed::from_request_parts(parts, state).await?;
		Ok(Self::User(authed.user_id))
	}
}

#[derive(Debug, Deserialize)]
struct NewDevice {
	name: String,
}

#[derive(Debug, Serialize)]
struct Created {
	device: Device,
	#[serde(flatten)]
	code: Code,
}

async fn list(
	State(devices): State<Devices>,
	_admin: Admin,
) -> Result<Json<Vec<Device>>> {
	Ok(Json(devices.all()?))
}

async fn create(
	State(devices): State<Devices>,
	_admin: Admin,
	Json(req): Json<NewDevice>,
) -> Result<Json<Created>> {
	let (device, code) = devices.create(&req.name)?;
	Ok(Json(Created { device, code }))
}

/// A new setup code for a device, its old key stops working
async fn new_code(
	State(devices): State<Devices>,
	_admin: Admin,
	Path(id): Path<i64>,
) -> Result<Json<Created>> {
	let code = devices.new_code(id)?;
	Ok(Json(Created {
		device: devices.get(id)?,
		code,
	}))
}

#[derive(Debug, Deserialize)]
struct PairReq {
	code: String,
}

/// The device trades its setup code for its key, no auth: the code is it
async fn pair(
	State(devices): State<Devices>,
	ConnectInfo(peer): ConnectInfo<SocketAddr>,
	headers: HeaderMap,
	Json(req): Json<PairReq>,
) -> Result<Json<serde_json::Value>> {
	let key = devices.pair(&req.code, &client_ip(peer, &headers))?;
	Ok(Json(serde_json::json!({ "key": key })))
}

async fn remove(
	State(devices): State<Devices>,
	_admin: Admin,
	Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>> {
	devices.remove(id)?;
	Ok(Json(serde_json::json!({})))
}

pub fn routes() -> Router<AppState> {
	Router::new()
		.route("/admin/devices", get(list).post(create))
		.route("/admin/devices/{id}", delete(remove))
		.route("/admin/devices/{id}/code", post(new_code))
		.route("/device/pair", post(pair))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn setup() -> (Db, Devices) {
		let db = Db::open(":memory:", &[SCHEMA]);
		(db.clone(), Devices::new(db))
	}

	#[test]
	fn pair_with_the_code() {
		let (db, devices) = setup();
		let (device, code) = devices.create("Surface").unwrap();
		assert_eq!(code.code.len(), 6);
		assert!(devices.get(device.id).unwrap().code_expires.is_some());
		let key = devices.pair(&code.code, "ip1").unwrap();
		assert_eq!(devices.by_key(&key).unwrap(), device.id);
		assert!(devices.get(device.id).unwrap().code_expires.is_none());
		// only hashes are stored
		let (k, c): (String, Option<String>) = db
			.conn()
			.query_row("SELECT key_hash, code_hash FROM devices", [], |r| {
				Ok((r.get(0)?, r.get(1)?))
			})
			.unwrap();
		assert_eq!(k, hash(&key));
		assert!(c.is_none());
		devices.remove(device.id).unwrap();
		assert!(devices.by_key(&key).is_err());
	}

	#[test]
	fn a_code_works_once() {
		let (_db, devices) = setup();
		let (_, code) = devices.create("Surface").unwrap();
		let key = devices.pair(&code.code, "ip1").unwrap();
		assert!(matches!(
			devices.pair(&code.code, "ip1"),
			Err(Error::Invalid(_))
		));
		// the key from the first stays
		assert!(devices.by_key(&key).is_ok());
	}

	#[test]
	fn a_code_expires() {
		let (db, devices) = setup();
		let (device, code) = devices.create("Surface").unwrap();
		assert!(code.expires_at >= now() + CODE_VALID - 5);
		// an hour, not a day
		assert!(code.expires_at <= now() + 3600);
		db.conn()
			.execute(
				"UPDATE devices SET code_expires = ? WHERE id = ?",
				params![now() - 1, device.id],
			)
			.unwrap();
		assert!(devices.get(device.id).unwrap().code_expires.is_none());
		assert!(devices.pair(&code.code, "ip1").is_err());
	}

	#[test]
	fn a_new_code_ends_the_old_key() {
		let (_db, devices) = setup();
		let (device, code) = devices.create("Surface").unwrap();
		let key = devices.pair(&code.code, "ip1").unwrap();
		let old = devices.new_code(device.id).unwrap();
		assert!(devices.by_key(&key).is_err());
		let again = devices.new_code(device.id).unwrap();
		// the code before is gone too
		if old.code != again.code {
			assert!(devices.pair(&old.code, "ip1").is_err());
		}
		let key2 = devices.pair(&again.code, "ip1").unwrap();
		assert_eq!(devices.by_key(&key2).unwrap(), device.id);
		assert!(matches!(devices.new_code(99), Err(Error::NotFound)));
	}

	#[test]
	fn wrong_codes_are_limited() {
		let (_db, devices) = setup();
		let (_, code) = devices.create("Surface").unwrap();
		let wrong = if code.code == "000000" {
			"000001"
		} else {
			"000000"
		};
		for _ in 0..MAX_CODE_FAILS_IP {
			assert!(matches!(
				devices.pair(wrong, "ip1"),
				Err(Error::Invalid(_))
			));
		}
		// now even the right one waits
		assert!(matches!(
			devices.pair(&code.code, "ip1"),
			Err(Error::TooManyCodes)
		));
		// others can't block it: another ip still pairs
		assert!(devices.pair(&code.code, "ip-other").is_ok());
	}

	#[test]
	fn ipv6_counts_by_48() {
		let (_db, devices) = setup();
		for i in 0..MAX_CODE_FAILS_IP {
			let ip = format!("2001:db8:1:{i:x}::1");
			assert!(matches!(devices.pair("abc", &ip), Err(Error::Invalid(_))));
		}
		assert!(matches!(
			devices.pair("abc", "2001:db8:1:ffff::1"),
			Err(Error::TooManyCodes)
		));
		assert!(devices.pair("abc", "2001:db8:2::1").is_err());
	}

	#[test]
	fn many_wrong_codes_end_all_codes() {
		let (_db, devices) = setup();
		let (a, code_a) = devices.create("Surface").unwrap();
		let (b, code_b) = devices.create("Tablet").unwrap();
		let mut wrong = (0..)
			.map(|i| format!("{i:06}"))
			.filter(|c| *c != code_a.code && *c != code_b.code);
		// malformed ones guess nothing and don't count
		for i in 0..MAX_CODE_FAILS * 2 {
			assert!(devices.pair("12", &format!("ip-x{i}")).is_err());
		}
		for i in 0..MAX_CODE_FAILS - 1 {
			let code = wrong.next().unwrap();
			assert!(devices.pair(&code, &format!("ip-{i}")).is_err());
		}
		assert!(devices.get(a.id).unwrap().code_expires.is_some());
		let code = wrong.next().unwrap();
		assert!(devices.pair(&code, "ip-last").is_err());
		// every open code ended, a new one works right away
		assert!(devices.get(a.id).unwrap().code_expires.is_none());
		assert!(devices.get(b.id).unwrap().code_expires.is_none());
		assert!(devices.pair(&code_a.code, "ip-a").is_err());
		let again = devices.new_code(a.id).unwrap();
		assert!(devices.pair(&again.code, "ip-a").is_ok());
	}
}
