//! Typing for the live view: its compositor can only inject touch, so the
//! browser sends what is typed to a unix socket of the app. Only in debug
//! builds (the live view's) and when `PFILOMAT_DEV_INPUT` names the socket,
//! never on the device.
//!
//! One line per input: `text <what was typed>` or `key enter|backspace|escape`.

use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, BufRead, BufReader, Read as _};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

/// Only this user types: the socket is the keyboard. It is bound in a
/// directory only this user can enter and moved into place once it is
/// 0600, else another user could connect between bind and chmod.
fn bind(path: &str) -> io::Result<UnixListener> {
	let dir = format!("{path}.new");
	let tmp = format!("{dir}/socket");
	let clean = || {
		let _ = fs::remove_file(&tmp);
		let _ = fs::remove_dir(&dir);
	};
	clean();
	let _ = fs::remove_file(path);
	DirBuilder::new().mode(0o700).create(&dir)?;
	let listener = UnixListener::bind(&tmp).and_then(|l| {
		fs::set_permissions(&tmp, Permissions::from_mode(0o600))?;
		fs::rename(&tmp, path)?;
		Ok(l)
	});
	clean();
	listener
}

pub enum DevKey {
	Text(String),
	Key(String),
}

/// longer lines are cut, nobody types that much at once
const MAX_LINE: u64 = 1024;

#[derive(Clone)]
pub struct DevInput(Arc<Mutex<Vec<DevKey>>>);

impl DevInput {
	pub fn start() -> Option<Self> {
		if !cfg!(debug_assertions) {
			return None;
		}
		let path = std::env::var("PFILOMAT_DEV_INPUT").ok()?;
		let listener = match bind(&path) {
			Ok(l) => l,
			Err(e) => {
				eprintln!("no dev input at {path}: {e}");
				return None;
			}
		};
		let input = Self(Arc::default());
		let queue = input.clone();
		thread::spawn(move || {
			for stream in listener.incoming().flatten() {
				let mut lines = BufReader::new(stream);
				let mut buf = Vec::new();
				loop {
					buf.clear();
					// at most a line of MAX_LINE, the rest of it is skipped
					let n = match (&mut lines)
						.take(MAX_LINE)
						.read_until(b'\n', &mut buf)
					{
						Ok(0) | Err(_) => break,
						Ok(n) => n,
					};
					// too long: dropped with the rest of it
					if n as u64 == MAX_LINE && buf.last() != Some(&b'\n') {
						if skip_line(&mut lines).is_err() {
							break;
						}
						continue;
					}
					let line = String::from_utf8_lossy(&buf);
					let line = line.trim_end_matches(['\n', '\r']);
					let key = match line.split_once(' ') {
						Some(("text", t)) => DevKey::Text(t.to_string()),
						Some(("key", k)) => DevKey::Key(k.to_string()),
						_ => continue,
					};
					queue
						.0
						.lock()
						.unwrap_or_else(PoisonError::into_inner)
						.push(key);
				}
			}
		});
		Some(input)
	}

	pub fn take(&self) -> Vec<DevKey> {
		std::mem::take(
			&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner),
		)
	}
}

/// Reads up to the next newline without keeping it.
fn skip_line(r: &mut impl BufRead) -> std::io::Result<()> {
	loop {
		let buf = r.fill_buf()?;
		if buf.is_empty() {
			return Ok(());
		}
		match buf.iter().position(|b| *b == b'\n') {
			Some(i) => {
				r.consume(i + 1);
				return Ok(());
			}
			None => {
				let n = buf.len();
				r.consume(n);
			}
		}
	}
}
