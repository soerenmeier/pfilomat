//! Buttons and headers several screens share.

use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, rgb, svg};

use crate::theme::*;

/// A round dark button with an icon (back, home).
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
		.bg(rgb(INK))
		.active(|s| s.bg(rgb(INK_2)))
		.child(
			svg()
				.path(SharedString::from(format!("icons/{icon}.svg")))
				.size(u(icon_size))
				.text_color(rgb(PAPER)),
		)
}

/// The header of Spieler, Reihenfolge and Verbinden: an optional back
/// button, a small line above a big title.
pub fn head(back: Option<Stateful<Div>>, eyebrow: &str, title: &str) -> Div {
	div()
		.flex()
		.items_center()
		.gap(u(44.))
		.pt(u(80.))
		.px(u(80.))
		.children(back)
		.child(
			div()
				.flex()
				.flex_col()
				.child(
					caps(eyebrow, 28., 700., 0.2)
						.text_color(rgba_hsla(INK_SOFT)),
				)
				.child(
					text(title.to_string(), 84., 900.)
						.line_height(u(84.))
						.mt(u(6.)),
				),
		)
}

/// The big dark button at the bottom of a screen, with a small line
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
		.h(u(170.))
		.rounded_full()
		.bg(rgb(INK))
		.text_color(rgb(PAPER))
		.when(!enabled, |d| d.opacity(0.25))
		.when(enabled, |d| d.active(|s| s.bg(rgb(INK_2))))
		.child(text(label, 50., 800.).line_height(u(56.)))
		.children(small.map(|s| text(s, 28., 600.).opacity(0.7).mt(u(4.))))
}

/// The kinds of the buttons on the dark screens (leg won, the sheets)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
	/// yellow, the way on
	Primary,
	/// a light outline
	Outline,
	/// red outline, deletes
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
	let base = div()
		.id(id)
		.flex()
		.items_center()
		.justify_center()
		.h(u(height))
		.rounded_full()
		.px(u(30.))
		.child(text(label, size, 800.).text_center());
	match kind {
		Btn::Primary => base
			.bg(rgb(YELLOW))
			.text_color(rgb(INK))
			.active(|s| s.bg(rgb(0xe0b120))),
		Btn::Outline => base
			.text_color(rgb(PAPER))
			.shadow(vec![ring(4., 0xf4ecd659, true)])
			.active(|s| s.bg(rgba_hsla(0xf4ecd61a))),
		Btn::Danger => base
			.text_color(rgb(0xffb3a3))
			.shadow(vec![ring(4., 0xe1452a99, true)])
			.active(|s| s.bg(rgba_hsla(0xe1452a33))),
		Btn::Confirm => base
			.bg(rgb(RED))
			.text_color(rgb(0xffffff))
			.active(|s| s.bg(rgb(0xc23a22))),
	}
}
