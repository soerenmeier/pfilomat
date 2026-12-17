//! The game: the thrower on a halftone card with the rest on a burst,
//! the next players, the keypad. Upright the keypad takes the lower part,
//! turned the right part.

use gpui::{
	Animation, AnimationExt, ClickEvent, Context, Div, Hsla, ObjectFit,
	SharedString, Stateful, StyledImage, Window, div, img, linear, prelude::*,
	px, relative, rgb, svg,
};

use crate::app::{Device, SWITCH, Stage, sync_view};
use crate::comic::{Letters, Sticker};
use crate::model::{self, Board};
use crate::theme::*;
use crate::ui::round_button;

/// the gaps between the keys
const PAD_LINE: f32 = 14.;
/// around the keys
const PAD_MARGIN: f32 = 20.;
/// five rows of numbers, the Double | Triple row a bit higher
const PAD_ROWS: [f32; 6] = [1., 1., 1., 1., 1., 1.08];
/// where the keypad starts: upright below the board, turned right of it
const PAD_PORTRAIT: (f32, f32) = (0., 706.);
const PAD_LANDSCAPE: (f32, f32) = (880., 0.);
/// the dots on green
const DOTS: f32 = 0.31;
/// the dots on a yellow or orange key
const KEY_DOTS: f32 = 0.1;

/// The thrower's card in design px and how big the rest is on it.
struct Card {
	w: f32,
	h: f32,
	/// the burst's box: from `left` to the card's right edge + `right`
	left: f32,
	right: f32,
	top: f32,
	burst_h: f32,
	rest: f32,
}

