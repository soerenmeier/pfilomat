//! Buttons and headers several screens share: comic outlines with hard
//! shadows that shrink while pressed and come back slowly after a tap.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use gpui::{
	BoxShadow, Div, Element, ElementId, MouseButton, SharedString, Stateful,
	Window, div, prelude::*, rgb, svg,
};

use crate::app::Device;
use crate::comic::Letters;
use crate::theme::*;

/// How long a tapped button stays down at least, from the touch on
const HOLD: Duration = Duration::from_millis(180);
/// How long it then takes to come back up
const BACK: Duration = Duration::from_millis(260);

/// The last button touched: when the finger went down and up.
struct Tap {
	id: ElementId,
	down: Instant,
	up: Option<Instant>,
}

impl Tap {
	/// When the button starts to come back up.
	fn back(&self) -> Instant {
		self.up.unwrap_or(self.down).max(self.down + HOLD)
	}
}

thread_local! {
	static TAP: RefCell<Option<Tap>> = const { RefCell::new(None) };
}

/// How far the last tap still holds the button `id` down after the finger
/// left: 1 down, 0 up. While the finger is on it, `active` keeps it down.
pub fn sunk(id: &ElementId) -> f32 {
	TAP.with_borrow(|tap| {
		let Some(tap) = tap.as_ref().filter(|t| &t.id == id) else {
			return 0.;
		};
		let x = Instant::now()
			.saturating_duration_since(tap.back())
			.as_secs_f32()
			/ BACK.as_secs_f32();
		// eases out: quick at first, then settles
		(1. - x.min(1.)).powi(2)
	})
}

/// Whether a tapped button is still coming back up: the root view then
/// asks for the next frame.
pub fn pressing() -> bool {
	TAP.with_borrow(|tap| {
		tap.as_ref()
			.is_some_and(|t| Instant::now() < t.back() + BACK)
	})
}

/// The shadow between `rest` (0) and `down` (1).
pub fn between(rest: &BoxShadow, down: &BoxShadow, t: f32) -> BoxShadow {
	let mut s = rest.clone();
	s.offset.x = rest.offset.x + (down.offset.x - rest.offset.x) * t;
	s.offset.y = rest.offset.y + (down.offset.y - rest.offset.y) * t;
	s
}

pub trait Press {
	/// Remembers the taps on this element for `sunk`.
	fn tapped(self) -> Self;
	/// A hard shadow `rest` that goes `down` while pressed and stays down
	/// a moment after a tap, so even a quick one shows.
	fn press(self, rest: BoxShadow, down: BoxShadow) -> Self;
}

impl Press for Stateful<Div> {
	fn tapped(self) -> Self {
		let id = Element::id(&self).expect("a pressable element has an id");
		let down_id = id.clone();
		self.on_mouse_down(MouseButton::Left, move |_, _, _| {
			TAP.set(Some(Tap {
				id: down_id.clone(),
				down: Instant::now(),
				up: None,
			}))
		})
		// a release also fires when the press began elsewhere: only end
		// the tap of this element that is still down
		.on_mouse_up(MouseButton::Left, move |_, window, _| {
			TAP.with_borrow_mut(|tap| {
				if let Some(tap) =
					tap.as_mut().filter(|t| t.id == id && t.up.is_none())
				{
					tap.up = Some(Instant::now());
				}
			});
			window.refresh();
		})
	}

	fn press(self, rest: BoxShadow, down: BoxShadow) -> Self {
		let id = Element::id(&self).expect("a pressable element has an id");
		let now = between(&rest, &down, sunk(&id));
		self.tapped()
			.shadow(vec![now])
			.active(move |s| s.shadow(vec![down.clone()]))
	}
}

/// A round green button with an icon (back, home).
pub fn round_button(
	id: impl Into<ElementId>,
	icon: &str,
	size: f32,
	icon_size: f32,
) -> Stateful<Div> {
	div()
		.id(id)
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.size(u(size))
		.rounded_full()
		.bg(rgb(GREEN))
		.border(u(5.))
		.border_color(rgb(INK))
		.press(hard(6.), hard(2.))
		.child(
			svg()
				.path(SharedString::from(format!("icons/{icon}.svg")))
				.size(u(icon_size))
				.text_color(rgb(CARD)),
		)
}

/// The big green button at the bottom of a screen, with a small line
/// below the label.
pub fn cta(
	id: impl Into<ElementId>,
	label: impl Into<SharedString>,
	small: Option<String>,
	enabled: bool,
) -> Stateful<Div> {
	div()
		.id(id)
		.flex()
		.flex_col()
		.items_center()
		.justify_center()
		.w_full()
		.h(u(if land() { 140. } else { 170. }))
		.rounded_full()
		.bg(rgb(GREEN))
		.text_color(rgb(CARD))
		.border(u(6.))
		.border_color(rgb(INK))
		.when(!enabled, |d| d.shadow(vec![hard(10.)]).opacity(0.3))
		.when(enabled, |d| d.press(hard(10.), hard(3.)))
		.child(text(label, 52., 900.).line_height(u(58.)))
		.children(
			small.map(|s| text(s, 32., 700.).text_color(rgb(YELLOW)).mt(u(2.))),
		)
}

/// The kinds of the buttons on leg won and the panels
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
	/// yellow, the way on
	Primary,
	/// paper
	Plain,
	/// red letters and outline, deletes
	Danger,
	/// red, the second tap deletes
	Confirm,
}

pub fn btn(
	id: impl Into<ElementId>,
	label: impl Into<SharedString>,
	kind: Btn,
	height: f32,
	size: f32,
) -> Stateful<Div> {
	let (bg, fg, edge, shadow) = match kind {
		Btn::Primary => (YELLOW, INK, INK, 10.),
		Btn::Plain => (CARD, INK, INK, 7.),
		Btn::Danger => (CARD, RED, RED, 5.),
		Btn::Confirm => (RED, CARD, INK, 7.),
	};
	let border = if kind == Btn::Primary { 6. } else { 5. };
	let drop = |o: f32| {
		let mut s = hard(o);
		s.color = rgb(edge).into();
		s
	};
	div()
		.id(id)
		.flex()
		.items_center()
		.justify_center()
		.h(u(height))
		.rounded_full()
		.px(u(30.))
		.bg(rgb(bg))
		.text_color(rgb(fg))
		.border(u(border))
		.border_color(rgb(edge))
		.press(drop(shadow), drop(2.))
		.child(text(label, size, 900.).text_center())
}

impl Device {
	/// The header of Players, Order and Connect: an optional back button,
	/// a red line above a comic title.
	pub fn head(
		&mut self,
		back: Option<Stateful<Div>>,
		eyebrow: &str,
		title: &str,
		window: &Window,
	) -> Div {
		let title = self.letters(
			&title.to_uppercase(),
			&Letters::shout(116., YELLOW, 5., 7.),
			window,
		);
		div()
			.flex()
			.items_center()
			.gap(u(40.))
			.pt(u(if land() { 56. } else { 80. }))
			.pl(u(80.))
			.pr(u(88.))
			.children(back)
			.child(
				div()
					.flex()
					.flex_col()
					.child(caps(eyebrow, 34., 800., 0.12).text_color(rgb(RED)))
					.child(title.view().mt(u(2.))),
			)
	}
}
