//! Counts failed attempts per key (an ip, a username) so passwords and
//! pairing codes can't be guessed: a key that failed too often within the
//! window has to wait.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use axum::http::HeaderMap;

use crate::db::now;

pub const FAIL_WINDOW: i64 = 15 * 60;
/// Keys counted at once, keeps the memory bounded
const MAX_FAIL_KEYS: usize = 10_000;

/// A key and the failed attempts it may have
#[derive(Debug, Clone, Copy)]
pub struct Limit<'a> {
	key: &'a str,
	max: u32,
	kept: bool,
}

impl<'a> Limit<'a> {
	pub fn new(key: &'a str, max: u32) -> Self {
		Self {
			key,
			max,
			kept: false,
		}
	}

	/// Never forgotten when the map is full, else many ips could push it
	/// out and guess again. Only for keys of which there are few, like the
	/// usernames that exist.
	pub fn kept(key: &'a str, max: u32) -> Self {
		Self {
			key,
			max,
			kept: true,
		}
	}
}

type Counts = HashMap<String, (u32, i64)>;

#[derive(Default)]
struct Inner {
	/// at most `MAX_FAIL_KEYS`, the oldest go first
	keys: Counts,
	kept: Counts,
}

impl Inner {
	fn map(&mut self, l: &Limit) -> &mut Counts {
		if l.kept {
			&mut self.kept
		} else {
			&mut self.keys
		}
	}
}

/// The failed attempts per key: count and the first one
#[derive(Clone, Default)]
pub struct Fails(Arc<Mutex<Inner>>);

impl Fails {
	/// Counts an attempt of the keys (username, ip) with their limit
	/// before the password is checked, so parallel requests can't get past
	/// the limit. False when one of them failed too often.
	pub fn try_begin(&self, limits: &[Limit]) -> bool {
		let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
		let open = |_: &String, (_, first): &mut (u32, i64)| {
			*first + FAIL_WINDOW > now()
		};
		inner.keys.retain(open);
		inner.kept.retain(open);
		let allowed = limits
			.iter()
			.all(|l| inner.map(l).get(l.key).is_none_or(|(n, _)| *n < l.max));
		if allowed {
			// full: forget the oldest instead of refusing everyone, many
			// ips can't lock us out that way
			let new = limits
				.iter()
				.filter(|l| !l.kept && !inner.keys.contains_key(l.key))
				.count();
			let over = (inner.keys.len() + new).saturating_sub(MAX_FAIL_KEYS);
			if over > 0 {
				let mut by_age: Vec<(i64, String)> = inner
					.keys
					.iter()
					.map(|(k, (_, first))| (*first, k.clone()))
					.collect();
				by_age.sort_unstable();
				for (_, k) in by_age.into_iter().take(over) {
					inner.keys.remove(&k);
				}
			}
			for l in limits {
				inner
					.map(l)
					.entry(l.key.to_string())
					.or_insert((0, now()))
					.0 += 1;
			}
		}
		allowed
	}

	/// A correct login forgets the failed ones
	pub fn succeeded(&self, limits: &[Limit]) {
		let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
		for l in limits {
			inner.map(l).remove(l.key);
		}
	}
}

/// The ip of an ipv4 client, of an ipv6 client its network of `v6_prefix`
/// bits: a /64 usually belongs to a single home or server, a /48 to a
/// single customer
pub fn ip_group(ip: &str, v6_prefix: u8) -> String {
	match ip.parse::<IpAddr>().map(|ip| ip.to_canonical()) {
		Ok(IpAddr::V6(v6)) => {
			let mask = u128::MAX.checked_shl(128 - v6_prefix as u32);
			let net = Ipv6Addr::from(u128::from(v6) & mask.unwrap_or(0));
			format!("{net}/{v6_prefix}")
		}
		Ok(IpAddr::V4(v4)) => v4.to_string(),
		Err(_) => ip.to_string(),
	}
}

/// The ip of the client: behind the proxy (nginx of genco, on the same
/// host) the one it sets in X-Real-IP, from anywhere else the peer itself,
/// so a client can't pick a new ip for every try
pub fn client_ip(peer: SocketAddr, headers: &HeaderMap) -> String {
	// a dual stack socket sees ipv4 clients as ::ffff:a.b.c.d
	let peer = peer.ip().to_canonical();
	let real = headers.get("x-real-ip").and_then(|v| v.to_str().ok());
	match real {
		Some(ip) if peer.is_loopback() => ip.to_string(),
		_ => peer.to_string(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ipv6_counts_by_its_network() {
		assert_eq!(ip_group("2001:db8:1:2:aaaa::1", 64), "2001:db8:1:2::/64");
		assert_eq!(ip_group("2001:db8:1:2:bbbb::9", 64), "2001:db8:1:2::/64");
		assert_eq!(ip_group("2001:db8:1:2:bbbb::9", 48), "2001:db8:1::/48");
		assert_eq!(ip_group("2001:db8:1:ffff::9", 48), "2001:db8:1::/48");
		assert_eq!(ip_group("192.0.2.4", 64), "192.0.2.4");
		// mapped ipv4 addresses count each, not all as one network
		assert_eq!(ip_group("::ffff:192.0.2.4", 64), "192.0.2.4");
		assert_eq!(ip_group("::ffff:192.0.2.5", 48), "192.0.2.5");
	}

	#[test]
	fn real_ip_only_from_the_proxy() {
		let mut headers = HeaderMap::new();
		headers.insert("x-real-ip", "192.0.2.9".parse().unwrap());
		let proxy: SocketAddr = "127.0.0.1:4000".parse().unwrap();
		let mapped: SocketAddr = "[::ffff:127.0.0.1]:4000".parse().unwrap();
		let other: SocketAddr = "198.51.100.3:4000".parse().unwrap();
		let other6: SocketAddr = "[::ffff:198.51.100.3]:4000".parse().unwrap();
		assert_eq!(client_ip(proxy, &headers), "192.0.2.9");
		assert_eq!(client_ip(mapped, &headers), "192.0.2.9");
		assert_eq!(client_ip(other, &headers), "198.51.100.3");
		assert_eq!(client_ip(other6, &headers), "198.51.100.3");
		assert_eq!(client_ip(proxy, &HeaderMap::new()), "127.0.0.1");
	}

	#[test]
	fn full_fail_map_forgets_the_oldest() {
		let fails = Fails::default();
		{
			let mut inner = fails.0.lock().unwrap();
			for i in 0..MAX_FAIL_KEYS {
				inner.keys.insert(format!("ip:{i}"), (1, now() - 60));
			}
			inner.keys.insert("ip:0".into(), (1, now() - 120));
		}
		assert!(fails.try_begin(&[Limit::new("ip:new", 10)]));
		let inner = fails.0.lock().unwrap();
		assert_eq!(inner.keys.len(), MAX_FAIL_KEYS);
		assert!(!inner.keys.contains_key("ip:0"));
		assert!(inner.keys.contains_key("ip:new"));
	}

	#[test]
	fn kept_keys_stay_when_the_map_is_full() {
		let fails = Fails::default();
		let user = Limit::kept("user:a", 3);
		for _ in 0..3 {
			assert!(fails.try_begin(&[user]));
		}
		// many ips fill the map, the user's count stays
		for i in 0..MAX_FAIL_KEYS + 10 {
			let ip = format!("ip:{i}");
			assert!(fails.try_begin(&[Limit::new(&ip, 10)]));
		}
		assert!(!fails.try_begin(&[user]));
		fails.succeeded(&[user]);
		assert!(fails.try_begin(&[user]));
	}
}
