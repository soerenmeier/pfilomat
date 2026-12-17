//! The game: the thrower, the next players beside, the Figma keypad.

use gpui::{
	Animation, AnimationExt, ClickEvent, Context, Div, Hsla, ObjectFit,
	SharedString, Stateful, Window, div, img, linear, prelude::*, px, relative,
	rgb, svg,
};

use crate::app::{Device, SWITCH, Stage, sync_view};
use crate::model::{self, Board};
use crate::stamp;
use crate::theme::*;
use crate::ui::round_button;

/// the keypad starts here, design px
const PAD_TOP: f32 = 706.;
/// the lines between the keys
const PAD_LINE: f32 = 8.;
/// five rows of numbers, the Double | Triple row a bit higher
const PAD_ROWS: [f32; 6] = [1., 1., 1., 1., 1., 1.08];

impl Device {
	pub fn game(&self, stage: Stage, cx: &mut Context<Self>) -> Div {
		let Some(m) = &self.current else {
			return div();
		};
		let game = m.game();
		let switching = self.switching.is_some();
		let b = model::board(&game, switching);
		let tag = format!(
			"{} {}",
			m.settings.start,
			if m.settings.double_out {
				"Double-Out"
			} else {
				"Single-Out"
			}
		);

		let header = div()
			.h(u(150.))
			.pt(u(16.))
			.px(u(40.))
			.flex()
			.items_center()
			.gap(u(32.))
			.child(round_button("leave", "home", 88., 44.).on_click(
				cx.listener(|this, _: &ClickEvent, _, cx| this.open_leave(cx)),
			))
			.child(
				div()
					.flex()
					.items_baseline()
					.gap(u(11.))
					.text_size(u(44.))
					.font_weight(weight(800.))
					.child(format!("Leg {}", b.leg))
					.child(
						div()
							.font_weight(weight(600.))
							.text_color(rgba_hsla(INK_SOFT))
							.child(format!("· Runde {}", b.round)),
					),
			)
			.child(div().ml_auto().child(sync_view(self.sync)))
			.child(
				caps(&tag, 26., 800., 0.15)
					.text_color(rgba_hsla(INK_SOFT))
					.border(u(4.))
					.border_color(rgba_hsla(0x13301c4d))
					.rounded(u(14.))
					.px(u(20.))
					.py(u(10.)),
			);

		div()
			.relative()
			.child(header)
			.child(self.board_view(&b, switching))
			.child(self.pad(&b, stage, cx))
	}

	fn board_view(&self, b: &Board, switching: bool) -> Div {
		let n = b.rests.len();
		let side = match n {
			1 => 0.,
			2 => 330.,
			_ => 420.,
		};
		let mut board = div()
			.absolute()
			.top(u(150.))
			.left(u(40.))
			.right(u(40.))
			.h(u(540.))
			.flex()
			.gap(u(16.))
			.child(self.thrower(
				b,
				n > 2,
				switching,
				1200. - if n > 1 { side + 16. } else { 0. },
			));
		if n > 1 {
			board = board.child(self.waiting(b, side, switching));
		}
		board
	}

