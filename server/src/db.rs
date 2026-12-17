//! The sqlite database, one connection shared by the modules

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

#[derive(Clone)]
pub struct Db {
	conn: Arc<Mutex<Connection>>,
}

impl Db {
	/// Opens the database and creates the tables of the modules
	pub fn open(path: &str, schemas: &[&str]) -> Self {
		if let Some(dir) = std::path::Path::new(path).parent()
			&& !dir.as_os_str().is_empty()
		{
			std::fs::create_dir_all(dir)
				.expect("could not create the data dir");
		}
		let conn = Connection::open(path).expect("could not open the database");
		conn.execute_batch(
			"PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; \
			 PRAGMA busy_timeout = 5000;",
		)
		.unwrap();
		for schema in schemas {
			conn.execute_batch(schema)
				.expect("could not create the tables");
		}

		Self {
			conn: Arc::new(Mutex::new(conn)),
		}
	}

	pub fn conn(&self) -> MutexGuard<'_, Connection> {
		self.conn.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

/// Adds the columns a table doesn't have yet (databases made before they
/// came), returns which were added
pub fn add_columns<'a>(
	conn: &Connection,
	columns: &[(&'a str, &'a str, &str)],
) -> rusqlite::Result<Vec<(&'a str, &'a str)>> {
	let mut added = vec![];
	for (table, column, ddl) in columns {
		let has: bool = conn.query_row(
			"SELECT COUNT(*) > 0 FROM pragma_table_info(?) WHERE name = ?",
			[table, column],
			|r| r.get(0),
		)?;
		if !has {
			conn.execute_batch(&format!(
				"ALTER TABLE {table} ADD COLUMN {column} {ddl}"
			))?;
			added.push((*table, *column));
		}
	}
	Ok(added)
}

/// in seconds
pub fn now() -> i64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap()
		.as_secs() as i64
}

/// 64 hex characters, for session tokens and device keys
pub fn random_token() -> String {
	use rand::Rng as _;

	let mut bytes = [0u8; 32];
	rand::rng().fill(&mut bytes);
	bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// sha256 as hex: what is stored of tokens, keys and codes, so a leaked
/// database doesn't log anyone in
pub fn sha256_hex(s: &str) -> String {
	use sha2::{Digest as _, Sha256};

	Sha256::digest(s.as_bytes())
		.iter()
		.map(|b| format!("{b:02x}"))
		.collect()
}
