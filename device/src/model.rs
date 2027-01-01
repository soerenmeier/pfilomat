//! A match as the device keeps it: the settings, the players and every
//! input with its time. Everything shown is replayed from that with
//! `pfilomat_core`, like the server does.

use pfilomat_core::{
	Dart, Game, Input, Leg, Settings, Stats, checkout, replay,
};
use serde_json::{Value, json};

/// A user of the server or a guest made on a device
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlayerId {
	User(i64),
	Guest(String),
}

#[derive(Debug, Clone)]
pub struct Match {
	pub id: String,
	/// milliseconds
	pub started_at: i64,
	pub settings: Settings,
	pub players: Vec<PlayerId>,
	/// with the time it was typed, milliseconds
	pub inputs: Vec<(Input, i64)>,
	/// counts the changes, the sync only forgets what it sent last
	pub rev: u64,
}

pub fn now_ms() -> i64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_millis() as i64)
		.unwrap_or(0)
}

/// What a dart did to the visit
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
	/// the visit goes on
	Next,
	/// the third dart or a bust: the board moves on to the next player
	VisitDone {
		bust: bool,
		scored: u32,
	},
	LegWon,
}

impl Match {
	pub fn new(start: u32, players: Vec<PlayerId>) -> Self {
		Self {
			id: uuid::Uuid::new_v4().to_string(),
			started_at: now_ms(),
			settings: Settings::x01(start, start == 501),
			players,
			inputs: vec![],
			rev: 0,
		}
	}

	/// A match from the server to go on with, None if it doesn't replay.
	pub fn resumed(
		id: String,
		started_at: i64,
		settings: Settings,
		players: Vec<PlayerId>,
		inputs: Vec<(Input, i64)>,
	) -> Option<Self> {
		let m = Self {
			id,
			started_at,
			settings,
			players,
			inputs,
			rev: 0,
		};
		replay(m.settings, m.players.len(), &m.plain_inputs()).ok()?;
		Some(m)
	}

	fn plain_inputs(&self) -> Vec<Input> {
		self.inputs.iter().map(|(i, _)| *i).collect()
	}

	pub fn game(&self) -> Game {
		replay(self.settings, self.players.len(), &self.plain_inputs())
			.expect("only valid inputs are added")
	}

	/// Adds the input if the rules allow it.
	pub fn push(&mut self, input: Input) -> bool {
		let mut inputs = self.plain_inputs();
		inputs.push(input);
		if replay(self.settings, self.players.len(), &inputs).is_err() {
			return false;
		}
		self.inputs.push((input, now_ms()));
		self.rev += 1;
		true
	}

	/// Throws a dart and tells what it did.
	pub fn dart(&mut self, segment: u8, mult: u8) -> Option<Outcome> {
		if !self.push(Input::Dart { segment, mult }) {
			return None;
		}
		let game = self.game();
		let leg = game.legs.last()?;
		if leg.winner.is_some() {
			return Some(Outcome::LegWon);
		}
		let visit = leg.visits.last()?;
		Some(if visit.bust || visit.darts.len() == 3 {
			Outcome::VisitDone {
				bust: visit.bust,
				scored: visit.points(),
			}
		} else {
			Outcome::Next
		})
	}

	/// Only until a leg was won, then the players count on it (the server
	/// refuses too).
	pub fn deletable(&self) -> bool {
		!self.game().won_a_leg()
	}

	pub fn ended(&self) -> bool {
		self.inputs.last().is_some_and(|(i, _)| *i == Input::End)
	}