	fn thrower(
		&self,
		b: &Board,
		many: bool,
		switching: bool,
		card_w: f32,
	) -> Div {
		let (name, image) = self.player(b.thrower);
		let paper_a = |a: u32| rgba_hsla((PAPER << 8) | a);

		let mut throws = div()
			.absolute()
			.left(u(40.))
			.right(u(40.))
			.bottom(u(36.))
			.flex()
			.gap(u(16.));
		for t in 0..3usize {
			let slot = div()
				.flex_1()
				.h(u(128.))
				.rounded(u(26.))
				.flex()
				.flex_col()
				.items_center()
				.justify_center();
			let route =
				t.checked_sub(b.darts.len()).and_then(|i| b.route.get(i));
			throws = throws.child(match (b.darts.get(t), route) {
				(Some(d), _) => {
					let bust = b.bust && t + 1 == b.darts.len();
					slot.bg(rgb(if bust { RED } else { PAPER }))
						.text_color(rgb(if bust { 0xffffff } else { INK }))
						.child(num(d.label(), 72., 800.))
				}
				(None, Some(r)) => slot
					.shadow(vec![ring(4., 0xf6c42a99, true)])
					.text_color(rgb(YELLOW))
					.child(num(r.label(), 72., 800.))
					.child(caps("Checkout", 20., 700., 0.15).mt(u(6.))),
				(None, None) => slot
					.bg(paper_a(0x14))
					.text_color(paper_a(0x40))
					.child(num((t + 1).to_string(), 72., 800.)),
			});
		}
		throws = throws.child(
			div()
				.flex_none()
				.w(u(170.))
				.rounded(u(26.))
				.bg(rgb(INK_2))
				.flex()
				.flex_col()
				.items_center()
				.justify_center()
				.child(num(b.visit_sum.to_string(), 72., 800.))
				.child(
					caps("Aufnahme", 20., 700., 0.15).opacity(0.55).mt(u(6.)),
				),
		);

		let (rest_size, rest_top) = if many { (230., 30.) } else { (300., 0.) };
		div()
			.flex_1()
			.min_w_0()
			.relative()
			.overflow_hidden()
			.rounded(u(44.))
			.bg(rgb(INK))
			.text_color(rgb(PAPER))
			.px(u(40.))
			.py(u(36.))
			.child(
				div()
					.flex()
					.items_center()
					.gap(u(28.))
					.child(
						div()
							.flex_none()
							.rounded_full()
							.shadow(vec![ring(8., 0xf6c42aff, false)])
							.child(face(image, name, 130., 56.)),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.min_w_0()
							.child(text(name.to_string(), 54., 800.).truncate())
							.child(
								div()
									.mt(u(6.))
									.flex()
									.items_center()
									.gap(u(16.))
									.text_size(u(26.))
									.text_color(paper_a(0x99))
									.child(format!(
										"Ø {} · {} Darts",
										avg(b.leg_average),
										b.leg_darts
									))
									.child(legs(b.legs_won[b.thrower])),
							),
					),
			)
			.child(
				num(b.rest.to_string(), rest_size, 800.)
					.absolute()
					.right(u(40.))
					.top(u(rest_top))
					.line_height(u(rest_size * 1.05))
					.text_color(rgb(if b.bust { RED } else { YELLOW })),
			)
			.child(throws)
			.when_some(self.switching.filter(|_| switching), |d, id| {
				// after the third dart a bar runs out the pause until the
				// next player
				// gpui clips to rectangles only: the bar is the rounded
				// bottom border of a card sized box, uncovered from the left
				d.child(
					div()
						.absolute()
						.left_0()
						.top_0()
						.bottom_0()
						.overflow_hidden()
						.child(
							div()
								.w(u(card_w))
								.h_full()
								.rounded(u(44.))
								.border_b(u(12.))
								.border_color(rgb(YELLOW)),
						)
						.with_animation(
							("switching", id as usize),
							Animation::new(SWITCH).with_easing(linear),
							|el, t| el.w(relative(t)),
						),
				)
			})
	}

