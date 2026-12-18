//! The darts rules of Pfilomat, shared by the server and the apps
//!
//! A match is stored as what was typed on the device: the settings, the
//! players in throwing order and every input (darts, undos, the next leg,
//! the end). [`replay`] turns that into legs and visits, [`Stats`] sums up
//! how someone played. Nothing derived is stored, so the analytics can
//! change later and still see every dart.

mod checkout;
mod stats;

pub use checkout::checkout;
pub use stats::Stats;

use serde::{Deserialize, Serialize};

/// What is played. Only X01 so far, Cricket comes later: the kind is
/// stored from the start so the matches of today stay what they are.
#[derive(
	Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum GameKind {
	/// 501, 301: count down to zero
	#[default]
	X01,
}

impl GameKind {
	/// as in json, for the database
	pub fn as_str(&self) -> &'static str {
		match self {
			Self::X01 => "x01",
		}
	}

	pub fn parse(s: &str) -> Option<Self> {
		match s {
			"x01" => Some(Self::X01),
			_ => None,
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
	/// devices from before the kind send none, they played X01
	#[serde(default)]
	pub game: GameKind,
	/// X01: 501 or 301
	pub start: u32,
	/// X01: the last dart has to be a double (or the bull)
	pub double_out: bool,
}

impl Settings {
	pub const fn x01(start: u32, double_out: bool) -> Self {
		Self {
			game: GameKind::X01,
			start,
			double_out,
		}
	}

	pub fn validate(&self) -> Result<(), Error> {
		match (self.game, self.start) {
			(GameKind::X01, 101..=1001) => Ok(()),
			_ => Err(Error::InvalidSettings),
		}
	}
}

/// One dart: the segment (1-20, 25 for the bull, 0 for a miss) and the
/// multiplier, 2 for a double and the bullseye, 3 for a triple
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dart {
	pub segment: u8,
	pub mult: u8,
}

impl Dart {
	pub fn new(segment: u8, mult: u8) -> Result<Self, Error> {
		let ok = match segment {
			0 => mult == 1,
			1..=20 => (1..=3).contains(&mult),
			25 => (1..=2).contains(&mult),
			_ => false,
		};
		if ok {
			Ok(Self { segment, mult })
		} else {
			Err(Error::InvalidDart)
		}
	}

	pub fn points(&self) -> u32 {
		self.segment as u32 * self.mult as u32
	}

	pub fn is_double(&self) -> bool {
		self.mult == 2
	}

	/// like on the keypad: T20, D16, 5, 25, Bull, 0
	pub fn label(&self) -> String {
		match (self.segment, self.mult) {
			(0, _) => "0".into(),
			(25, 2) => "Bull".into(),
			(s, 2) => format!("D{s}"),
			(s, 3) => format!("T{s}"),
			(s, _) => s.to_string(),
		}
	}
}

/// What was typed, in order
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Input {
	Dart {
		segment: u8,
		mult: u8,
	},
	/// takes back the last dart of the leg
	Undo,
	/// starts the next leg after one was won
	NextLeg,
	/// the players stopped
	End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
	InvalidSettings,
	InvalidDart,
	NoPlayers,
	/// a dart after the leg was won, before the next leg
	LegOver,
	/// the next leg before this one was won
	LegNotOver,
	/// anything after the end
	Ended,
}

impl std::fmt::Display for Error {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(match self {
			Self::InvalidSettings => "invalid settings",
			Self::InvalidDart => "invalid dart",
			Self::NoPlayers => "no players",
			Self::LegOver => "a dart after the leg was won",
			Self::LegNotOver => "next leg before the leg was won",
			Self::Ended => "input after the end",
		})
	}
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
	/// position of the player in the throwing order
	pub player: usize,
	/// what they needed before the visit
	pub rest: u32,
	pub darts: Vec<Dart>,
	pub bust: bool,
	/// the last dart won the leg
	pub checkout: bool,
}

impl Visit {
	pub fn points(&self) -> u32 {
		self.darts.iter().map(Dart::points).sum()
	}

