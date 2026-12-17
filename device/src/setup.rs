//! Wer spielt? and Reihenfolge: who plays and who throws first.

use gpui::{ClickEvent, Context, Div, ElementId, div, prelude::*, rgb, svg};

use crate::app::{Device, Screen};
use crate::model::PlayerId;
use crate::theme::*;
use crate::ui::{cta, head, round_button};

impl Device {
	pub fn players(&self, cx: &mut Context<Self>) -> Div {
		let mode = if self.mode == 501 {
			"501 · Double-Out"
		} else {
			"301 · Single-Out"
		};
		let back =
			round_button("back", "back", 104., 60.).on_click(cx.listener(
				|this, _: &ClickEvent, _, cx| this.go(Screen::Home, cx),
			));
		let mut grid = div()
			.id("grid")
			.overflow_y_scroll()
			.max_h(u(1398.))
			.pt(u(110.))
			.px(u(80.))
			.pb(u(40.))
			.grid()
			.grid_cols(3)
			.gap_x(u(40.))
			.gap_y(u(60.));
		for p in &self.people {
			let on = self.order.contains(&p.id);
			let id = p.id.clone();
			grid = grid.child(
				div()
					.id(player_element(&p.id))
					.w_full()
					.flex()
					.flex_col()
					.items_center()
					.gap(u(22.))
					.on_click(cx.listener(
						move |this, _: &ClickEvent, _, cx| {
							this.toggle_player(id.clone(), cx)
						},
					))
					.child(
						div()
							.size(u(300.))
							.rounded_full()
							.when(on, |d| {
								d.shadow(vec![ring(12., 0x13301cff, false)])
							})
							.child(
								picked_face(
									p.image.as_ref(),
									&p.name,
									300.,
									120.,
									on,
								)
								.when(!on, |d| d.opacity(0.55)),
							),
					)
					.child(
						text(p.name.clone(), 40., 700.)
							.text_center()
							.max_w_full()
							.truncate(),
					),
			);
		}
		grid = grid.child(
			div()
				.id("guest")
				.w_full()
				.flex()
				.flex_col()
				.items_center()
				.gap(u(22.))
				.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
					this.open_guest(cx)
				}))
				.child(
					div()
						.size(u(300.))
						.rounded_full()
						.border(u(6.))
						.border_dashed()
						.border_color(rgba_hsla(0x13301c4d))
						.flex()
						.items_center()
						.justify_center()
						.text_color(rgba_hsla(INK_SOFT))
						.child(text("+", 140., 400.).line_height(u(140.))),
				)
				.child(text("Gast", 40., 700.)),
		);

		let n = self.order.len();
		let label = match n {
			0 => "Spieler antippen".to_string(),
			1 => "Anwerfen".to_string(),
			n => format!("Weiter · {n} Spieler"),
		};
		div()
			.relative()
			.child(head(Some(back), mode, "Wer spielt?"))
			.child(grid)
			.child(foot(cta("players-next", label, None, n > 0).on_click(
				cx.listener(|this, _: &ClickEvent, _, cx| {
					this.players_next(cx)
				}),
			)))
	}

	pub fn order_view(&self, cx: &mut Context<Self>) -> Div {
		let n = self.order.len();
		// fewer players get bigger rows
		let (row_h, face_size, no_size, name_size, arrow, arrow_icon, gap, top) =
			match n {
				0..=3 => (250., 180., 110., 50., 120., 64., 28., 90.),
				4 => (210., 150., 110., 50., 120., 64., 28., 90.),
				_ => (140., 104., 80., 42., 100., 54., 14., 70.),
			};
		let back =
			round_button("back", "back", 104., 60.).on_click(cx.listener(
				|this, _: &ClickEvent, _, cx| this.go(Screen::Players, cx),
			));
		let arrow_button = |i: usize, down: bool, enabled: bool| {
			div()
				.id(("arrow", i * 2 + down as usize))
				.flex()
				.flex_none()
				.items_center()
				.justify_center()
				.size(u(arrow))
				.rounded_full()
				.bg(rgb(if enabled { INK } else { PAPER_2 }))
				.when(enabled, |d| {
					d.active(|s| s.bg(rgb(INK_2))).on_click(cx.listener(
						move |this, _: &ClickEvent, _, cx| {
							this.move_player(i, down, cx)
						},
					))
				})
				.child(
					svg()
						.path(if down {
							"icons/down.svg"
						} else {
							"icons/up.svg"
						})
						.size(u(arrow_icon))
						.text_color(if enabled {
							rgb(PAPER).into()
						} else {
							rgba_hsla(0x13301c40)
						}),
				)
		};

		let mut list =
			div().flex().flex_col().gap(u(gap)).pt(u(top)).px(u(80.));
		for (i, id) in self.order.iter().enumerate() {
			let (name, image) = self.person(id);
			list = list.child(
				div()
					.flex()
					.items_center()
					.gap(u(36.))
					.h(u(row_h))
					.pl(u(30.))
					.pr(u(36.))
					.rounded(u(40.))
					.bg(rgb(CARD))
					.shadow(vec![ring(3., LINE, true)])
					.child(
						num((i + 1).to_string(), no_size, 900.)
							.w(u(70.))
							.flex_none()
							.text_center()
							.text_color(if i == 0 {
								rgb(INK).into()
							} else {
								rgba_hsla(INK_SOFT)
							}),
					)
					.child(face(image, name, face_size, 80.))
					.child(
						div()
							.flex()
							.flex_col()
							.min_w_0()
							.child(
								text(name.to_string(), name_size, 800.)
									.truncate(),
							)
							.when(i == 0, |d| {
								d.child(
									caps("beginnt", 26., 700., 0.15)
										.mt(u(6.))
										.text_color(rgba_hsla(INK_SOFT)),
								)
							}),
					)
					.child(
						div()
							.ml_auto()
							.flex()
							.flex_none()
							.gap(u(20.))
							.child(arrow_button(i, false, i > 0))
							.child(arrow_button(i, true, i + 1 < n)),
					),
			);
		}
		let first =
			self.order.first().map(|p| self.name(p)).unwrap_or_default();
		div()
			.relative()
			.child(head(Some(back), "Wer wirft zuerst?", "Reihenfolge"))
			.child(list)
			.child(foot(
				cta(
					"start",
					"Anwerfen",
					Some(format!("{first} beginnt")),
					true,
				)
				.on_click(cx.listener(
					|this, _: &ClickEvent, _, cx| this.start_match(cx),
				)),
			))
	}
}

/// The button at the bottom of the screen.
fn foot(child: impl IntoElement) -> Div {
	div()
		.absolute()
		.left(u(80.))
		.right(u(80.))
		.bottom(u(80.))
		.child(child)
}

/// The element id of a player's tile.
fn player_element(id: &PlayerId) -> ElementId {
	ElementId::Name(match id {
		PlayerId::User(u) => format!("u{u}").into(),
		PlayerId::Guest(g) => format!("g{g}").into(),
	})
}