	/// The others on the right, in throwing order.
	fn waiting(&self, b: &Board, width: f32, switching: bool) -> Div {
		let n = b.rests.len();
		let others = n - 1;
		// with more than four waiting, the last row sums up the rest
		let rows = if others > 4 { 3 } else { others };
		let player = |k: usize| (b.thrower + k) % n;
		let label = |solo: bool| {
			let l =
				caps("Als Nächstes", if solo { 20. } else { 18. }, 800., 0.15)
					.text_color(rgba_hsla(INK_SOFT));
			if solo {
				l
			} else {
				l.absolute().top(u(16.)).left(u(30.))
			}
		};
		let card = |first: bool| {
			div()
				.flex_1()
				.min_h_0()
				.relative()
				.rounded(u(40.))
				.bg(rgb(CARD))
				.shadow(if first && switching {
					vec![ring(6., 0xf6c42aff, true)]
				} else {
					vec![ring(3., LINE, true)]
				})
		};

		let mut col =
			div().flex_none().w(u(width)).flex().flex_col().gap(u(16.));
		for k in 1..=rows {
			let p = player(k);
			let (name, image) = self.player(p);
			let rest = b.rests[p].to_string();
			col = col.child(if n == 2 {
				// one waiting player: a tall card, label on top, the score
				// at the bottom
				card(true)
					.flex()
					.flex_col()
					.items_center()
					.pt(u(34.))
					.px(u(28.))
					.pb(u(36.))
					.child(
						div()
							.self_stretch()
							.flex()
							.justify_center()
							.pb(u(24.))
							.border_b(u(3.))
							.border_color(rgba_hsla(LINE))
							.child(label(true)),
					)
					.child(face(image, name, 150., 56.).mt(u(40.)))
					.child(
						text(name.to_string(), 40., 800.)
							.mt(u(20.))
							.max_w_full()
							.truncate(),
					)
					.child(num(rest, 140., 800.).mt_auto())
					.child(
						div()
							.mt(u(10.))
							.min_h(u(22.))
							.child(legs(b.legs_won[p])),
					)
			} else {
				let rest_size = if others >= 3 { 76. } else { 90. };
				card(k == 1)
					.flex()
					.items_center()
					.gap(u(24.))
					.px(u(30.))
					.when(k == 1, |d| d.pt(u(24.)).child(label(false)))
					.child(face(image, name, 80., 56.))
					.child(
						div()
							.flex()
							.flex_col()
							.min_w_0()
							.child(
								text(name.to_string(), 32., 800.)
									.whitespace_nowrap()
									.truncate(),
							)
							.when(b.legs_won[p] > 0, |d| {
								d.child(legs(b.legs_won[p]).mt(u(8.)))
							}),
					)
					.child(num(rest, rest_size, 800.).ml_auto().flex_none())
			});
		}
		if rows < others {
			let mut rest = card(false)
				.flex()
				.flex_wrap()
				.content_center()
				.items_center()
				.gap_x(u(22.))
				.gap_y(u(10.))
				.px(u(24.))
				.py(u(14.));
			for k in rows + 1..n {
				let p = player(k);
				let (name, image) = self.player(p);
				rest = rest.child(
					div()
						.flex()
						.items_center()
						.gap(u(10.))
						.child(face(image, name, 52., 22.))
						.child(num(b.rests[p].to_string(), 46., 800.)),
				);
			}
			col = col.child(rest);
		}
		col
	}

