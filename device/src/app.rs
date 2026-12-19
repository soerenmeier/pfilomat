//! The app at the board: one view with the screens of `app/` (the web
//! version), the match kept as its inputs and replayed for every frame.
//! The window's shape picks the upright or the turned design.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
	Context, Div, FocusHandle, Image, KeyDownEvent, Pixels, Window, div,
	prelude::*, px, relative, rgb,
};
use pfilomat_core::Input;

use crate::comic::Art;
use crate::dev::{DevInput, DevKey};
use crate::model::{self, Match, Outcome, PlayerId};
use crate::net::{Guest, Net, OpenMatch, OpenPlayer, Players, SyncState};
use crate::theme::*;

pub const MAX_PLAYERS: usize = 8;
/// the digits of a setup code
pub const CODE_LEN: usize = 6;
/// the pause after a visit before the next player, like the bar
pub const SWITCH: Duration = Duration::from_millis(500);
/// how long a burst (Bust!, 100+) is shown
pub const BURST: Duration = Duration::from_millis(1000);
const POLL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
	Connect,
	Home,
	Players,
	Order,
	Game,
	Won,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
	/// the home button in a game, `confirm` after the first tap on delete
	Leave {
		confirm: bool,
	},
	Guest,
}

pub struct Person {
	pub id: PlayerId,
	pub name: String,
	pub image: Option<Arc<Image>>,
}

pub struct Burst {
	pub id: u64,
	pub text: String,
	/// 100+: white letters, else red (bust)
	pub ton: bool,
}

/// The stage in window px: where it starts and how the design maps on it
#[derive(Clone, Copy)]
pub struct Stage {
	/// window px per design px
	pub s: f32,
	/// device px per window px
	pub sf: f32,
}

pub struct Device {
	pub net: Net,
	pub screen: Screen,
	pub sheet: Option<Sheet>,
	pub people: Vec<Person>,
	/// the players from the server
	server_players: Players,
	/// guests made here, until the server lists them
	local_guests: Vec<Guest>,
	/// the game picked on the home screen: 501 or 301
	pub mode: u32,
	/// the players picked, in throwing order
	pub order: Vec<PlayerId>,
	pub current: Option<Match>,
	/// 2 or 3: Double or Triple tapped before the number
	pub modifier: Option<u8>,
	/// the pause after a visit, with its id for the bar's animation
	pub switching: Option<u64>,
	pub burst: Option<Burst>,
	next_id: u64,
	/// the leg won stamp's animation restarts with a new id
	pub won_id: u64,
	/// what is typed: the setup code or the guest's name
	pub field: String,
	pub connect_error: Option<String>,
	pub connecting: bool,
	pub focus: FocusHandle,
	net_version: u64,
	pub sync: SyncState,
	/// the svgs of `comic`, per what they show and the scale
	pub art: HashMap<(String, u32), Art>,
	dev: Option<DevInput>,
}

impl Device {
	pub fn new(net: Net, cx: &mut Context<Self>) -> Self {
		cx.spawn(async move |this, cx| {
			loop {
				cx.background_executor().timer(POLL).await;
				if this.update(cx, |this, cx| this.poll(cx)).is_err() {
					break;
				}
			}
		})
		.detach();
		let screen = if net.has_key() {
			Screen::Home
		} else {
			Screen::Connect
		};
		Self {
			net,
			screen,
			sheet: None,
			people: vec![],
			server_players: Players::default(),
			local_guests: vec![],
			mode: 501,
			order: vec![],
			current: None,
			modifier: None,
			switching: None,
			burst: None,
			next_id: 1,
			won_id: 0,
			field: String::new(),
			connect_error: None,
			connecting: false,
			focus: cx.focus_handle(),
			net_version: u64::MAX,
			sync: SyncState::Saved,
			art: HashMap::new(),
			dev: DevInput::start(),
		}
	}

	fn id(&mut self) -> u64 {
		self.next_id += 1;
		self.next_id
	}