	/// what counts for the score, nothing when it was a bust
	pub fn scored(&self) -> u32 {
		if self.bust { 0 } else { self.points() }
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leg {
	pub starter: usize,
	pub winner: Option<usize>,
	pub visits: Vec<Visit>,
}

impl Leg {
	/// what each player still needs
	pub fn rests(&self, settings: &Settings, players: usize) -> Vec<u32> {
		let mut rests = vec![settings.start; players];
		for v in &self.visits {
			rests[v.player] -= v.scored();
		}
		rests
	}

	/// whose turn it is, None when the leg is over
	pub fn turn(&self, players: usize) -> Option<usize> {
		if self.winner.is_some() {
			return None;
		}
		Some(match self.visits.last() {
			None => self.starter,
			Some(v) if v.darts.len() < 3 && !v.bust => v.player,
			Some(v) => (v.player + 1) % players,
		})
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
	pub settings: Settings,
	pub players: usize,
	pub legs: Vec<Leg>,
	pub ended: bool,
}

impl Game {
	pub fn won_a_leg(&self) -> bool {
		self.legs.iter().any(|l| l.winner.is_some())
	}

	pub fn legs_won(&self, player: usize) -> usize {
		self.legs
			.iter()
			.filter(|l| l.winner == Some(player))
			.count()
	}

	/// Whom an ended match goes to: the most legs, nobody on a tie (like
	/// `winner` in the webui)
	pub fn winner(&self) -> Option<usize> {
		if !self.ended {
			return None;
		}
		let legs: Vec<usize> =
			(0..self.players).map(|i| self.legs_won(i)).collect();
		let most = *legs.iter().max()?;
		let mut lead = legs.iter().enumerate().filter(|(_, l)| **l == most);
		match (lead.next(), lead.next()) {
			(Some((i, _)), None) if most > 0 => Some(i),
			_ => None,
		}
	}
}

/// Plays the inputs of a match again
pub fn replay(
	settings: Settings,
	players: usize,
	inputs: &[Input],
) -> Result<Game, Error> {
	settings.validate()?;
	if players == 0 {
		return Err(Error::NoPlayers);
	}

	// the inputs without the undone darts
	let mut effective: Vec<Input> = Vec::with_capacity(inputs.len());
	for input in inputs {
		if effective.last() == Some(&Input::End) {
			return Err(Error::Ended);
		}
		match input {
			Input::Undo => {
				// only darts of this leg can be taken back
				if matches!(effective.last(), Some(Input::Dart { .. })) {
					effective.pop();
				}
			}
			Input::Dart { segment, mult } => {
				Dart::new(*segment, *mult)?;
				effective.push(*input);
			}
			_ => effective.push(*input),
		}
	}

	let mut game = Game {
		settings,
		players,
		legs: vec![Leg {
			starter: 0,
			winner: None,
			visits: vec![],
		}],
		ended: false,
	};

	for input in effective {
		let leg = game.legs.last_mut().unwrap();
		match input {
			Input::Dart { segment, mult } => {
				let dart = Dart { segment, mult };
				let player = leg.turn(players).ok_or(Error::LegOver)?;
				// what the player's last visit left, without summing up the
				// whole leg for every dart
				let rest = leg
					.visits
					.iter()
					.rev()
					.find(|v| v.player == player)
					.map_or(settings.start, |v| v.rest - v.scored());
				let new_visit = match leg.visits.last() {
					Some(v) => {
						v.player != player || v.darts.len() == 3 || v.bust
					}
					None => true,
				};
				if new_visit {
					leg.visits.push(Visit {
						player,
						rest,
						darts: vec![],
						bust: false,
						checkout: false,
					});
				}
				let visit = leg.visits.last_mut().unwrap();
				visit.darts.push(dart);
				let left = visit.rest as i64 - visit.points() as i64;
				let bust = left < 0
					|| (settings.double_out && left == 1)
					|| (left == 0 && settings.double_out && !dart.is_double());
				if bust {
					visit.bust = true;
				} else if left == 0 {
					visit.checkout = true;
					leg.winner = Some(player);
				}
			}
			Input::NextLeg => {
				if leg.winner.is_none() {
					return Err(Error::LegNotOver);
				}
				let starter = game.legs.len() % players;
				game.legs.push(Leg {
					starter,
					winner: None,
					visits: vec![],
				});
			}
			Input::End => game.ended = true,
			Input::Undo => unreachable!(),
		}
	}

	Ok(game)
}

#[cfg(test)]
mod tests {
	use super::*;

	const S501: Settings = Settings::x01(501, true);

	fn d(segment: u8, mult: u8) -> Input {
		Input::Dart { segment, mult }
	}

	#[test]
	fn visits_and_turns() {
		let g =
			replay(S501, 2, &[d(20, 3), d(20, 3), d(20, 3), d(1, 1)]).unwrap();
		let leg = &g.legs[0];
		assert_eq!(leg.visits.len(), 2);
		assert_eq!(leg.visits[0].points(), 180);
		assert_eq!(leg.visits[1].player, 1);
		assert_eq!(leg.rests(&S501, 2), vec![321, 500]);
		assert_eq!(leg.turn(2), Some(1));
	}

	#[test]
	fn winner_of_a_match() {
		let s101 = Settings::x01(101, false);
		let out = [d(20, 3), d(13, 3), d(2, 1)];
		// open: nobody yet
		let g = replay(s101, 2, &out).unwrap();
		assert_eq!(g.winner(), None);
		let mut inputs = out.to_vec();
		inputs.push(Input::End);
		assert_eq!(replay(s101, 2, &inputs).unwrap().winner(), Some(0));
		// ended without a leg: nobody
		assert_eq!(replay(s101, 2, &[Input::End]).unwrap().winner(), None);
	}

	#[test]
	fn undo_takes_back_the_last_dart() {
		let g = replay(S501, 2, &[d(20, 3), d(5, 1), Input::Undo, d(20, 3)])
			.unwrap();
		assert_eq!(g.legs[0].visits[0].points(), 120);
		// nothing to undo is fine
		assert!(replay(S501, 2, &[Input::Undo]).is_ok());
	}

	#[test]
	fn bust_ends_the_visit() {
		let s = Settings::x01(101, true);
		// 60 + 40 = 100, one left: bust
		let g = replay(s, 2, &[d(20, 3), d(20, 2), d(1, 1)]).unwrap();
		let leg = &g.legs[0];
		assert!(leg.visits[0].bust);
		assert_eq!(leg.visits[0].darts.len(), 2);
		assert_eq!(leg.rests(&s, 2), vec![101, 100]);
		assert_eq!(leg.turn(2), Some(1));
	}

	#[test]
	fn double_out_needs_a_double() {
		let s = Settings::x01(101, true);
		// 41, 40, 20 left, then a single 20
		let g = replay(s, 1, &[d(20, 3), d(1, 1), d(20, 1), d(20, 1)]).unwrap();
		assert!(g.legs[0].visits[1].bust);
		let g = replay(s, 1, &[d(20, 3), d(1, 1), d(20, 1), d(10, 2)]).unwrap();
		assert_eq!(g.legs[0].winner, Some(0));
		let single = Settings::x01(101, false);
		let g = replay(single, 1, &[d(20, 3), d(1, 1), d(20, 2), d(0, 1)]);
		assert_eq!(g, Err(Error::LegOver));
	}

	#[test]
	fn next_leg_rotates_the_starter() {
		let s = Settings::x01(101, false);
		let g = replay(
			s,
			2,
			&[d(20, 3), d(20, 2), d(1, 1), Input::NextLeg, d(5, 1)],
		)
		.unwrap();
		assert_eq!(g.legs[0].winner, Some(0));
		assert_eq!(g.legs[1].starter, 1);
		assert_eq!(g.legs[1].visits[0].player, 1);
		assert_eq!(replay(s, 2, &[Input::NextLeg]), Err(Error::LegNotOver));
	}

	#[test]
	fn nothing_after_the_end() {
		assert_eq!(replay(S501, 2, &[Input::End, d(1, 1)]), Err(Error::Ended));
	}

	#[test]
	fn settings_without_a_game_are_x01() {
		let s: Settings =
			serde_json::from_str(r#"{"start":301,"doubleOut":false}"#).unwrap();
		assert_eq!(s, Settings::x01(301, false));
		let json = serde_json::to_value(S501).unwrap();
		assert_eq!(json["game"], "x01");
		assert!(
			serde_json::from_str::<Settings>(
				r#"{"game":"golf","start":501,"doubleOut":true}"#
			)
			.is_err()
		);
	}

	#[test]
	fn inputs_as_json() {
		let inputs: Vec<Input> = serde_json::from_str(
			r#"[{"kind":"dart","segment":20,"mult":3},{"kind":"undo"},
			{"kind":"nextLeg"},{"kind":"end"}]"#,
		)
		.unwrap();
		assert_eq!(inputs[0], d(20, 3));
		assert_eq!(inputs[2], Input::NextLeg);
	}
}