impl Device {
	pub fn game(
		&mut self,
		stage: Stage,
		window: &Window,
		cx: &mut Context<Self>,
	) -> Div {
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
				"DOUBLE-OUT"
			} else {
				"SINGLE-OUT"
			}
		);
		let turned = land();
		let tag = self.letters(
			&tag,
			&Letters::shout(if turned { 34. } else { 46. }, INK, 0., 5.)
				.turned(-2.)
				.on(Sticker {
					bg: YELLOW,
					border: 4.,
					pad_x: if turned { 16. } else { 22. },
					pad_y: if turned { 4. } else { 6. },
					radius: 0.,
				}),
			window,
		);

		let quiet = matches!(
			self.sync,
			crate::net::SyncState::Saved | crate::net::SyncState::Saving
		);
		let header = div()
			.h(u(150.))
			.when(turned, |d| d.w(u(880.)))
			.pt(u(16.))
			.px(u(40.))
			.flex()
			.items_center()
			.gap(u(if turned { 24. } else { 30. }))
			.child(round_button("leave", "home", 92., 44.).on_click(
				cx.listener(|this, _: &ClickEvent, _, cx| this.open_leave(cx)),
			))
			.child(
				div()
					.flex()
					.flex_none()
					.items_baseline()
					.gap(u(11.))
					.whitespace_nowrap()
					.text_size(u(if turned { 44. } else { 54. }))
					.font_weight(weight(900.))
					.child(format!("Leg {}", b.leg))
					.child(
						div()
							.font_weight(weight(700.))
							.text_color(rgba_hsla(INK_SOFT))
							.child(format!("· Round {}", b.round)),
					),
			)
			.child(div().ml_auto().child(
				// turned there is room for the dot only, the text when
				// it matters
				sync_view(self.sync, !(turned && quiet)),
			))
			.child(tag.view());

		let board = self.board_view(&b, switching, window);
		let pad = self.pad(&b, stage, window, cx);
		div().relative().child(header).child(board).child(pad)
	}

	fn card(&self, n: usize) -> Card {
		if land() {
			return Card {
				w: 800.,
				h: 540.,
				left: 270.,
				right: 0.,
				top: 6.,
				burst_h: 350.,
				rest: 240.,
			};
		}
		let w = match n {
			1 => 1192.,
			2 => 1192. - 330. - 24.,
			_ => 1192. - 420. - 24.,
		};
		if n > 2 {
			Card {
				w,
				h: 530.,
				left: 230.,
				right: -10.,
				top: 0.,
				burst_h: 380.,
				rest: 210.,
			}
		} else {
			Card {
				w,
				h: 530.,
				left: 270.,
				right: 0.,
				top: 6.,
				burst_h: 350.,
				rest: 240.,
			}
		}
	}

	fn board_view(
		&mut self,
		b: &Board,
		switching: bool,
		window: &Window,
	) -> Div {
		let n = b.rests.len();
		let card = self.card(n);
		let thrower = self.thrower(b, &card, switching, window);
		let board = div()
			.absolute()
			.top(u(150.))
			.left(u(40.))
			.flex()
			.gap(u(24.));
		if land() {
			let mut board =
				board.w(u(800.)).h(u(1038.)).flex_col().child(thrower);
			if n > 1 {
				board = board.child(self.waiting(b, switching).flex_1());
			}
			return board;
		}
		let side = if n == 2 { 330. } else { 420. };
		let mut board = board.right(u(48.)).h(u(530.)).child(thrower);
		if n > 1 {
			board = board.child(self.waiting(b, switching).w(u(side)));
		}
		board
	}

	fn thrower(
		&mut self,
		b: &Board,
		card: &Card,
		switching: bool,
		window: &Window,
	) -> Div {
		const BORDER: f32 = 6.;
		const RADIUS: f32 = 36.;
		let (name, image) = self.player(b.thrower);
		let (name, image) = (name.to_string(), image.cloned());
		let card_a = |a: u32| rgba_hsla((CARD << 8) | a);
		let inner_w = card.w - 2. * BORDER;
		let inner_h = card.h - 2. * BORDER;
		let dots =
			self.dots(inner_w, inner_h, RADIUS - BORDER, GREEN, DOTS, window);

		// the rest on a burst, `contain` in its box
		let box_w = inner_w - card.left + card.right;
		let k = (box_w / 1000.).min(card.burst_h / 760.);
		let burst = self.burst_art(1000. * k, 760. * k, 0., window);
		let rest = self.letters(
			&b.rest.to_string(),
			&Letters::number(
				card.rest,
				if b.bust { RED } else { CARD },
				8.,
				10.,
			),
			window,
		);

		let mut throws = div()
			.absolute()
			.left(u(28.))
			.right(u(28.))
			.bottom(u(28.))
			.flex()
			.gap(u(18.));
		for t in 0..3usize {
			let slot = div()
				.flex_1()
				.h(u(124.))
				.rounded(u(20.))
				.flex()
				.flex_col()
				.items_center()
				.justify_center();
			let route =
				t.checked_sub(b.darts.len()).and_then(|i| b.route.get(i));
			throws = throws.child(match (b.darts.get(t), route) {
				(Some(d), _) => {
					let bust = b.bust && t + 1 == b.darts.len();
					slot.bg(rgb(if bust { RED } else { CARD }))
						.text_color(rgb(if bust { CARD } else { INK }))
						.border(u(5.))
						.border_color(rgb(INK))
						.shadow(vec![hard(5.)])
						.child(num(d.label(), 80.))
				}
				(None, Some(r)) => slot
					.border(u(4.))
					.border_dashed()
					.border_color(rgb(YELLOW))
					.text_color(rgb(YELLOW))
					.child(num(r.label(), 80.))
					.child(caps("Checkout", 24., 800., 0.12)),
				(None, None) => slot
					.border(u(4.))
					.border_dashed()
					.border_color(card_a(0x59))
					.text_color(card_a(0x59))
					.child(num((t + 1).to_string(), 80.)),
			});
		}
		throws = throws.child(
			div()
				.flex_none()
				.w(u(170.))
				.rounded(u(20.))
				.bg(rgb(INK))
				.text_color(rgb(YELLOW))
				.flex()
				.flex_col()
				.items_center()
				.justify_center()
				.child(num(b.visit_sum.to_string(), 80.))
				.child(
					caps("Visit", 24., 800., 0.12)
						.text_color(card_a(0xb3))
						.mt(u(2.)),
				),
		);

		div()
			.flex_none()
			.w(u(card.w))
			.h(u(card.h))
			.relative()
			.overflow_hidden()
			.rounded(u(RADIUS))
			.bg(rgb(GREEN))
			.border(u(BORDER))
			.border_color(rgb(INK))
			.shadow(vec![hard(8.)])
			.text_color(rgb(CARD))
			.child(dots.view().absolute().top_0().left_0())
			.child(
				div()
					.absolute()
					.top(u(24.))
					.left(u(28.))
					.w(u(250.))
					.flex()
					.flex_col()
					.items_start()
					.gap(u(18.))
					.child(
						div()
							.flex_none()
							.rounded_full()
							.shadow(vec![ring(7., (YELLOW << 8) | 0xff, false)])
							.child(face(image.as_ref(), &name, 130., 5.)),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.max_w_full()
							.child(text(name, 56., 900.).truncate())
							.child(
								div()
									.mt(u(6.))
									.flex()
									.flex_wrap()
									.items_center()
									.gap(u(14.))
									.text_size(u(30.))
									.font_weight(weight(600.))
									.text_color(card_a(0xbf))
									.child(format!(
										"Ø {} · {} darts",
										avg(b.leg_average),
										b.leg_darts
									))
									.child(legs(b.legs_won[b.thrower])),
							),
					),
			)
			.child(
				div()
					.absolute()
					.top(u(card.top))
					.left(u(card.left))
					.w(u(box_w))
					.h(u(card.burst_h))
					.flex()
					.items_center()
					.justify_center()
					.child(burst.view())
					.child(
						div()
							.absolute()
							.top_0()
							.left_0()
							.size_full()
							.flex()
							.items_center()
							.justify_center()
							.pt(u(card.rest * 0.14))
							.child(rest.view()),
					),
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
								.w(u(inner_w))
								.h_full()
								.rounded(u(RADIUS - BORDER))
								.border_b(u(14.))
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

	/// The others below or beside the thrower, in throwing order.
	fn waiting(&self, b: &Board, switching: bool) -> Div {
		let turned = land();
		let n = b.rests.len();
		let others = n - 1;
		// with more than four waiting, the last row sums up the rest
		let rows = if others > 4 { 3 } else { others };
		let player = |k: usize| (b.thrower + k) % n;
		// one waiting upright: a tall card; turned it is a big row
		let tall = n == 2 && !turned;
		let label = |solo: bool| {
			let l = caps("Next up", if solo { 26. } else { 24. }, 900., 0.1)
				.text_color(rgb(RED));
			if solo && tall {
				l
			} else {
				l.absolute()
					.top(u(if turned && n == 2 { 20. } else { 10. }))
					.left(u(if turned { 36. } else { 24. }))
			}
		};
		let card = |first: bool| {
			div()
				.flex_1()
				.min_h_0()
				.relative()
				.rounded(u(30.))
				.bg(rgb(if first && switching { YELLOW } else { CARD }))
				.border(u(5.))
				.border_color(rgb(INK))
				.shadow(vec![hard(6.)])
		};

		let mut col = div().flex_none().flex().flex_col().gap(u(22.));
		for k in 1..=rows {
			let p = player(k);
			let (name, image) = self.player(p);
			let rest = b.rests[p].to_string();
			col = col.child(if tall {
				card(true)
					.flex()
					.flex_col()
					.items_center()
					.pt(u(30.))
					.px(u(24.))
					.pb(u(30.))
					.child(
						div()
							.self_stretch()
							.flex()
							.justify_center()
							.pb(u(20.))
							.border_b(u(4.))
							.border_color(rgb(INK))
							.child(label(true)),
					)
					.child(face(image, name, 150., 5.).mt(u(36.)))
					.child(
						text(name.to_string(), 40., 900.)
							.mt(u(18.))
							.max_w_full()
							.truncate(),
					)
					.child(num(rest, 120.).mt_auto())
					.child(
						div()
							.mt(u(10.))
							.min_h(u(24.))
							.child(legs(b.legs_won[p])),
					)
			} else {
				let (face_size, name_size, rest_size) = match (turned, n) {
					(true, 2) => (170., 56., 150.),
					(true, _) => {
						(90., 40., if others >= 3 { 84. } else { 96. })
					}
					(false, _) => {
						(76., 34., if others >= 3 { 64. } else { 76. })
					}
				};
				let big = turned && n == 2;
				card(k == 1)
					.flex()
					.items_center()
					.gap(u(if big { 30. } else { 16. }))
					.px(u(if turned { 36. } else { 22. }))
					.when(k == 1, |d| {
						d.pt(u(if big { 50. } else { 42. })).child(label(true))
					})
					.child(face(image, name, face_size, 4.))
					.child(
						div()
							.flex()
							.flex_col()
							.min_w_0()
							.child(
								text(name.to_string(), name_size, 900.)
									.whitespace_nowrap()
									.truncate(),
							)
							.when(b.legs_won[p] > 0, |d| {
								d.child(legs(b.legs_won[p]).mt(u(8.)))
							}),
					)
					.child(num(rest, rest_size).ml_auto().flex_none())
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
						.child(face(image, name, 52., 3.))
						.child(num(b.rests[p].to_string(), 50.)),
				);
			}
			col = col.child(rest);
		}
		col
	}

	/// The keypad: 1-20 in four columns, the side column undo / 0 / 25 /
	/// 50, Double | Triple across the bottom. Its edges are whole device
	/// pixels, so every gap between the keys has the same width.
	fn pad(
		&mut self,
		b: &Board,
		stage: Stage,
		window: &Window,
		cx: &mut Context<Self>,
	) -> Div {
		let (dw, dh) = design();
		let at = if land() { PAD_LANDSCAPE } else { PAD_PORTRAIT };
		let f = stage.s * stage.sf;
		let m = (PAD_MARGIN * f).round();
		let left = (at.0 * f).round();
		let top = (at.1 * f).round();
		let pad_w = (dw * f).round() - left;
		let pad_h = (dh * f).round() - top;
		let line = (PAD_LINE * f).round().max(1.);
		// the keys inside the margin, `w` is the right end of the keys
		let w = pad_w - m;
		let h = pad_h - 2. * m;
		// five equal key columns, each followed by a gap (the last one
		// outside)
		let xs: Vec<f32> = (0..6)
			.map(|i| m + (i as f32 * (w - m + line) / 5.).round())
			.collect();
		let units: f32 = PAD_ROWS.iter().sum();
		let mut ys = vec![m];
		let mut acc = 0.;
		for r in PAD_ROWS {
			acc += r;
			ys.push(m + (acc * (h + line) / units).round());
		}
		let mid = m + ((w - m + line) / 2.).round();
		let dev = |v: f32| px(v / stage.sf);
		// device px as design px, for the sizes of the dots
		let design_px = |v: f32| v / f;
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
		// the dots of the pad and of the Double or Triple key when on
		let pad_dots = self.dots_area(
			design_px(pad_w),
			design_px(pad_h),
			GREEN,
			DOTS,
			window,
		);
		let bottom = ys[6] - line;
		let mod_dots = |this: &mut Self, x0: f32, x1: f32, bg: u32| {
			// inside the key's 4 px border, its 18 px corners
			this.dots(
				design_px(x1 - x0) - 8.,
				design_px(bottom - ys[5]) - 8.,
				14.,
				bg,
				KEY_DOTS,
				window,
			)
		};
		let double_dots = mod_dots(self, m, mid - line, YELLOW);
		let triple_dots = mod_dots(self, mid, w, ORANGE);

		let dim: Hsla = rgba_hsla(0x16161640);
		let key = |id: SharedString, bg: u32| {
			div()
				.id(id)
				.flex()
				.flex_col()
				.items_center()
				.justify_center()
				.overflow_hidden()
				.bg(rgb(bg))
				.text_color(rgb(INK))
				.border(u(4.))
				.border_color(rgb(INK))
				.rounded(u(18.))
				.shadow(vec![lift(6.)])
				.when(locked, |d| d.opacity(0.6))
				.active(|s| s.shadow(vec![lift(1.)]))
		};
		let small = |s: String| caps(&s, 27., 900., 0.08).opacity(0.55);
		let mut pad = div()
			.absolute()
			.left(dev(left))
			.top(dev(top))
			.w(dev(pad_w))
			.h(dev(pad_h))
			.child(pad_dots)
			.child(
				// the ink edge towards the board
				div()
					.absolute()
					.top_0()
					.left_0()
					.when(land(), |d| d.h_full().w(u(6.)))
					.when(!land(), |d| d.w_full().h(u(6.)))
					.bg(rgb(INK)),
			);

		let num_bg = match modifier {
			Some(2) => YELLOW_2,
			Some(3) => ORANGE_2,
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
				key(format!("key-{v}").into(), num_bg)
					.on_click(cx.listener(
						move |this, _: &ClickEvent, _, cx| this.throw(v, cx),
					))
					.child(num(v.to_string(), 76.))
					.children(label.map(small)),
				c,
				c,
				r,
				r,
			));
		}

		let can_undo = b.can_undo;
		pad = pad.child(cell(
			key("undo".into(), if can_undo { ORANGE } else { PAPER_2 })
				.when(can_undo, |d| {
					d.on_click(
						cx.listener(|this, _: &ClickEvent, _, cx| {
							this.undo(cx)
						}),
					)
				})
				.when(!can_undo, |d| d.text_color(dim))
				.child(
					svg().path("icons/undo.svg").size(u(84.)).text_color(
						if can_undo { rgb(INK).into() } else { dim },
					),
				)
				.child(caps("Undo", 27., 900., 0.08).opacity(0.8).mt(u(10.))),
			4,
			4,
			0,
			1,
		));
		let side = |v: u8, row: usize, enabled: bool, sub: Option<&str>| {
			cell(
				key(format!("key-{v}").into(), PAPER_2)
					.when(enabled, |d| {
						d.on_click(cx.listener(
							move |this, _: &ClickEvent, _, cx| {
								this.throw(v, cx)
							},
						))
					})
					.when(!enabled, |d| d.text_color(dim))
					.child(num(v.to_string(), 76.))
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

		let toggle = |mult: u8, label: &str, on: bool| {
			let bg = match (mult, on) {
				(2, true) => YELLOW,
				(3, true) => ORANGE,
				_ => PAPER_2,
			};
			let dots = if mult == 2 {
				&double_dots
			} else {
				&triple_dots
			};
			key(format!("mod-{mult}").into(), bg)
				.relative()
				.when(on, |d| {
					d.child(
						img(dots.image.clone())
							.absolute()
							.top_0()
							.left_0()
							.size_full()
							.object_fit(ObjectFit::Fill),
					)
				})
				.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
					this.toggle_modifier(mult, cx)
				}))
				.child(comic(label.to_uppercase(), 84.))
		};
		pad.child(place(
			toggle(2, "Double", modifier == Some(2)),
			m,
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

	/// Big visits and busts: a comic burst over the board.
	pub fn burst_view(&mut self, window: &mut Window) -> Option<Div> {
		let (id, text, ton) = {
			let b = self.burst.as_ref()?;
			(b.id, b.text.to_uppercase(), b.ton)
		};
		const ANGLE: f32 = -8.;
		let shape = self.burst_art(1000., 760., ANGLE, window);
		let (letters, (dx, dy)) = self.burst_letters(
			&text,
			&Letters::shout(260., if ton { CARD } else { RED }, 9., 12.)
				.turned(ANGLE),
			window,
		);
		// over the board, turned a bit smaller and left of the keys
		let (cx_, cy_, k) = if land() {
			(440., 380., 0.85)
		} else {
			(640., 400., 1.)
		};
		// the shape and the letters grow and fade together
		let part = |art: crate::comic::Art,
		            name: &'static str,
		            (ox, oy): (f32, f32)| {
			img(art.image.clone())
				.absolute()
				.object_fit(ObjectFit::Fill)
				.with_animation(
					(name, id as usize),
					Animation::new(crate::app::BURST),
					move |el, t| {
						let (scale, alpha) = crate::comic::burst_curve(t);
						let s = scale * k;
						let (w, h) = (art.w * s, art.h * s);
						el.left(u(cx_ + ox * s - w / 2.))
							.top(u(cy_ + oy * s - h / 2.))
							.w(u(w))
							.h(u(h))
							.opacity(alpha)
					},
				)
		};
		Some(
			div()
				.absolute()
				.top_0()
				.left_0()
				.size_full()
				.child(part(shape, "burst", (0., 0.)))
				.child(part(letters, "burst-letters", (dx, dy))),
		)
	}
}