	/// The whole match for `PUT /api/device/matches/{id}`, `name` gives
	/// the names of the guests.
	pub fn body(&self, name: impl Fn(&PlayerId) -> String) -> Value {
		let players: Vec<Value> = self
			.players
			.iter()
			.map(|p| match p {
				PlayerId::User(id) => json!({ "user": id }),
				PlayerId::Guest(id) => {
					json!({ "guest": { "id": id, "name": name(p) } })
				}
			})
			.collect();
		let inputs: Vec<Value> = self
			.inputs
			.iter()
			.map(|(input, at)| {
				let mut v = serde_json::to_value(input).expect("input");
				v["at"] = json!(at);
				v
			})
			.collect();
		json!({
			"settings": self.settings,
			"startedAt": self.started_at,
			"players": players,
			"inputs": inputs,
		})
	}
}

/// A dart of this leg can be taken back.
pub fn can_undo(game: &Game) -> bool {
	!game.ended && game.legs.last().is_some_and(|l| !l.visits.is_empty())
}

/// a visit which can still get darts
fn is_open(v: &pfilomat_core::Visit) -> bool {
	v.darts.len() < 3 && !v.bust && !v.checkout
}

/// The game without the visit being thrown: the stats of the web app
/// count a visit once it is over.
pub fn completed(game: &Game) -> Game {
	let mut g = game.clone();
	if let Some(leg) = g.legs.last_mut()
		&& leg.visits.last().is_some_and(is_open)
	{
		leg.visits.pop();
	}
	g
}

/// Stats of one leg only.
pub fn leg_stats(game: &Game, leg: &Leg, player: usize) -> Stats {
	let g = Game {
		settings: game.settings,
		players: game.players,
		legs: vec![leg.clone()],
		ended: false,
	};
	Stats::of(&g, player)
}

/// What the game screen shows
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
	/// 1 based
	pub leg: usize,
	pub round: usize,
	pub thrower: usize,
	pub darts: Vec<Dart>,
	pub bust: bool,
	/// what the thrower needs now
	pub rest: u32,
	/// how to finish, for the empty dart slots
	pub route: Vec<Dart>,
	pub visit_sum: u32,
	/// the thrower in this leg, finished visits only
	pub leg_average: f64,
	pub leg_darts: u32,
	/// what everyone needs, the visit being thrown doesn't count yet
	pub rests: Vec<u32>,
	pub legs_won: Vec<usize>,
	/// a dart of this leg can be taken back
	pub can_undo: bool,
}

/// The board, `switching` shows the visit just finished (the pause
/// before the next player).
pub fn board(game: &Game, switching: bool) -> Board {
	let n = game.players;
	let leg = game.legs.last().expect("a leg");
	let done = completed(game);
	let done_leg = done.legs.last().expect("a leg");
	let rests = done_leg.rests(&game.settings, n);

	let last = leg.visits.last();
	let (thrower, darts, bust, index) = match last {
		Some(v) if switching && !is_open(v) => {
			(v.player, v.darts.clone(), v.bust, leg.visits.len() - 1)
		}
		_ => {
			let turn = leg.turn(n).unwrap_or(leg.starter);
			match last {
				Some(v) if v.player == turn && is_open(v) => {
					(turn, v.darts.clone(), false, leg.visits.len() - 1)
				}
				_ => (turn, vec![], false, leg.visits.len()),
			}
		}
	};
	let visit_sum: u32 = darts.iter().map(Dart::points).sum();
	let before = match last {
		Some(v) if v.player == thrower && index + 1 == leg.visits.len() => {
			v.rest
		}
		_ => rests[thrower],
	};
	let rest = if bust {
		before
	} else {
		before.saturating_sub(visit_sum)
	};
	let route = if bust || switching {
		vec![]
	} else {
		checkout(rest, 3 - darts.len(), game.settings.double_out)
			.unwrap_or_default()
	};
	let stats = leg_stats(&done, done_leg, thrower);
	Board {
		leg: game.legs.len(),
		round: index / n + 1,
		thrower,
		darts,
		bust,
		rest,
		route,
		visit_sum,
		leg_average: stats.average(),
		leg_darts: stats.darts,
		rests,
		legs_won: (0..n).map(|p| game.legs_won(p)).collect(),
		can_undo: can_undo(game),
	}
}

