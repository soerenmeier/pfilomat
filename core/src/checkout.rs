//! The way out shown on the device: which darts finish a rest

use crate::Dart;

/// the doubles in the order players like them
const DOUBLES: [u8; 20] = [
	20, 16, 18, 12, 10, 8, 19, 17, 14, 15, 13, 11, 9, 7, 6, 5, 4, 3, 2, 1,
];

fn singles() -> impl Iterator<Item = Dart> {
	(1..=20)
		.rev()
		.map(|s| Dart {
			segment: s,
			mult: 1,
		})
		.chain([Dart {
			segment: 25,
			mult: 1,
		}])
}

fn triples() -> impl Iterator<Item = Dart> {
	(1..=20).rev().map(|s| Dart {
		segment: s,
		mult: 3,
	})
}

fn doubles() -> impl Iterator<Item = Dart> {
	DOUBLES
		.iter()
		.map(|&s| Dart {
			segment: s,
			mult: 2,
		})
		.chain([Dart {
			segment: 25,
			mult: 2,
		}])
}

/// A way to finish `rest` with at most `left` darts, None when there is
/// none
pub fn checkout(rest: u32, left: usize, double_out: bool) -> Option<Vec<Dart>> {
	if rest == 0 || rest > 180 || left == 0 {
		return None;
	}
	if !double_out {
		return single_out(rest, left);
	}

	let setup: Vec<Dart> =
		singles().chain(triples()).chain(doubles()).collect();
	let finishes: Vec<Dart> = doubles().collect();

	// two darts: the setup and double the players like most
	let two = |rest: u32| -> Option<Vec<Dart>> {
		let mut best: Option<(usize, Vec<Dart>)> = None;
		for (fi, f) in finishes.iter().enumerate() {
			let Some(need) = rest.checked_sub(f.points()) else {
				continue;
			};
			if let Some(si) = setup.iter().position(|t| t.points() == need)
				&& best.as_ref().is_none_or(|(cost, _)| si + fi < *cost)
			{
				best = Some((si + fi, vec![setup[si], *f]));
			}
		}
		best.map(|(_, darts)| darts)
	};

	if let Some(f) = finishes.iter().find(|f| f.points() == rest) {
		return Some(vec![*f]);
	}
	if left >= 2
		&& let Some(darts) = two(rest)
	{
		return Some(darts);
	}
	if left >= 3 {
		for first in triples().chain(singles()).chain(doubles()) {
			let Some(r) = rest.checked_sub(first.points()) else {
				continue;
			};
			if r <= 1 {
				continue;
			}
			if let Some(mut darts) = two(r) {
				darts.insert(0, first);
				return Some(darts);
			}
		}
	}
	None
}

/// any dart finishes: the highest first
fn single_out(rest: u32, left: usize) -> Option<Vec<Dart>> {
	if left == 0 {
		return None;
	}
	let mut all: Vec<Dart> =
		singles().chain(triples()).chain(doubles()).collect();
	// stable: a single before a double or triple of the same points
	all.sort_by_key(|d| std::cmp::Reverse(d.points()));
	if let Some(d) = all.iter().find(|d| d.points() == rest) {
		return Some(vec![*d]);
	}
	for d in &all {
		if d.points() >= rest {
			continue;
		}
		if let Some(mut more) = single_out(rest - d.points(), left - 1) {
			more.insert(0, *d);
			return Some(more);
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;

	fn labels(rest: u32, double_out: bool) -> String {
		checkout(rest, 3, double_out)
			.map(|d| d.iter().map(Dart::label).collect::<Vec<_>>().join(" "))
			.unwrap_or_default()
	}

	#[test]
	fn double_out() {
		assert_eq!(labels(170, true), "T20 T20 Bull");
		assert_eq!(labels(141, true), "T20 T19 D12");
		assert_eq!(labels(81, true), "T19 D12");
		assert_eq!(labels(60, true), "20 D20");
		assert_eq!(labels(32, true), "D16");
		assert_eq!(labels(169, true), "");
		assert_eq!(labels(1, true), "");
	}

	#[test]
	fn single_out() {
		assert_eq!(labels(180, false), "T20 T20 T20");
		assert_eq!(labels(81, false), "T20 T7");
		assert_eq!(labels(3, false), "3");
		assert_eq!(labels(179, false), "");
	}

	#[test]
	fn fewer_darts_left() {
		assert_eq!(checkout(100, 1, true), None);
		assert!(checkout(100, 2, true).is_some());
	}
}
