//! Buttons and headers several screens share: comic outlines with hard
//! shadows that shrink while pressed.

use gpui::{
	Div, ElementId, SharedString, Stateful, Window, div, prelude::*, rgb, svg,
};

use crate::app::Device;
use crate::comic::Letters;
use crate::theme::*;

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
		.shadow(vec![hard(6.)])
		.active(|s| s.shadow(vec![hard(2.)]))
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
		.shadow(vec![hard(10.)])
		.when(!enabled, |d| d.opacity(0.3))
		.when(enabled, |d| d.active(|s| s.shadow(vec![hard(3.)])))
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
		.shadow(vec![drop(shadow)])
		.active(move |s| s.shadow(vec![drop(2.)]))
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
