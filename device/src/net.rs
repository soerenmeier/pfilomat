//! The server: the players with their portraits, the outbox of what the
//! server doesn't have yet (new guests, changed matches, deleted matches)
//! and the match that was running when the app stopped. Blocking http on
//! threads, the UI looks at `Net::version` to know when something changed.
//! Nothing is kept on the device but the key: the office always has wifi,
//! a restart loads the open match from the server. A match the server
//! refuses is set aside (until it changes again) so it doesn't block the
//! others, the screen says "Nicht gespeichert".

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use gpui::{Image, ImageFormat};
use pfilomat_core::{Input, Settings};
use serde::Deserialize;
use serde_json::Value;

use crate::config;

/// how long to wait before trying again when the server can't be reached
const RETRY: Duration = Duration::from_secs(5);
/// changes come in bursts (darts), the last one is sent
const DEBOUNCE: Duration = Duration::from_millis(150);
/// new users and portraits from the webui
const PLAYERS_REFRESH: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
	Saved,
	Saving,
	Offline,
	/// the server refused a match, it is only here
	Refused,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Guest {
	pub id: String,
	pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ServerUser {
	id: i64,
	name: String,
	avatar: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
struct ServerPlayers {
	users: Vec<ServerUser>,
	guests: Vec<Guest>,
}

/// The match of this device that didn't end, as the server has it
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenMatch {
	pub id: String,
	pub settings: Settings,
	/// milliseconds
	pub started_at: i64,
	pub players: Vec<OpenPlayer>,
	pub inputs: Vec<OpenInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenPlayer {
	User(i64),
	Guest(Guest),
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct OpenInput {
	#[serde(flatten)]
	pub input: Input,
	/// milliseconds
	pub at: i64,
}

#[derive(Clone)]
pub struct User {
	pub id: i64,
	pub name: String,
	pub image: Option<Arc<Image>>,
}

#[derive(Clone, Default)]
pub struct Players {
	pub users: Vec<User>,
	pub guests: Vec<Guest>,
}

#[derive(Default)]
struct Outbox {
	guests: Vec<Guest>,
	/// id: (rev, body)
	matches: HashMap<String, (u64, Value)>,
	deletes: Vec<String>,
	/// matches the server refused, tried again when they change
	refused: HashSet<String>,
}

impl Outbox {
	fn is_empty(&self) -> bool {
		self.guests.is_empty()
			&& self.matches.is_empty()
			&& self.deletes.is_empty()
	}
}

struct Inner {
	key: Option<String>,
	outbox: Outbox,
	/// the last try failed
	offline: bool,
	/// the server didn't take the key
	unauthorized: bool,
	players: Option<Players>,
	refresh_players: bool,
	/// the answer to a code typed on the connect screen
	connect: Option<Result<(), String>>,
	/// the match to go on with, once after the start
	open: Option<OpenMatch>,
}

struct Shared {
	server: String,
	/// keeps the connection to the server between requests
	agent: ureq::Agent,
	inner: Mutex<Inner>,
	/// wakes the sync thread
	sync_cv: Condvar,
	/// wakes the players thread
	players_cv: Condvar,
	version: AtomicU64,
}

impl Shared {
	fn lock(&self) -> MutexGuard<'_, Inner> {
		self.inner.lock().unwrap_or_else(|e| e.into_inner())
	}

	fn changed(&self) {
		self.version.fetch_add(1, Ordering::SeqCst);
	}
}

#[derive(Clone)]
pub struct Net(Arc<Shared>);

enum Fail {
	/// 401: the key isn't valid (anymore), with the key that was sent
	Unauthorized(String),
	/// the server refused it (4xx)
	Refused(u16, String),
	/// no connection or a server error, try again later
	Offline(String),
}

fn agent() -> ureq::Agent {
	ureq::Agent::config_builder()
		.http_status_as_error(false)
		.timeout_global(Some(Duration::from_secs(15)))
		.build()
		.into()
}

impl Net {
	pub fn new(server: String, key: Option<String>) -> Self {
		let net = Net(Arc::new(Shared {
			server: server.trim_end_matches('/').to_string(),
			agent: agent(),
			inner: Mutex::new(Inner {
				refresh_players: key.is_some(),
				key,
				outbox: Outbox::default(),
				offline: false,
				unauthorized: false,
				players: None,
				connect: None,
				open: None,
			}),
			sync_cv: Condvar::new(),
			players_cv: Condvar::new(),
			version: AtomicU64::new(0),
		}));
		let n = net.clone();
		thread::Builder::new()
			.name("sync".into())
			.spawn(move || n.sync_loop())
			.expect("sync thread");
		let n = net.clone();
		thread::Builder::new()
			.name("players".into())
			.spawn(move || n.players_loop())
			.expect("players thread");
		if net.has_key() {
			net.load_open();
		}
		net
	}

	/// Goes up with every change the UI should see.
	pub fn version(&self) -> u64 {
		self.0.version.load(Ordering::SeqCst)
	}

	pub fn has_key(&self) -> bool {
		self.0.lock().key.is_some()
	}

	pub fn sync_state(&self) -> SyncState {
		let inner = self.0.lock();
		if !inner.outbox.refused.is_empty() {
			SyncState::Refused
		} else if inner.offline {
			SyncState::Offline
		} else if inner.outbox.matches.is_empty()
			&& inner.outbox.deletes.is_empty()
		{
			SyncState::Saved
		} else {
			SyncState::Saving
		}
	}

	/// The key isn't taken anymore, once.
	pub fn take_unauthorized(&self) -> bool {
		std::mem::take(&mut self.0.lock().unauthorized)
	}

	/// The players when they were loaded anew, once.
	pub fn take_players(&self) -> Option<Players> {
		self.0.lock().players.take()
	}

	pub fn take_connect(&self) -> Option<Result<(), String>> {
		self.0.lock().connect.take()
	}

	/// The outbox has a change of the match the server doesn't know yet.
	pub fn pending(&self, id: &str) -> bool {
		let inner = self.0.lock();
		inner.outbox.matches.contains_key(id)
			|| inner.outbox.deletes.iter().any(|d| d == id)
	}

	/// The match that was running when the app stopped, once.
	pub fn take_open(&self) -> Option<OpenMatch> {
		self.0.lock().open.take()
	}

	/// Asks the server for the match to go on with, until it answers.
	fn load_open(&self) {
		let net = self.clone();
		thread::spawn(move || {
			loop {
				let Some(key) = net.0.lock().key.clone() else {
					return;
				};
				let res = net.get(&key, "/api/device/matches/open").and_then(
					|mut r| {
						r.body_mut()
							.read_json::<Option<OpenMatch>>()
							.map_err(|e| Fail::Offline(e.to_string()))
					},
				);
				match res {
					Ok(open) => {
						net.0.lock().open = open;
						net.0.changed();
						return;
					}
					Err(Fail::Unauthorized(k)) => return net.unauthorized(&k),
					Err(Fail::Offline(e) | Fail::Refused(_, e)) => {
						eprintln!("open match: {e}");
						thread::sleep(RETRY);
					}
				}
			}
		});
	}

	/// Trades the setup code typed on the connect screen for the key of
	/// this device and keeps it in the data file.
	pub fn pair(&self, code: String) {
		let net = self.clone();
		thread::spawn(move || {
			let res = net.request_pair(&code);
			let mut inner = net.0.lock();
			let res = res.map(|key| {
				if let Err(e) = config::save_key(&key) {
					eprintln!("the key isn't saved: {e}");
				}
				inner.key = Some(key);
				inner.unauthorized = false;
				// it reached the server just now
				inner.offline = false;
				inner.refresh_players = true;
				net.0.players_cv.notify_all();
				net.0.sync_cv.notify_all();
			});
			let ok = res.is_ok();
			inner.connect = Some(res);
			drop(inner);
			if ok {
				net.load_open();
			}
			net.0.changed();
		});
	}

	pub fn add_guest(&self, guest: Guest) {
		self.0.lock().outbox.guests.push(guest);
		self.0.sync_cv.notify_all();
		self.0.changed();
	}

	/// The whole match again, after every change.
	pub fn put_match(&self, id: String, rev: u64, body: Value) {
		let mut inner = self.0.lock();
		inner.outbox.refused.remove(&id);
		inner.outbox.matches.insert(id, (rev, body));
		drop(inner);
		self.0.sync_cv.notify_all();
		self.0.changed();
	}

	pub fn delete_match(&self, id: String) {
		let mut inner = self.0.lock();
		inner.outbox.matches.remove(&id);
		inner.outbox.refused.remove(&id);
		inner.outbox.deletes.push(id);
		drop(inner);
		self.0.sync_cv.notify_all();
		self.0.changed();
	}

	fn request(
		&self,
		key: &str,
		method: &str,
		path: &str,
		body: Option<&Value>,
	) -> Result<ureq::http::Response<ureq::Body>, Fail> {
		let url = format!("{}{path}", self.0.server);
		let agent = &self.0.agent;
		let res = match (method, body) {
			("PUT", Some(b)) => {
				agent.put(&url).header("device-key", key).send_json(b)
			}
			("POST", Some(b)) => {
				agent.post(&url).header("device-key", key).send_json(b)
			}
			("DELETE", _) => {
				agent.delete(&url).header("device-key", key).call()
			}
			_ => agent.get(&url).header("device-key", key).call(),
		};
		let mut resp = res.map_err(|e| Fail::Offline(e.to_string()))?;
		let status = resp.status().as_u16();
		match status {
			200..=299 => Ok(resp),
			401 => Err(Fail::Unauthorized(key.into())),
			400..=499 => {
				let msg = resp
					.body_mut()
					.read_json::<Value>()
					.ok()
					.and_then(|v| v["message"].as_str().map(String::from))
					.unwrap_or_else(|| status.to_string());
				Err(Fail::Refused(status, msg))
			}
			_ => Err(Fail::Offline(format!("server error {status}"))),
		}
	}

	/// `POST /api/device/pair` without a key: the code is it
	fn request_pair(&self, code: &str) -> Result<String, String> {
		let url = format!("{}/api/device/pair", self.0.server);
		let mut resp = self
			.0
			.agent
			.post(&url)
			.send_json(serde_json::json!({ "code": code }))
			.map_err(|e| format!("Keine Verbindung: {e}"))?;
		let status = resp.status().as_u16();
		let body: Value = resp.body_mut().read_json().unwrap_or_default();
		match (status, body["key"].as_str(), body["message"].as_str()) {
			(200..=299, Some(key), _) => Ok(key.to_string()),
			// wrong or old code, too many tries: the server says it
			(400..=499, _, Some(msg)) => Err(msg.to_string()),
			_ => Err(format!("Keine Verbindung: Fehler {status}")),
		}
	}

	fn get(
		&self,
		key: &str,
		path: &str,
	) -> Result<ureq::http::Response<ureq::Body>, Fail> {
		self.request(key, "GET", path, None)
	}

	/// Forgets `key`, unless the device was paired anew meanwhile: a late
	/// answer to the old key must not end the new one
	fn unauthorized(&self, key: &str) {
		let mut inner = self.0.lock();
		if inner.key.as_deref() != Some(key) {
			return;
		}
		inner.key = None;
		inner.unauthorized = true;
		inner.offline = true;
		drop(inner);
		config::forget_key();
		self.0.changed();
	}

	fn sync_loop(&self) {
		let mut inner = self.0.lock();
		loop {
			while inner.key.is_none() || inner.outbox.is_empty() {
				inner = self
					.0
					.sync_cv
					.wait(inner)
					.unwrap_or_else(|e| e.into_inner());
			}
			drop(inner);
			thread::sleep(DEBOUNCE);
			let res = self.send_outbox();
			inner = self.0.lock();
			match res {
				Ok(()) => {
					inner.offline = false;
					drop(inner);
					self.0.changed();
					inner = self.0.lock();
				}
				Err(Fail::Unauthorized(k)) => {
					drop(inner);
					self.unauthorized(&k);
					inner = self.0.lock();
				}
				Err(Fail::Offline(e) | Fail::Refused(_, e)) => {
					eprintln!("sync: {e}");
					inner.offline = true;
					drop(inner);
					self.0.changed();
					inner = self.0.lock();
					// new changes don't wake it: the server is away
					let until = Instant::now() + RETRY;
					while let Some(left) =
						until.checked_duration_since(Instant::now())
					{
						inner = self
							.0
							.sync_cv
							.wait_timeout(inner, left)
							.unwrap_or_else(|e| e.into_inner())
							.0;
					}
				}
			}
		}
	}

	/// Sends everything in the outbox, one after the other.
	fn send_outbox(&self) -> Result<(), Fail> {
		loop {
			let inner = self.0.lock();
			let Some(key) = inner.key.clone() else {
				return Ok(());
			};
			if let Some(g) = inner.outbox.guests.first().cloned() {
				drop(inner);
				let body = serde_json::json!({ "id": g.id, "name": g.name });
				match self.request(
					&key,
					"POST",
					"/api/device/guests",
					Some(&body),
				) {
					Ok(_) => {}
					Err(Fail::Refused(s, m)) => {
						eprintln!("guest {} not taken: {s} {m}", g.id)
					}
					Err(e) => return Err(e),
				}
				self.0.lock().outbox.guests.retain(|x| x.id != g.id);
				continue;
			}
			if let Some((id, (rev, body))) = inner
				.outbox
				.matches
				.iter()
				.next()
				.map(|(k, v)| (k.clone(), v.clone()))
			{
				drop(inner);
				let path = format!("/api/device/matches/{id}");
				let refused =
					match self.request(&key, "PUT", &path, Some(&body)) {
						Ok(_) => false,
						// it won't take it as it is: set aside, the others
						// go on (only a timeout or too many come again)
						Err(Fail::Refused(s, m)) if s != 408 && s != 429 => {
							eprintln!("match {id} not saved: {s} {m}");
							true
						}
						Err(e) => return Err(e),
					};
				let mut inner = self.0.lock();
				// only done when it didn't change meanwhile
				if inner.outbox.matches.get(&id).is_some_and(|m| m.0 == rev) {
					inner.outbox.matches.remove(&id);
					if refused {
						inner.outbox.refused.insert(id);
					}
				}
				drop(inner);
				self.0.changed();
				continue;
			}
			if let Some(id) = inner.outbox.deletes.first().cloned() {
				drop(inner);
				let path = format!("/api/device/matches/{id}");
				match self.request(&key, "DELETE", &path, None) {
					Ok(_) | Err(Fail::Refused(404, _)) => {}
					Err(Fail::Refused(s, m)) => {
						eprintln!("delete of {id} not taken: {s} {m}")
					}
					Err(e) => return Err(e),
				}
				self.0.lock().outbox.deletes.retain(|x| *x != id);
				self.0.changed();
				continue;
			}
			return Ok(());
		}
	}

	fn players_loop(&self) {
		// the portraits by user, with the time of their change
		let mut avatars: HashMap<i64, (i64, Arc<Image>)> = HashMap::new();
		let mut inner = self.0.lock();
		loop {
			let mut next = Instant::now() + PLAYERS_REFRESH;
			while !inner.refresh_players || inner.key.is_none() {
				let left = next.saturating_duration_since(Instant::now());
				let (i, timeout) = self
					.0
					.players_cv
					.wait_timeout(inner, left)
					.unwrap_or_else(|e| e.into_inner());
				inner = i;
				if timeout.timed_out() {
					inner.refresh_players = true;
					next = Instant::now() + PLAYERS_REFRESH;
				}
			}
			inner.refresh_players = false;
			let key = inner.key.clone().unwrap_or_default();
			drop(inner);
			match self.load_players(&key, &mut avatars) {
				Ok(players) => {
					self.0.lock().players = Some(players);
					self.0.changed();
				}
				Err(Fail::Unauthorized(k)) => self.unauthorized(&k),
				Err(Fail::Offline(e) | Fail::Refused(_, e)) => {
					eprintln!("players: {e}");
					// soon again
					thread::sleep(RETRY * 2);
					self.0.lock().refresh_players = true;
				}
			}
			inner = self.0.lock();
		}
	}

	fn load_players(
		&self,
		key: &str,
		avatars: &mut HashMap<i64, (i64, Arc<Image>)>,
	) -> Result<Players, Fail> {
		let data: ServerPlayers = self
			.get(key, "/api/device/players")?
			.body_mut()
			.read_json()
			.map_err(|e| Fail::Offline(e.to_string()))?;
		let mut users = Vec::with_capacity(data.users.len());
		for u in data.users {
			let image = match u.avatar {
				None => None,
				Some(v) => match avatars.get(&u.id) {
					Some((cached, img)) if *cached == v => Some(img.clone()),
					_ => match self.avatar(key, u.id, v) {
						Ok(img) => {
							avatars.insert(u.id, (v, img.clone()));
							Some(img)
						}
						Err(e @ Fail::Unauthorized(_)) => return Err(e),
						Err(_) => None,
					},
				},
			};
			users.push(User {
				id: u.id,
				name: u.name,
				image,
			});
		}
		Ok(Players {
			users,
			guests: data.guests,
		})
	}

	fn avatar(&self, key: &str, id: i64, v: i64) -> Result<Arc<Image>, Fail> {
		let mut resp = self.get(key, &format!("/api/avatars/{id}?v={v}"))?;
		let format = resp
			.headers()
			.get("content-type")
			.and_then(|h| h.to_str().ok())
			.and_then(ImageFormat::from_mime_type)
			.unwrap_or(ImageFormat::JPEG);
		let bytes = resp
			.body_mut()
			.read_to_vec()
			.map_err(|e| Fail::Offline(e.to_string()))?;
		Ok(Arc::new(Image::from_bytes(format, bytes)))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn open_match_from_the_server() {
		let open: Option<OpenMatch> = serde_json::from_str(
			r#"{"id":"m","settings":{"game":"x01","start":501,
			"doubleOut":true},"startedAt":5,
			"players":[{"user":1},{"guest":{"id":"g","name":"Gast"}}],
			"inputs":[{"kind":"dart","segment":20,"mult":3,"at":6,
			"receivedAt":1},{"kind":"undo","at":7,"receivedAt":1}]}"#,
		)
		.unwrap();
		let open = open.unwrap();
		let OpenPlayer::Guest(guest) = &open.players[1] else {
			panic!("a guest");
		};
		assert_eq!(guest.name, "Gast");
		assert_eq!(open.inputs[1].input, Input::Undo);
		assert_eq!(open.inputs[1].at, 7);
		let none: Option<OpenMatch> = serde_json::from_str("null").unwrap();
		assert!(none.is_none());
	}
}