	/// What the threads of the server did.
	fn poll(&mut self, cx: &mut Context<Self>) {
		// what the live view typed
		for key in self.dev.as_ref().map(DevInput::take).unwrap_or_default() {
			match key {
				DevKey::Text(t) => self.type_text(&t, cx),
				DevKey::Key(k) => self.press(&k, cx),
			}
		}
		let v = self.net.version();
		if v == self.net_version {
			return;
		}
		self.net_version = v;
		self.sync = self.net.sync_state();
		if let Some(players) = self.net.take_players() {
			self.server_players = players;
			self.people_changed();
		}
		if let Some(res) = self.net.take_connect() {
			self.connecting = false;
			match res {
				Ok(()) => {
					self.field.clear();
					self.connect_error = None;
					if self.screen == Screen::Connect {
						self.screen = Screen::Home;
					}
				}
				Err(e) => self.connect_error = Some(e),
			}
		}
		if let Some(open) = self.net.take_open() {
			self.resume_open(open);
		}
		if self.net.take_unauthorized() {
			self.sheet = None;
			self.field.clear();
			self.screen = Screen::Connect;
		}
		cx.notify();
	}

	/// The match that ran when the app stopped: the home screen offers to
	/// go on with it, new inputs go to the same match. When a game was
	/// started before it came, it ends like a match left for later.
	fn resume_open(&mut self, open: OpenMatch) {
		// one ended or deleted here isn't open anymore
		if self.net.pending(&open.id)
			|| self.current.as_ref().is_some_and(|m| m.id == open.id)
		{
			return;
		}
		let mut players = vec![];
		for p in open.players {
			players.push(match p {
				OpenPlayer::User(id) => PlayerId::User(id),
				OpenPlayer::Guest(g) => {
					let id = PlayerId::Guest(g.id.clone());
					// its name before the players are loaded
					if !self.people.iter().any(|x| x.id == id) {
						self.local_guests.push(g);
					}
					id
				}
			});
		}
		self.people_changed();
		let inputs = open.inputs.iter().map(|i| (i.input, i.at)).collect();
		let resumed = Match::resumed(
			open.id,
			open.started_at,
			open.settings,
			players,
			inputs,
		);
		if self.current.is_none() {
			self.current = resumed;
		} else if let Some(mut old) = resumed {
			old.push(Input::End);
			self.net.put_match(
				old.id.clone(),
				old.rev,
				old.body(|p| self.name(p)),
			);
		}
	}

	fn people_changed(&mut self) {
		let p = &self.server_players;
		self.local_guests
			.retain(|g| !p.guests.iter().any(|x| x.id == g.id));
		self.people = p
			.users
			.iter()
			.map(|u| Person {
				id: PlayerId::User(u.id),
				name: u.name.clone(),
				image: u.image.clone(),
			})
			.chain(p.guests.iter().chain(&self.local_guests).map(|g| Person {
				id: PlayerId::Guest(g.id.clone()),
				name: g.name.clone(),
				image: None,
			}))
			.collect();
	}

	pub fn person(&self, id: &PlayerId) -> (&str, Option<&Arc<Image>>) {
		self.people
			.iter()
			.find(|p| p.id == *id)
			.map(|p| (p.name.as_str(), p.image.as_ref()))
			.unwrap_or(("?", None))
	}

	pub fn name(&self, id: &PlayerId) -> String {
		self.person(id).0.to_string()
	}

	/// The player at a position of the current match.
	pub fn player(&self, pos: usize) -> (&str, Option<&Arc<Image>>) {
		match self.current.as_ref().and_then(|m| m.players.get(pos)) {
			Some(id) => self.person(id),
			None => ("?", None),
		}
	}

	fn send(&self) {
		if let Some(m) = &self.current {
			self.net
				.put_match(m.id.clone(), m.rev, m.body(|p| self.name(p)));
		}
	}

	pub fn go(&mut self, screen: Screen, cx: &mut Context<Self>) {
		self.screen = screen;
		self.sheet = None;
		cx.notify();
	}

	// ---------- picking the players ----------

	/// A new game starts with nobody picked.
	pub fn choose_mode(&mut self, mode: u32, cx: &mut Context<Self>) {
		self.mode = mode;
		self.order.clear();
		self.go(Screen::Players, cx);
	}