	/// The keypad: 1-20 in four columns, the side column undo / 0 / 25 /
	/// 50, Double | Triple across the bottom. Its edges are whole device
	/// pixels, so every line between the keys has the same width.
	fn pad(&self, b: &Board, stage: Stage, cx: &mut Context<Self>) -> Div {
		let f = stage.s * stage.sf;
		let w = (DESIGN_WIDTH * f).round();
		let top = (PAD_TOP * f).round();
		let h = (DESIGN_HEIGHT * f).round() - top;
		let line = (PAD_LINE * f).round().max(1.);
		// five equal key columns, each followed by a line (the last one
		// off screen)
		let xs: Vec<f32> = (0..6)
			.map(|i| (i as f32 * (w + line) / 5.).round())
			.collect();
		let units: f32 = PAD_ROWS.iter().sum();
		let mut ys = vec![line];
		let mut acc = 0.;
		for r in PAD_ROWS {
			acc += r;
			ys.push(line + (acc * h / units).round());
		}
		let mid = ((w + line) / 2.).round();
		let dev = |v: f32| px(v / stage.sf);
		let place = |d: Stateful<Div>, x0: f32, x1: f32, y0: f32, y1: f32| {
			d.absolute()
				.left(dev(x0))
				.top(dev(y0))
				.w(dev(x1 - x0))
				.h(dev(y1 - y0))
		};
		// a key over columns c0..=c1 and rows r0..=r1
		let cell =
			|d: Stateful<Div>, c0: usize, c1: usize, r0: usize, r1: usize| {
				place(
					d,
					xs[c0],
					(xs[c1 + 1] - line).min(w),
					ys[r0],
					ys[r1 + 1] - line,
				)
			};

		let modifier = self.modifier;
		let locked = self.switching.is_some();
		let dim: Hsla = rgba_hsla(0x13301c40);
		let key = |id: SharedString, bg: u32, press: Option<u32>| {
			div()
				.id(id)
				.flex()
				.flex_col()
				.items_center()
				.justify_center()
				.bg(rgb(bg))
				.text_color(rgb(INK))
				.when(locked, |d| d.opacity(0.7))
				.when_some(press, |d, p| d.active(move |s| s.bg(rgb(p))))
		};
		let small = |s: String| caps(&s, 22., 800., 0.1).opacity(0.5).mt(u(6.));
		let mut pad = div()
			.absolute()
			.left_0()
			.top(dev(top))
			.w(dev(w))
			.h(dev(h))
			.bg(rgb(INK));

		let num_bg = match modifier {
			Some(2) => 0xfbe9a8,
			Some(3) => GREEN_TINT,
			_ => CARD,
		};
		for v in 1..=20u8 {
			let r = (v as usize - 1) / 4;
			let c = (v as usize - 1) % 4;
			let label = match modifier {
				Some(2) => Some(format!("D{v}")),
				Some(3) => Some(format!("T{v}")),
				_ => None,
			};
			pad = pad.child(cell(
				key(
					format!("key-{v}").into(),
					num_bg,
					modifier.is_none().then_some(PAPER_2),
				)
				.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
					this.throw(v, cx)
				}))
				.child(num(v.to_string(), 76., 800.))
				.children(label.map(small)),
				c,
				c,
				r,
				r,
			));
		}

		let can_undo = b.can_undo;
		pad = pad.child(cell(
			key("undo".into(), PAPER_2, Some(0xddd0ad))
				.when(can_undo, |d| {
					d.on_click(
						cx.listener(|this, _: &ClickEvent, _, cx| {
							this.undo(cx)
						}),
					)
				})
				.when(!can_undo, |d| d.text_color(dim))
				.child(
					svg().path("icons/undo.svg").size(u(80.)).text_color(
						if can_undo { rgb(INK).into() } else { dim },
					),
				)
				.child(
					caps("Rückgängig", 22., 800., 0.1).opacity(0.5).mt(u(12.)),
				),
			4,
			4,
			0,
			1,
		));
		let side = |v: u8, row: usize, enabled: bool, sub: Option<&str>| {
			cell(
				key(format!("key-{v}").into(), PAPER_2, Some(0xddd0ad))
					.when(enabled, |d| {
						d.on_click(cx.listener(
							move |this, _: &ClickEvent, _, cx| {
								this.throw(v, cx)
							},
						))
					})
					.when(!enabled, |d| d.text_color(dim))
					.child(num(v.to_string(), 76., 800.))
					.children(sub.map(|s| small(s.to_string()))),
				4,
				4,
				row,
				row,
			)
		};
		pad = pad
			.child(side(0, 2, true, None))
			.child(side(
				25,
				3,
				modifier != Some(3),
				(modifier == Some(2)).then_some("= Bull"),
			))
			.child(side(50, 4, modifier != Some(3), None));

		let bottom = ys[6] - line;
		let toggle = |mult: u8, label: &str, on: bool| {
			let (bg, fg) = match (mult, on) {
				(2, true) => (YELLOW, INK),
				(3, true) => (INK_2, YELLOW),
				_ => (PAPER_2, INK),
			};
			key(format!("mod-{mult}").into(), bg, None)
				.text_color(rgb(fg))
				.when(mult == 3 && on, |d| {
					d.shadow(vec![ring(6., 0xf6c42aff, true)])
				})
				.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
					this.toggle_modifier(mult, cx)
				}))
				.child(caps(label, 56., 900., 0.04))
		};
		pad.child(place(
			toggle(2, "Double", modifier == Some(2)),
			0.,
			mid - line,
			ys[5],
			bottom,
		))
		.child(place(
			toggle(3, "Triple", modifier == Some(3)),
			mid,
			w,
			ys[5],
			bottom,
		))
	}

	/// Big visits and busts: a stamp over the board.
	pub fn burst_view(&mut self, window: &mut Window) -> Option<Div> {
		let (id, text, ton) = {
			let b = self.burst.as_ref()?;
			(b.id, b.text.to_uppercase(), b.ton)
		};
		let style = stamp::Style {
			size: 220.,
			pad_x: 60.,
			pad_y: 20.,
			border: 12.,
			radius: 30.,
			angle: -8.,
			fg: if ton { INK } else { RED },
			bg: if ton { 0xf6c42aff } else { 0xf4ecd6eb },
		};
		let st = self.stamp(&text, &style, window);
		let (cx_, cy_) = (640., 420.);
		Some(
			div().absolute().top_0().left_0().size_full().child(
				img(st.image.clone())
					.absolute()
					.object_fit(ObjectFit::Fill)
					.with_animation(
						("burst", id as usize),
						Animation::new(crate::app::BURST),
						move |el, t| {
							let (scale, alpha) = stamp::burst_curve(t);
							let (w, h) = (st.w * scale, st.h * scale);
							el.left(u(cx_ - w / 2.))
								.top(u(cy_ - h / 2.))
								.w(u(w))
								.h(u(h))
								.opacity(alpha)
						},
					),
			),
		)
	}
}