/// What the leg won screen shows
#[derive(Debug, Clone, PartialEq)]
pub struct Won {
	pub leg: usize,
	pub winner: usize,
	/// the rest checked
	pub finish: u32,
	pub darts: Vec<String>,
	pub leg_darts: u32,
	pub leg_average: f64,
	pub leg_high: u32,
	/// see `Stats::checkout_rate`
	pub leg_checkout: Option<f64>,
	/// who begins the next leg
	pub next: usize,
}

pub fn won(game: &Game) -> Option<Won> {
	let leg = game.legs.last()?;
	let winner = leg.winner?;
	let visit = leg.visits.last()?;
	let stats = leg_stats(game, leg, winner);
	Some(Won {
		leg: game.legs.len(),
		winner,
		finish: visit.rest,
		darts: visit.darts.iter().map(Dart::label).collect(),
		leg_darts: stats.darts,
		leg_average: stats.average(),
		leg_high: stats.high_visit,
		leg_checkout: stats.checkout_rate(),
		next: game.legs.len() % game.players,
	})
}

/// A row of the table on the leg won screen and the leave sheet
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
	pub player: usize,
	pub legs: usize,
	pub average: f64,
	pub high: u32,
	pub tons: u32,
	/// see `Stats::checkout_rate`
	pub checkout: Option<f64>,
}