	pub fn toggle_player(&mut self, id: PlayerId, cx: &mut Context<Self>) {
		if let Some(i) = self.order.iter().position(|p| *p == id) {
			self.order.remove(i);
		} else if self.order.len() < MAX_PLAYERS {
			self.order.push(id);
		}
		cx.notify();
	}

	/// One player needs no order.
	pub fn players_next(&mut self, cx: &mut Context<Self>) {
		match self.order.len() {
			0 => {}
			1 => self.start_match(cx),
			_ => self.go(Screen::Order, cx),
		}
	}

	pub fn move_player(
		&mut self,
		i: usize,
		down: bool,
		cx: &mut Context<Self>,
	) {
		let j = if down { i + 1 } else { i.wrapping_sub(1) };
		if j < self.order.len() {
			self.order.swap(i, j);
			cx.notify();
		}
	}

	pub fn open_guest(&mut self, cx: &mut Context<Self>) {
		self.field.clear();
		self.sheet = Some(Sheet::Guest);
		cx.notify();
	}

	/// A guest has no login, only a name; the server learns it with the
	/// sync.
	pub fn add_guest(&mut self, cx: &mut Context<Self>) {
		let name = self.field.trim().to_string();
		if name.is_empty() {
			return;
		}
		let guest = Guest {
			id: uuid::Uuid::new_v4().to_string(),
			name,
		};
		self.local_guests.push(guest.clone());
		self.people_changed();
		if self.order.len() < MAX_PLAYERS {
			self.order.push(PlayerId::Guest(guest.id.clone()));
		}
		self.net.add_guest(guest);
		self.field.clear();
		self.sheet = None;
		cx.notify();
	}

	// ---------- the match ----------

	pub fn start_match(&mut self, cx: &mut Context<Self>) {
		// a match left for later and not continued ends with what it has
		self.end_current();
		self.current = Some(Match::new(self.mode, self.order.clone()));
		self.modifier = None;
		self.switching = None;
		self.burst = None;
		self.send();
		self.go(Screen::Game, cx);
	}

	fn end_current(&mut self) {
		if let Some(m) = &mut self.current
			&& !m.ended()
		{
			m.push(Input::End);
		}
		self.send();
		self.current = None;
	}

	pub fn resume(&mut self, cx: &mut Context<Self>) {
		let Some(m) = &self.current else {
			return;
		};
		let won = model::won(&m.game()).is_some();
		self.modifier = None;
		self.go(if won { Screen::Won } else { Screen::Game }, cx);
	}

	/// A number of the keypad: 0-20, 25 or 50 (the bullseye).
	pub fn throw(&mut self, value: u8, cx: &mut Context<Self>) {
		if self.switching.is_some() {
			return;
		}
		let modifier = self.modifier.unwrap_or(1);
		let (segment, mult) = match value {
			// there is no triple bull, the keys are greyed out
			25 | 50 if modifier == 3 => return,
			50 => (25, 2),
			0 => (0, 1),
			v => (v, modifier),
		};
		let Some(m) = &mut self.current else {
			return;
		};
		let Some(outcome) = m.dart(segment, mult) else {
			return;
		};
		self.modifier = None;
		self.send();
		match outcome {
			Outcome::Next => {}
			Outcome::LegWon => {
				self.won_id = self.id();
				self.screen = Screen::Won;
			}
			Outcome::VisitDone { bust, scored } => {
				// half a second to see the visit, the board shows that it
				// moves on
				let id = self.id();
				self.switching = Some(id);
				cx.spawn(async move |this, cx| {
					cx.background_executor().timer(SWITCH).await;
					let _ = this.update(cx, |this, cx| {
						if this.switching == Some(id) {
							this.switching = None;
							cx.notify();
						}
					});
				})
				.detach();
				if bust {
					self.show_burst("Bust!".into(), false, cx);
				} else if scored >= 100 {
					self.show_burst(scored.to_string(), true, cx);
				}
			}
		}
		cx.notify();
	}

