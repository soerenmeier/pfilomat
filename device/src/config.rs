//! Where the server is and the key of this device.
//!
//! - `PFILOMAT_SERVER`: the server, default https://pfil.omat.li
//! - `PFILOMAT_DEVICE_KEY`: the key when none was got with a setup code,
//!   the connect screen is skipped
//! - `PFILOMAT_DATA`: where the key got with the setup code is kept,
//!   default `$XDG_DATA_HOME/pfilomat` or `~/.local/share/pfilomat`

use std::path::PathBuf;
use std::{env, fs, io};

use serde::{Deserialize, Serialize};

pub const DEFAULT_SERVER: &str = "https://pfil.omat.li";

pub fn server() -> String {
	env::var("PFILOMAT_SERVER")
		.ok()
		.filter(|s| !s.trim().is_empty())
		.unwrap_or_else(|| DEFAULT_SERVER.into())
}

pub fn data_dir() -> PathBuf {
	if let Some(d) = env::var_os("PFILOMAT_DATA").filter(|d| !d.is_empty()) {
		return d.into();
	}
	if let Some(d) = env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
		return PathBuf::from(d).join("pfilomat");
	}
	let home = env::var_os("HOME").unwrap_or_else(|| "/".into());
	PathBuf::from(home).join(".local/share/pfilomat")
}

fn key_file() -> PathBuf {
	data_dir().join("device.json")
}

#[derive(Serialize, Deserialize)]
struct Stored {
	key: String,
}

/// The key got with the setup code, else the one from the environment: a
/// device paired anew keeps its new key even when the old one is still set
pub fn key() -> Option<String> {
	let stored = fs::read(key_file())
		.ok()
		.and_then(|d| serde_json::from_slice::<Stored>(&d).ok())
		.map(|s| s.key)
		.filter(|k| !k.is_empty());
	stored.or_else(|| {
		env::var("PFILOMAT_DEVICE_KEY")
			.ok()
			.map(|k| k.trim().to_string())
			.filter(|k| !k.is_empty())
	})
}

/// Only for this user: the key lets anyone write matches
pub fn save_key(key: &str) -> io::Result<()> {
	use std::io::Write as _;
	use std::os::unix::fs::OpenOptionsExt as _;

	fs::create_dir_all(data_dir())?;
	let data = serde_json::to_vec(&Stored { key: key.into() })?;
	let path = key_file();
	// written aside and moved over: the old key stays until the new one is
	// complete, and a file from before can't keep its rights (mode only
	// sets new ones)
	let tmp = path.with_extension("json.new");
	let _ = fs::remove_file(&tmp);
	let mut file = fs::OpenOptions::new()
		.write(true)
		.create_new(true)
		.mode(0o600)
		.open(&tmp)?;
	file.write_all(&data)?;
	file.sync_all()?;
	fs::rename(tmp, path)
}

/// The server didn't take the key anymore.
pub fn forget_key() {
	let _ = fs::remove_file(key_file());
}
