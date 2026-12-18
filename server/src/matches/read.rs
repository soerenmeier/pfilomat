//! What the webui reads: the ranking, a player, the list of matches and
//! one match, all replayed from the stored inputs

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};

use super::*;
use crate::tokens::{StatsReader, WeekReader};

/// Names and portraits of everyone who played
struct Names {
	users: HashMap<i64, (String, Option<i64>)>,
	guests: HashMap<String, String>,
}

impl Names {
	fn load(users: &Users, matches: &Matches) -> Result<Self> {
		Ok(Self {
			users: users
				.all()?
				.into_iter()
				.map(|u| (u.id, (u.name, u.avatar)))
				.collect(),
			guests: matches
				.guests()?
				.into_iter()
				.map(|g| (g.id, g.name))
				.collect(),
		})
	}

	fn player(&self, p: &PlayerRef) -> Player {
		let (name, avatar) = match p {
			PlayerRef::User(id) => self
				.users
				.get(id)
				.cloned()
				.unwrap_or_else(|| ("?".into(), None)),
			PlayerRef::Guest(id) => {
				(self.guests.get(id).cloned().unwrap_or_default(), None)
			}
		};
		Player {
			key: p.key(),
			name,
			guest: matches!(p, PlayerRef::Guest(_)),
			user_id: match p {
				PlayerRef::User(id) => Some(*id),
				PlayerRef::Guest(_) => None,
			},
			avatar,
		}
	}
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Player {
	key: String,
	name: String,
	guest: bool,
	user_id: Option<i64>,
	/// seconds of the last change of the portrait
	avatar: Option<i64>,
}

/// The stats with the numbers the webui shows
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsOut {
	#[serde(flatten)]
	stats: Stats,
	average: f64,
	first9_average: f64,
	/// checkouts per dart at a double, in percent
	checkout_rate: f64,
}

impl From<Stats> for StatsOut {
	fn from(stats: Stats) -> Self {
		let checkout_rate = if stats.double_tries == 0 {
			0.0
		} else {
			stats.checkouts as f64 / stats.double_tries as f64 * 100.0
		};
		Self {
			average: stats.average(),
			first9_average: stats.first9_average(),
			checkout_rate,
			stats,
		}
	}
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchPlayer {
	#[serde(flatten)]
	player: Player,
	legs_won: usize,
	average: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
	id: String,
	settings: Settings,
	/// milliseconds, the clock of the device
	started_at: i64,
	/// seconds, when the server first got it: what the webui shows
	received_at: i64,
	ended: bool,
	/// only admins see it
	archived: bool,
	/// legs that were won, the detail has the legs themselves as `legs`
	legs_played: usize,
	players: Vec<MatchPlayer>,
}

fn summary(m: &Stored, game: &Game, names: &Names) -> Summary {
	Summary {
		id: m.id.clone(),
		settings: m.settings,
		started_at: m.started_at,
		received_at: m.received_at,
		ended: game.ended,
		archived: m.archived,
		legs_played: game.legs.iter().filter(|l| l.winner.is_some()).count(),
		players: m
			.players
			.iter()
			.enumerate()
			.map(|(i, p)| MatchPlayer {
				player: names.player(p),
				legs_won: game.legs_won(i),
				average: Stats::of(game, i).average(),
			})
			.collect(),
	}
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayerSummary {
	#[serde(flatten)]
	player: Player,
	stats: StatsOut,
	/// milliseconds, the clock of the server
	last_played: i64,
}

/// Everyone who played, with their stats
async fn players(
	State(state): State<AppState>,
	_reader: StatsReader,
) -> Result<Json<Vec<PlayerSummary>>> {
	let names = Names::load(&state.users, &state.matches)?;
	let mut by_player: HashMap<PlayerRef, (Stats, i64)> = HashMap::new();
	for m in state.matches.load(None)? {
		if m.archived {
			continue;
		}
		let Some(game) = m.game() else { continue };
		for (i, p) in m.players.iter().enumerate() {
			let e = by_player.entry(p.clone()).or_insert((Stats::new(), 0));
			e.0.add(&Stats::of(&game, i));
			e.1 = e.1.max(m.received_at * 1000);
		}
	}
	// users who never played show up too
	for id in names.users.keys() {
		by_player
			.entry(PlayerRef::User(*id))
			.or_insert((Stats::new(), 0));
	}
	let mut list: Vec<PlayerSummary> = by_player
		.into_iter()
		.map(|(p, (stats, last))| PlayerSummary {
			player: names.player(&p),
			stats: stats.into(),
			last_played: last,
		})
		.collect();
	list.sort_by(|a, b| {
		a.player
			.guest
			.cmp(&b.player.guest)
			.then(b.stats.stats.darts.cmp(&a.stats.stats.darts))
	});
	Ok(Json(list))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayerDetail {
	#[serde(flatten)]
	player: Player,
	stats: StatsOut,
	/// per 501 and 301
	by_start: Vec<(u32, StatsOut)>,
	/// the average of each match, oldest first, for the chart: when the
	/// server got it (milliseconds), the average and the start
	averages: Vec<(i64, f64, u32)>,
	matches: Vec<Summary>,
}

async fn player(
	State(state): State<AppState>,
	_reader: StatsReader,
	Path(key): Path<String>,
) -> Result<Json<PlayerDetail>> {
	let p = PlayerRef::parse(&key)?;
	let names = Names::load(&state.users, &state.matches)?;
	let known = match &p {
		PlayerRef::User(id) => names.users.contains_key(id),
		PlayerRef::Guest(id) => names.guests.contains_key(id),
	};
	if !known {
		return Err(Error::NotFound);
	}

	let mut stats = Stats::new();
	let mut by_start: Vec<(u32, Stats)> = vec![];
	let mut averages = vec![];
	let mut matches = vec![];
	for m in state.matches.load(None)? {
		let Some(i) = m.players.iter().position(|q| *q == p) else {
			continue;
		};
		if m.archived {
			continue;
		}
		let Some(game) = m.game() else { continue };
		let s = Stats::of(&game, i);
		stats.add(&s);
		match by_start
			.iter_mut()
			.find(|(start, _)| *start == m.settings.start)
		{
			Some((_, b)) => b.add(&s),
			None => {
				let mut b = Stats::new();
				b.add(&s);
				by_start.push((m.settings.start, b));
			}
		}
		if s.darts > 0 {
			averages.push((
				m.received_at * 1000,
				s.average(),
				m.settings.start,
			));
		}
		matches.push(summary(&m, &game, &names));
	}
	matches.reverse();
	by_start.sort_by_key(|(start, _)| std::cmp::Reverse(*start));

	Ok(Json(PlayerDetail {
		player: names.player(&p),
		stats: stats.into(),
		by_start: by_start.into_iter().map(|(s, b)| (s, b.into())).collect(),
		averages,
		matches,
	}))
}

#[derive(Debug, Deserialize)]
struct ListQuery {
	/// the id of the last match of the page before
	after: Option<String>,
	/// with the archived ones, only for admins
	#[serde(default)]
	archived: bool,
}

const PAGE: usize = 30;

async fn list(
	State(state): State<AppState>,
	reader: StatsReader,
	Query(q): Query<ListQuery>,
) -> Result<Json<Vec<Summary>>> {
	let names = Names::load(&state.users, &state.matches)?;
	let archived = q.archived && reader.admin;
	let mut all = state.matches.load(None)?;
	// an id is a cursor that stays right when two matches came in the same
	// second; looked for before the archived ones are left out, an admin
	// may have archived it since
	if let Some(after) = &q.after {
		let at = all.iter().position(|m| m.id == *after).ok_or_else(|| {
			Error::Invalid("The match is gone, reload the page".into())
		})?;
		all.truncate(at);
	}
	// newest first
	let list = all
		.iter()
		.rev()
		.filter(|m| archived || !m.archived)
		.filter_map(|m| m.game().map(|g| summary(m, &g, &names)))
		.take(PAGE)
		.collect();
	Ok(Json(list))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct VisitOut {
	player: usize,
	rest: u32,
	darts: Vec<String>,
	points: u32,
	bust: bool,
	checkout: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LegOut {
	starter: usize,
	winner: Option<usize>,
	visits: Vec<VisitOut>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchDetail {
	#[serde(flatten)]
	summary: Summary,
	stats: Vec<StatsOut>,
	legs: Vec<LegOut>,
	/// how many inputs were typed, undos included
	inputs: usize,
	undos: usize,
}

async fn one(
	State(state): State<AppState>,
	reader: StatsReader,
	Path(id): Path<String>,
) -> Result<Json<MatchDetail>> {
	let names = Names::load(&state.users, &state.matches)?;
	let m = state
		.matches
		.load(Some(&id))?
		.into_iter()
		.next()
		.ok_or(Error::NotFound)?;
	if m.archived && !reader.admin {
		return Err(Error::NotFound);
	}
	let game = m
		.game()
		.ok_or_else(|| Error::Internal(format!("match {id} doesn't replay")))?;
	let legs = game
		.legs
		.iter()
		.map(|l| LegOut {
			starter: l.starter,
			winner: l.winner,
			visits: l
				.visits
				.iter()
				.map(|v| VisitOut {
					player: v.player,
					rest: v.rest,
					darts: v.darts.iter().map(|d| d.label()).collect(),
					points: v.points(),
					bust: v.bust,
					checkout: v.checkout,
				})
				.collect(),
		})
		.collect();
	Ok(Json(MatchDetail {
		stats: (0..m.players.len())
			.map(|i| Stats::of(&game, i).into())
			.collect(),
		legs,
		inputs: m.inputs.len(),
		undos: m.inputs.iter().filter(|t| t.input == Input::Undo).count(),
		summary: summary(&m, &game, &names),
	}))
}

/// The winner of the week, e.g. for the office display
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct WeekWinner {
	pub name: String,
	/// matches won this week
	pub wins: u32,
	/// ended matches played this week
	pub matches: u32,
	/// the 3 dart average over those matches, one decimal
	pub average: f64,
}

impl Matches {
	/// Who won the most of the ended matches received since `since`
	/// (seconds), the better average over them breaks a tie; archived
	/// matches don't count, guests count with their name
	pub(super) fn week_winner(
		&self,
		users: &Users,
		since: i64,
	) -> Result<Option<WeekWinner>> {
		let mut by_player: HashMap<PlayerRef, (u32, u32, Stats)> =
			HashMap::new();
		for m in self.load_where(None, Some(since))? {
			if m.archived {
				continue;
			}
			let Some(game) = m.game() else { continue };
			if !game.ended {
				continue;
			}
			let winner = game.winner();
			for (i, p) in m.players.iter().enumerate() {
				let e =
					by_player.entry(p.clone()).or_insert((0, 0, Stats::new()));
				if winner == Some(i) {
					e.0 += 1;
				}
				e.1 += 1;
				e.2.add(&Stats::of(&game, i));
			}
		}
		let best = by_player
			.into_iter()
			.filter(|(_, (wins, ..))| *wins > 0)
			// the key last, so a full tie doesn't flip between polls
			.max_by(|(pa, a), (pb, b)| {
				a.0.cmp(&b.0)
					.then(a.2.average().total_cmp(&b.2.average()))
					.then_with(|| pb.key().cmp(&pa.key()))
			});
		let Some((p, (wins, matches, stats))) = best else {
			return Ok(None);
		};
		let names = Names::load(users, self)?;
		Ok(Some(WeekWinner {
			name: names.player(&p).name,
			wins,
			matches,
			average: (stats.average() * 10.0).round() / 10.0,
		}))
	}
}

/// the week starts on Monday at midnight here
const TIME_ZONE: &str = "Europe/Zurich";

/// Monday 00:00 in Zurich of the week of `at`, in seconds
fn week_start(at: Timestamp) -> Result<i64> {
	let tz = TimeZone::get(TIME_ZONE)
		.map_err(|e| Error::Internal(format!("time zone: {e}")))?;
	let today = at.to_zoned(tz.clone()).date();
	let monday = today
		.checked_sub((today.weekday().to_monday_zero_offset() as i64).days())
		.and_then(|d| d.to_zoned(tz))
		.map_err(|e| Error::Internal(format!("week start: {e}")))?;
	Ok(monday.timestamp().as_second())
}

#[derive(Debug, Serialize)]
struct Week {
	week: Option<WeekWinner>,
}

/// The winner of the week, `{"week": null}` without one
async fn week(
	State(state): State<AppState>,
	_reader: WeekReader,
) -> Result<Json<Week>> {
	let since = week_start(Timestamp::now())?;
	Ok(Json(Week {
		week: state.matches.week_winner(&state.users, since)?,
	}))
}

pub(super) fn routes() -> Router<AppState> {
	Router::new()
		.route("/stats/week", get(week))
		.route("/players", get(players))
		.route("/players/{key}", get(player))
		.route("/matches", get(list))
		.route("/matches/{id}", get(one))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn week_starts_monday_in_zurich() {
		// Thursday 17.12.2026 21:00 UTC: Monday 14.12. 00:00 in Zurich is
		// Sunday 13.12. 23:00 UTC
		let at: Timestamp = "2026-12-17T21:00:00Z".parse().unwrap();
		let start: Timestamp = "2026-12-13T23:00:00Z".parse().unwrap();
		assert_eq!(week_start(at).unwrap(), start.as_second());
		// Sunday night in Zurich still belongs to that week
		let at: Timestamp = "2026-12-20T22:30:00Z".parse().unwrap();
		assert_eq!(week_start(at).unwrap(), start.as_second());
		// Monday 00:30 in Zurich is the next one
		let at: Timestamp = "2026-12-20T23:30:00Z".parse().unwrap();
		let next: Timestamp = "2026-12-20T23:00:00Z".parse().unwrap();
		assert_eq!(week_start(at).unwrap(), next.as_second());
	}
}