	fn show_burst(&mut self, text: String, ton: bool, cx: &mut Context<Self>) {
		let id = self.id();
		self.burst = Some(Burst { id, text, ton });
		cx.spawn(async move |this, cx| {
			cx.background_executor().timer(BURST).await;
			let _ = this.update(cx, |this, cx| {
				if this.burst.as_ref().is_some_and(|b| b.id == id) {
					this.burst = None;
					cx.notify();
				}
			});
		})
		.detach();
	}

	pub fn toggle_modifier(&mut self, mult: u8, cx: &mut Context<Self>) {
		if self.switching.is_some() {
			return;
		}
		self.modifier = if self.modifier == Some(mult) {
			None
		} else {
			Some(mult)
		};
		cx.notify();
	}

	/// Takes back the last dart, an undo is stored as an input.
	pub fn undo(&mut self, cx: &mut Context<Self>) {
		if self.switching.is_some() {
			return;
		}
		let Some(m) = &mut self.current else {
			return;
		};
		if !model::can_undo(&m.game()) || !m.push(Input::Undo) {
			return;
		}
		self.modifier = None;
		self.send();
		self.go(Screen::Game, cx);
	}

	pub fn next_leg(&mut self, cx: &mut Context<Self>) {
		let Some(m) = &mut self.current else {
			return;
		};
		if m.push(Input::NextLeg) {
			self.send();
		}
		self.modifier = None;
		self.go(Screen::Game, cx);
	}

	/// The results stay, on the server too.
	pub fn end_match(&mut self, cx: &mut Context<Self>) {
		self.end_current();
		self.go(Screen::Home, cx);
	}

	pub fn delete_match(&mut self, cx: &mut Context<Self>) {
		if !self.current.as_ref().is_some_and(Match::deletable) {
			return;
		}
		if let Some(m) = self.current.take() {
			self.net.delete_match(m.id);
		}
		self.go(Screen::Home, cx);
	}

	pub fn open_leave(&mut self, cx: &mut Context<Self>) {
		self.sheet = Some(Sheet::Leave { confirm: false });
		cx.notify();
	}

	pub fn close_sheet(&mut self, cx: &mut Context<Self>) {
		self.sheet = None;
		cx.notify();
	}

	pub fn confirm_delete(&mut self, cx: &mut Context<Self>) {
		match self.sheet {
			Some(Sheet::Leave { confirm: false }) => {
				self.sheet = Some(Sheet::Leave { confirm: true });
				cx.notify();
			}
			Some(Sheet::Leave { confirm: true }) => self.delete_match(cx),
			_ => {}
		}
	}

	// ---------- typing ----------

	/// Sends the 6 digits of the setup code.
	pub fn connect(&mut self, cx: &mut Context<Self>) {
		if self.field.len() != CODE_LEN || self.connecting {
			return;
		}
		self.connect_error = None;
		self.connecting = true;
		self.net.pair(self.field.clone());
		cx.notify();
	}

	/// A key of the number pad on the connect screen.
	pub fn code_key(&mut self, key: Option<char>, cx: &mut Context<Self>) {
		match key {
			Some(d) => self.type_text(&d.to_string(), cx),
			None => self.press("backspace", cx),
		}
	}

	fn typing(&self) -> bool {
		self.sheet == Some(Sheet::Guest)
			|| (self.sheet.is_none() && self.screen == Screen::Connect)
	}

	fn key_down(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
		let k = &e.keystroke;
		let m = &k.modifiers;
		match k.key.as_str() {
			"enter" | "backspace" | "escape" => self.press(&k.key, cx),
			"v" if m.control || m.platform => {
				if let Some(text) =
					cx.read_from_clipboard().and_then(|c| c.text())
				{
					self.type_text(text.trim(), cx);
				}
			}
			// the guest's name gets its text through the input handler
			// (`input.rs`), from a keyboard and the on-screen one alike
			_ if self.sheet == Some(Sheet::Guest) => {}
			_ => {
				if let Some(c) = &k.key_char
					&& !(m.control || m.alt || m.platform)
				{
					self.type_text(c, cx);
				}
			}
		}
	}