pub fn table(game: &Game) -> Vec<Row> {
	let done = completed(game);
	(0..game.players)
		.map(|p| {
			let s = Stats::of(&done, p);
			Row {
				player: p,
				legs: game.legs_won(p),
				average: s.average(),
				high: s.high_visit,
				tons: s.tons,
				checkout: s.checkout_rate(),
			}
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn m(start: u32, n: usize) -> Match {
		Match::new(start, (0..n as i64).map(PlayerId::User).collect())
	}

	#[test]
	fn a_visit_and_the_pause() {
		let mut m = m(501, 2);
		assert_eq!(m.dart(20, 3), Some(Outcome::Next));
		let b = board(&m.game(), false);
		assert_eq!((b.thrower, b.rest, b.visit_sum), (0, 441, 60));
		// the visit isn't counted for the others yet
		assert_eq!(b.rests, vec![501, 501]);
		assert_eq!(b.leg_darts, 0);
		assert!(b.can_undo);
		m.dart(20, 3);
		assert_eq!(
			m.dart(20, 3),
			Some(Outcome::VisitDone {
				bust: false,
				scored: 180
			})
		);
		let g = m.game();
		let pause = board(&g, true);
		assert_eq!((pause.thrower, pause.rest), (0, 321));
		assert_eq!(pause.darts.len(), 3);
		assert_eq!(pause.leg_darts, 3);
		assert!((pause.leg_average - 180.0).abs() < 0.01);
		assert_eq!(pause.round, 1);
		let next = board(&g, false);
		assert_eq!((next.thrower, next.rest), (1, 501));
		assert!(next.darts.is_empty());
		assert_eq!(next.rests, vec![321, 501]);
		m.dart(1, 1);
		m.dart(1, 1);
		m.dart(1, 1);
		assert_eq!(board(&m.game(), false).round, 2);
	}

	#[test]
	fn bust_keeps_the_rest() {
		let mut m = m(301, 1);
		// 301 single out: 180, 60, then 60 + 3 > 61
		for _ in 0..3 {
			m.dart(20, 3);
		}
		m.dart(20, 3);
		assert_eq!(m.dart(20, 3), Some(Outcome::Next));
		assert_eq!(board(&m.game(), false).rest, 1);
		assert_eq!(
			m.dart(3, 1),
			Some(Outcome::VisitDone {
				bust: true,
				scored: 123
			})
		);
		let pause = board(&m.game(), true);
		assert!(pause.bust);
		assert_eq!(pause.rest, 121);
		assert!(pause.route.is_empty());
		let next = board(&m.game(), false);
		assert_eq!(next.rest, 121);
		assert!(!next.bust);
	}

	#[test]
	fn route_for_the_empty_slots() {
		let mut m = m(501, 1);
		for _ in 0..6 {
			m.dart(20, 3);
		}
		// 141 left
		let b = board(&m.game(), false);
		assert_eq!(b.rest, 141);
		let labels: Vec<_> = b.route.iter().map(Dart::label).collect();
		assert_eq!(labels.len(), 3);
	}

	#[test]
	fn leg_won_and_undo() {
		let mut m = m(301, 2);
		// player 0 throws 180, player 1 misses, player 0 checks 121
		for d in [(20, 3), (20, 3), (20, 3), (0, 1), (0, 1), (0, 1)] {
			m.dart(d.0, d.1);
		}
		m.dart(20, 3);
		m.dart(20, 3);
		assert_eq!(m.dart(1, 1), Some(Outcome::LegWon));
		let w = won(&m.game()).unwrap();
		assert_eq!((w.winner, w.finish, w.leg_darts), (0, 121, 6));
		assert_eq!(w.darts, vec!["T20", "T20", "1"]);
		assert_eq!(w.next, 1);
		assert_eq!(w.leg_checkout, Some(100.0));
		let t = table(&m.game());
		assert_eq!(t[0].legs, 1);
		assert_eq!(t[0].tons, 2);
		assert_eq!(t[1].average, 0.0);
		assert_eq!(t[1].checkout, None);
		assert!(!m.deletable());
		// undo goes back into the leg
		assert!(m.push(Input::Undo));
		assert!(m.deletable());
		assert!(won(&m.game()).is_none());
		assert_eq!(board(&m.game(), false).rest, 1);
		m.dart(1, 1);
		assert!(m.push(Input::NextLeg));
		let b = board(&m.game(), false);
		assert_eq!((b.leg, b.thrower, b.round), (2, 1, 1));
		assert!(!b.can_undo);
		assert_eq!(b.legs_won, vec![1, 0]);
		assert!(!m.deletable());
	}

	#[test]
	fn invalid_inputs_are_refused() {
		let mut m = m(501, 1);
		assert!(m.dart(25, 3).is_none());
		assert!(!m.push(Input::NextLeg));
		assert!(m.inputs.is_empty());
		assert!(m.push(Input::End));
		assert!(m.ended());
		assert!(m.dart(20, 1).is_none());
	}

	#[test]
	fn resumed_from_the_server() {
		let players = vec![PlayerId::User(1), PlayerId::User(2)];
		let s = Settings::x01(501, true);
		let dart = Input::Dart {
			segment: 20,
			mult: 3,
		};
		let m = Match::resumed(
			"m".into(),
			5,
			s,
			players.clone(),
			vec![(dart, 6), (dart, 7)],
		)
		.unwrap();
		assert_eq!(board(&m.game(), false).rest, 381);
		assert!(
			Match::resumed(
				"m".into(),
				5,
				s,
				players,
				vec![(Input::NextLeg, 6)]
			)
			.is_none()
		);
	}

	#[test]
	fn body_for_the_server() {
		let mut m = Match::new(
			501,
			vec![PlayerId::User(3), PlayerId::Guest("g1".into())],
		);
		m.dart(20, 3);
		m.push(Input::Undo);
		let b = m.body(|_| "Gast".into());
		assert_eq!(b["settings"]["game"], "x01");
		assert_eq!(b["settings"]["doubleOut"], true);
		assert_eq!(b["players"][0]["user"], 3);
		assert_eq!(b["players"][1]["guest"]["name"], "Gast");
		assert_eq!(b["inputs"][0]["kind"], "dart");
		assert_eq!(b["inputs"][0]["mult"], 3);
		assert_eq!(b["inputs"][1]["kind"], "undo");
		assert!(b["inputs"][1]["at"].is_i64());
	}
}
