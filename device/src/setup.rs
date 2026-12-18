//! Who plays? and Order: who plays and who throws first. Players are
//! comic cards, yellow when picked with their place in the order.

use gpui::{
	ClickEvent, Context, Div, ElementId, Window, div, prelude::*, rgb, svg,
};

use crate::app::{Device, Screen};
use crate::comic::Art;
use crate::model::PlayerId;
use crate::theme::*;
use crate::ui::{cta, round_button};

/// the yellow of a picked card or the first row, with faint dots
const PICKED_DOTS: f32 = 0.1;

impl Device {
	/// The yellow halftone panel of a card inside its `border`.
	fn card_dots(
		&mut self,
		w: f32,
		h: f32,
		radius: f32,
		border: f32,
		window: &Window,
	) -> Art {
		self.dots(
			w - 2. * border,
			h - 2. * border,
			radius - border,
			YELLOW,
			PICKED_DOTS,
			window,
		)
	}

	pub fn players(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
		let turned = land();
		let mode = if self.mode == 501 {
			"501 · Double-Out"
		} else {
			"301 · Single-Out"
		};
		let back =
			round_button("back", "back", 104., 56.).on_click(cx.listener(
				|this, _: &ClickEvent, _, cx| this.go(Screen::Home, cx),
			));
		let head = self.head(Some(back), mode, "Who plays?", window);
		let (cols, card_h, face_size) = if turned {
			(5, 340., 190.)
		} else {
			(3, 400., 230.)
		};
		let gap_x = 36.;
		let card_w =
			(design().0 - 168. - gap_x * (cols - 1) as f32) / cols as f32;
		let yellow = self.card_dots(card_w, card_h, 34., 5., window);

		let mut grid = div()
			.id("grid")
			.overflow_y_scroll()
			.max_h(u(if turned { 850. } else { 1590. }))
			.pt(u(if turned { 50. } else { 70. }))
			.pl(u(80.))
			.pr(u(88.))
			.pb(u(if turned { 50. } else { 60. }))
			.grid()
			.grid_cols(cols)
			.gap_x(u(gap_x))
			.gap_y(u(40.));
		let card = |id: ElementId| {
			div()
				.id(id)
				.relative()
				.w_full()
				.h(u(card_h))
				.rounded(u(34.))
				.flex()
				.flex_col()
				.items_center()
				.justify_center()
				.gap(u(22.))
		};
		for p in &self.people {
			let place = self.order.iter().position(|o| *o == p.id);
			let id = p.id.clone();
			// the sticker is beside the card, not in it: gpui draws a
			// border over the children
			grid = grid.child(
				div()
					.id(player_element(&p.id))
					.group("pick")
					.relative()
					.w_full()
					.h(u(card_h))
					.on_click(cx.listener(
						move |this, _: &ClickEvent, _, cx| {
							this.toggle_player(id.clone(), cx)
						},
					))
					.child(
						div()
							.id("card")
							.relative()
							.size_full()
							.rounded(u(34.))
							.flex()
							.flex_col()
							.items_center()
							.justify_center()
							.gap(u(22.))
							.bg(rgb(if place.is_some() {
								YELLOW
							} else {
								CARD
							}))
							.border(u(5.))
							.border_color(rgb(INK))
							.shadow(vec![hard(8.)])
							.group_active("pick", |s| s.shadow(vec![hard(3.)]))
							.when(place.is_some(), |d| {
								d.child(
									yellow.view().absolute().top_0().left_0(),
								)
							})
							.child(face(
								p.image.as_ref(),
								&p.name,
								face_size,
								5.,
							))
							.child(
								text(p.name.clone(), 46., 900.)
									.max_w(u(card_w * 0.9))
									.truncate(),
							),
					)
					.children(place.map(|i| {
						// the place in the order as a sticker on the corner
						div()
							.absolute()
							.top(u(-26.))
							.right(u(-22.))
							.size(u(96.))
							.rounded_full()
							.bg(rgb(RED))
							.text_color(rgb(CARD))
							.border(u(5.))
							.border_color(rgb(INK))
							.shadow(vec![hard(4.)])
							.flex()
							.items_center()
							.justify_center()
							.child(num((i + 1).to_string(), 56.))
					})),
			);
		}
		grid = grid.child(
			card("guest".into())
				.border(u(5.))
				.border_dashed()
				.border_color(rgba_hsla(0x16161659))
				.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
					this.open_guest(cx)
				}))
				.child(
					div()
						.size(u(face_size))
						.flex()
						.items_center()
						.justify_center()
						.text_color(rgba_hsla(INK_SOFT))
						.child(text("+", 140., 300.).line_height(u(140.))),
				)
				.child(text("Guest", 46., 900.)),
		);

		let n = self.order.len();
		let label = match n {
			0 => "Tap the players".to_string(),
			1 => "Game on".to_string(),
			n => format!("Next · {n} players"),
		};
		div().relative().child(head).child(grid).child(foot(
			cta("players-next", label, None, n > 0).on_click(
				cx.listener(|this, _: &ClickEvent, _, cx| {
					this.players_next(cx)
				}),
			),
		))
	}

	pub fn order_view(
		&mut self,
		window: &Window,
		cx: &mut Context<Self>,
	) -> Div {
		let turned = land();
		let n = self.order.len();
		// fewer players get bigger rows; turned, five and more go in two
		// columns
		let two_cols = turned && n > 4;
		let (row_h, face_size, no_size, name_size, arrow, icon, gap, top) =
			match (turned, n) {
				(false, 0..=3) => (300., 220., 160., 66., 132., 68., 44., 90.),
				(false, 4) => (210., 150., 130., 58., 116., 60., 36., 90.),
				(false, _) => (140., 104., 90., 42., 96., 50., 20., 70.),
				(true, 0..=3) => (200., 150., 120., 58., 116., 60., 30., 40.),
				(true, 4) => (180., 150., 130., 58., 116., 60., 36., 40.),
				(true, _) => (150., 104., 90., 42., 96., 50., 24., 50.),
			};
		let row_w = match (turned, two_cols) {
			(false, _) => 1120.,
			(true, false) => 1300.,
			(true, true) => (1920. - 168. - 48.) / 2.,
		};
		let back =
			round_button("back", "back", 104., 56.).on_click(cx.listener(
				|this, _: &ClickEvent, _, cx| this.go(Screen::Players, cx),
			));
		let head = self.head(Some(back), "Who throws first?", "Order", window);
		let yellow = self.card_dots(row_w, row_h, 34., 5., window);
		let arrow_button = |i: usize, down: bool, enabled: bool| {
			div()
				.id(("arrow", i * 2 + down as usize))
				.flex()
				.flex_none()
				.items_center()
				.justify_center()
				.size(u(arrow))
				.rounded_full()
				.border(u(5.))
				.when(enabled, |d| {
					d.bg(rgb(GREEN))
						.border_color(rgb(INK))
						.shadow(vec![hard(5.)])
						.active(|s| s.shadow(vec![hard(1.)]))
						.on_click(cx.listener(
							move |this, _: &ClickEvent, _, cx| {
								this.move_player(i, down, cx)
							},
						))
				})
				.when(!enabled, |d| d.border_color(rgba_hsla(0x16161633)))
				.child(
					svg()
						.path(if down {
							"icons/down.svg"
						} else {
							"icons/up.svg"
						})
						.size(u(icon))
						.text_color(if enabled {
							rgb(CARD).into()
						} else {
							rgba_hsla(0x16161633)
						}),
				)
		};

		let row = |i: usize, id: &PlayerId| {
			let (name, image) = self.person(id);
			div()
				.relative()
				.flex()
				.items_center()
				.gap(u(36.))
				.w(u(row_w))
				.h(u(row_h))
				.pl(u(30.))
				.pr(u(36.))
				.rounded(u(34.))
				.bg(rgb(if i == 0 { YELLOW } else { CARD }))
				.border(u(5.))
				.border_color(rgb(INK))
				.shadow(vec![hard(if n > 4 { 6. } else { 8. })])
				.when(i == 0, |d| {
					d.child(yellow.view().absolute().top_0().left_0())
				})
				.child(
					num((i + 1).to_string(), no_size)
						.w(u(no_size * 0.65))
						.flex_none()
						.flex()
						.justify_center()
						.text_color(if i == 0 {
							rgb(INK).into()
						} else {
							rgba_hsla(INK_SOFT)
						}),
				)
				.child(face(image, name, face_size, 5.))
				.child(
					div()
						.flex()
						.flex_col()
						.min_w_0()
						.child(
							text(name.to_string(), name_size, 900.).truncate(),
						)
						.when(i == 0, |d| {
							d.child(
								caps("starts", 30., 800., 0.14)
									.mt(u(6.))
									.text_color(rgb(RED)),
							)
						}),
				)
				.child(
					div()
						.ml_auto()
						.flex()
						.flex_none()
						.gap(u(24.))
						.child(arrow_button(i, false, i > 0))
						.child(arrow_button(i, true, i + 1 < n)),
				)
		};

		let list = if two_cols {
			// four down the first column, the rest in the second
			let col = |range: std::ops::Range<usize>| {
				div()
					.flex()
					.flex_col()
					.gap(u(gap))
					.children(range.map(|i| row(i, &self.order[i])))
			};
			div()
				.flex()
				.gap(u(48.))
				.pt(u(top))
				.pl(u(80.))
				.child(col(0..4))
				.child(col(4..n))
		} else {
			div()
				.flex()
				.flex_col()
				.items_center()
				.gap(u(gap))
				.pt(u(top))
				.children(
					self.order.iter().enumerate().map(|(i, id)| row(i, id)),
				)
		};
		let first =
			self.order.first().map(|p| self.name(p)).unwrap_or_default();
		div().relative().child(head).child(list).child(foot(
			cta("start", "Game on", Some(format!("{first} starts")), true)
				.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
					this.start_match(cx)
				})),
		))
	}
}

/// The button at the bottom of the screen.
fn foot(child: impl IntoElement) -> Div {
	div()
		.absolute()
		.left(u(80.))
		.right(u(88.))
		.bottom(u(if land() { 56. } else { 88. }))
		.child(child)
}

/// The element id of a player's tile.
fn player_element(id: &PlayerId) -> ElementId {
	ElementId::Name(match id {
		PlayerId::User(u) => format!("u{u}").into(),
		PlayerId::Guest(g) => format!("g{g}").into(),
	})
}