	/// enter, backspace or escape
	fn press(&mut self, key: &str, cx: &mut Context<Self>) {
		if key == "escape" && self.sheet.is_some() {
			return self.close_sheet(cx);
		}
		if !self.typing() {
			return;
		}
		match key {
			"enter" => {
				return if self.sheet == Some(Sheet::Guest) {
					self.add_guest(cx)
				} else {
					self.connect(cx)
				};
			}
			"backspace" => {
				if self.connecting {
					return;
				}
				self.field.pop();
			}
			_ => return,
		}
		cx.notify();
	}

	pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
		if !self.typing() {
			return;
		}
		if self.sheet.is_none() {
			// the setup code: digits only, sent with the sixth
			if self.connecting {
				return;
			}
			let digits = text.chars().filter(char::is_ascii_digit);
			self.field.extend(digits);
			self.field.truncate(CODE_LEN);
			self.connect_error = None;
			if self.field.len() == CODE_LEN {
				self.connect(cx);
			}
			return cx.notify();
		}
		self.field.push_str(text);
		if self.field.chars().count() > 40 {
			self.field = self.field.chars().take(40).collect();
		}
		cx.notify();
	}
}

impl Render for Device {
	fn render(
		&mut self,
		window: &mut Window,
		cx: &mut Context<Self>,
	) -> impl IntoElement {
		let view = window.viewport_size();
		let (vw, vh) = (f32::from(view.width), f32::from(view.height));
		// upright or turned, the design fits into the window
		let turned = vw > vh;
		let (dw, dh) = if turned { LANDSCAPE } else { PORTRAIT };
		let s = (vw / dw).min(vh / dh).max(0.01);
		set_stage(s, turned);
		let sf = window.scale_factor();
		let stage = Stage { s, sf };
		// the stage starts on a whole device pixel, the keypad lines too
		let snap = |v: f32| -> Pixels { px((v * sf).round() / sf) };
		let left = snap((vw - dw * s) / 2.);
		let top = snap((vh - dh * s) / 2.);

		let content: Div = match self.screen {
			Screen::Connect => self.connect_view(window, cx),
			Screen::Home => self.home(window, cx),
			Screen::Players => self.players(window, cx),
			Screen::Order => self.order_view(window, cx),
			Screen::Game => self.game(stage, window, cx),
			Screen::Won => self.won_view(window, cx),
		};
		let burst = if self.screen == Screen::Game {
			self.burst_view(window)
		} else {
			None
		};
		let sheet = self.sheet_view(window, cx);
		// a tapped button comes back up frame by frame
		if crate::ui::pressing() {
			window.request_animation_frame();
		}

		div()
			.id("root")
			.size_full()
			.bg(rgb(OUTSIDE))
			.font_family(FONT)
			.text_color(rgb(INK))
			.line_height(relative(1.1))
			.track_focus(&self.focus)
			.on_key_down(cx.listener(|this, e, _, cx| this.key_down(e, cx)))
			.child(
				div()
					.absolute()
					.left(left)
					.top(top)
					.w(u(dw))
					.h(u(dh))
					.overflow_hidden()
					.bg(rgb(PAPER))
					.child(content.size_full())
					.children(burst)
					.children(sheet),
			)
	}
}

/// The dot with Saved / Saving… / Offline / Not saved, the dot alone
/// without `label`.
pub fn sync_view(state: SyncState, label: bool) -> Div {
	let (color, text) = match state {
		SyncState::Saved => (0x3fbf5f, "Saved"),
		SyncState::Saving => (YELLOW, "Saving…"),
		SyncState::Offline => (PAPER_2, "Offline"),
		SyncState::Refused => (RED, "Not saved"),
	};
	div()
		.flex()
		.flex_none()
		.items_center()
		.gap(u(12.))
		.text_size(u(30.))
		.font_weight(weight(800.))
		.text_color(rgba_hsla(INK_SOFT))
		.whitespace_nowrap()
		.child(
			div()
				.size(u(22.))
				.rounded_full()
				.bg(rgb(color))
				.border(u(3.))
				.border_color(rgb(INK)),
		)
		.when(label, |d| d.child(text))
}
