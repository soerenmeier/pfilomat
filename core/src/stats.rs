//! How someone played, summed over legs and matches

use serde::Serialize;

use crate::{Game, Settings};

/// segments 0-20 and 25 (the bull) as index 21
pub const SEGMENTS: usize = 22;

fn segment_index(segment: u8) -> usize {
	if segment == 25 { 21 } else { segment as usize }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
	pub matches: u32,
	/// the finished legs the player was in
	pub legs: u32,
	pub legs_won: u32,
	pub darts: u32,
	/// what counted, busts don't
	pub points: u32,
	/// the first three visits of each leg, for the first 9 average
	pub first9_darts: u32,
	pub first9_points: u32,
	pub visits: u32,
	pub busts: u32,
	/// visits of 100+, 140+ and 180
	pub tons: u32,
	pub ton_forties: u32,
	pub max: u32,
	pub high_visit: u32,
	/// the highest rest finished
	pub best_finish: u32,
	/// the fewest darts for a won leg
	pub best_leg: Option<u32>,
	/// darts thrown when one double would have finished
	pub double_tries: u32,
	pub checkouts: u32,
	/// how often each segment was hit: [segment][single, double, triple]
	pub hits: Vec<[u32; 3]>,
}

impl Stats {
	pub fn new() -> Self {
		Self {
			hits: vec![[0; 3]; SEGMENTS],
			..Default::default()
		}
	}

	/// what one player of a game did
	pub fn of(game: &Game, player: usize) -> Self {
		let mut s = Self::new();
		s.matches = 1;
		for leg in &game.legs {
			let visits: Vec<_> =
				leg.visits.iter().filter(|v| v.player == player).collect();
			if visits.is_empty() && leg.winner.is_none() {
				continue;
			}
			// a leg nobody won (yet) isn't lost, legs_won / legs is the rate
			if leg.winner.is_some() {
				s.legs += 1;
			}
			let mut leg_darts = 0;
			for (i, v) in visits.iter().enumerate() {
				let darts = v.darts.len() as u32;
				leg_darts += darts;
				s.darts += darts;
				s.visits += 1;
				s.points += v.scored();
				if i < 3 {
					s.first9_darts += darts;
					s.first9_points += v.scored();
				}
				if v.bust {
					s.busts += 1;
				}
				let scored = v.scored();
				s.high_visit = s.high_visit.max(scored);
				if scored >= 100 {
					s.tons += 1;
				}
				if scored >= 140 {
					s.ton_forties += 1;
				}
				if scored == 180 {
					s.max += 1;
				}
				let mut rest = v.rest;
				for d in &v.darts {
					s.hits[segment_index(d.segment)][d.mult as usize - 1] += 1;
					if finishable_with_one(&game.settings, rest) {
						s.double_tries += 1;
					}
					rest = rest.saturating_sub(d.points());
				}
				if v.checkout {
					s.checkouts += 1;
					s.best_finish = s.best_finish.max(v.rest);
				}
			}
			if leg.winner == Some(player) {
				s.legs_won += 1;
				s.best_leg =
					Some(s.best_leg.map_or(leg_darts, |b| b.min(leg_darts)));
			}
		}
		s
	}

	pub fn add(&mut self, o: &Stats) {
		self.matches += o.matches;
		self.legs += o.legs;
		self.legs_won += o.legs_won;
		self.darts += o.darts;
		self.points += o.points;
		self.first9_darts += o.first9_darts;
		self.first9_points += o.first9_points;
		self.visits += o.visits;
		self.busts += o.busts;
		self.tons += o.tons;
		self.ton_forties += o.ton_forties;
		self.max += o.max;
		self.high_visit = self.high_visit.max(o.high_visit);
		self.best_finish = self.best_finish.max(o.best_finish);
		self.best_leg = match (self.best_leg, o.best_leg) {
			(Some(a), Some(b)) => Some(a.min(b)),
			(a, b) => a.or(b),
		};
		self.double_tries += o.double_tries;
		self.checkouts += o.checkouts;
		if self.hits.len() < SEGMENTS {
			self.hits.resize(SEGMENTS, [0; 3]);
		}
		for (a, b) in self.hits.iter_mut().zip(&o.hits) {
			for k in 0..3 {
				a[k] += b[k];
			}
		}
	}

	/// the 3 dart average
	pub fn average(&self) -> f64 {
		avg(self.points, self.darts)
	}

	pub fn first9_average(&self) -> f64 {
		avg(self.first9_points, self.first9_darts)
	}

	/// checkouts per dart at a finish in percent, None without such a dart
	pub fn checkout_rate(&self) -> Option<f64> {
		(self.double_tries > 0)
			.then_some(self.checkouts as f64 / self.double_tries as f64 * 100.0)
	}
}

fn avg(points: u32, darts: u32) -> f64 {
	if darts == 0 {
		0.0
	} else {
		points as f64 / darts as f64 * 3.0
	}
}

/// one dart could finish: a double (or the bull) with double out, any
/// single dart without
fn finishable_with_one(settings: &Settings, rest: u32) -> bool {
	if settings.double_out {
		(rest <= 40 && rest.is_multiple_of(2) && rest > 0) || rest == 50
	} else {
		rest <= 20
			|| rest == 25
			|| rest == 50
			|| (rest <= 60 && rest.is_multiple_of(3))
			|| (rest <= 40 && rest.is_multiple_of(2))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{Input, replay};

	fn d(segment: u8, mult: u8) -> Input {
		Input::Dart { segment, mult }
	}

	#[test]
	fn a_leg() {
		let s = Settings::x01(101, true);
		// player 0: T20 1 0, then 0 D20; player 1: 20 0 0
		let g = replay(
			s,
			2,
			&[
				d(20, 3),
				d(1, 1),
				d(0, 1),
				d(20, 1),
				d(0, 1),
				d(0, 1),
				d(0, 1),
				d(20, 2),
			],
		)
		.unwrap();
		let a = Stats::of(&g, 0);
		assert_eq!(a.darts, 5);
		assert_eq!(a.points, 101);
		assert_eq!(a.legs_won, 1);
		assert_eq!(a.best_leg, Some(5));
		assert_eq!(a.best_finish, 40);
		// at 40: the last dart of the first visit, the miss and the D20
		assert_eq!(a.double_tries, 3);
		assert_eq!(a.checkouts, 1);
		assert_eq!(a.checkout_rate().map(f64::round), Some(33.0));
		assert_eq!(a.hits[20], [0, 1, 1]);
		assert_eq!(a.hits[0], [2, 0, 0]);
		let b = Stats::of(&g, 1);
		assert_eq!(b.darts, 3);
		assert_eq!(b.legs, 1);
		assert_eq!(b.legs_won, 0);
		assert_eq!(b.checkout_rate(), None);

		let mut sum = Stats::new();
		sum.add(&a);
		sum.add(&a);
		assert_eq!(sum.darts, 10);
		assert_eq!(sum.best_leg, Some(5));
		assert!((sum.average() - 60.6).abs() < 0.01);
	}
}
