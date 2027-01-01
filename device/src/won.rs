//! Leg won: the winner in a burst with the LEG n! sticker, how the leg
//! went, the table. Turned, the winner is on the left and the rest on the
//! right.

use gpui::{
	Animation, AnimationExt, ClickEvent, Context, Div, ObjectFit, StyledImage,
	Window, div, img, prelude::*, relative, rgb,
};

use crate::app::Device;
use crate::comic::{Letters, Sticker};
use crate::model::{self, Row};
use crate::theme::*;
use crate::ui::{Btn, btn};

/// The table of the leg won screen and the leave panel: legs, the match
/// average, the highest visit, the visits of 100 and more and the checkout
/// rate. `paper` for the panel: ink on paper, the numbers in the comic font.
pub fn table(
	rows: &[Row],
	names: &[String],
	size: f32,
	pad: f32,
	paper: bool,
) -> Div {
	let lead = rows.iter().map(|r| r.legs).max().unwrap_or(0);
	// parts of the width, the name gets the rest
	let widths = [0.11, 0.18, 0.13, 0.13, 0.15];
	let cell = |w: f32| div().flex_none().w(relative(w)).flex().justify_end();
	let line = |first: bool| {
		div()
			.flex()
			.items_center()
			.py(u(pad))
			.px(u(8.))
			.when(!first, |d| {
				d.border_t(u(3.)).border_color(rgba_hsla(if paper {
					0x16161626
				} else {
					0xfffaf033
				}))
			})
	};
	let head_color = if paper {
		rgb(RED).into()
	} else {
		rgba_hsla(0xfffaf0b3)
	};
	let head = ["Legs", "Ø Game", "Best", "100+", "Out"];
	let mut t =
		div()
			.w_full()
			.flex()
			.flex_col()
			.when(paper, |d| d.border_t(u(5.)).border_color(rgb(INK)))
			.child(head.iter().zip(widths).fold(
				line(true).text_color(head_color).child(
					div().flex_1().child(caps("Player", 26., 900., 0.14)),
				),
				|d, (h, w)| d.child(cell(w).child(caps(h, 26., 900., 0.14))),
			));
	for r in rows {
		let values = [
			r.legs.to_string(),
			avg(r.average),
			r.high.to_string(),
			r.tons.to_string(),
			percent(r.checkout),
		];
		let mut l = line(false).text_size(u(size)).font_weight(weight(900.));
		l = l.child(
			div()
				.flex_1()
				.min_w_0()
				.truncate()
				.child(names[r.player].clone()),
		);
		for (i, (v, w)) in values.into_iter().zip(widths).enumerate() {
			let leads = i == 0 && lead > 0 && r.legs == lead;
			let color = match (leads, paper) {
				(true, true) => Some(ORANGE),
				(true, false) => Some(YELLOW),
				_ => None,
			};
			l = l.child(
				cell(w).when_some(color, |d, c| d.text_color(rgb(c))).child(
					if paper {
						num(v, size * 1.2)
					} else {
						div().child(v)
					},
				),
			);
		}
		t = t.child(l);
	}
	t
}

impl Device {
	pub fn names(&self) -> Vec<String> {
		self.current
			.as_ref()
			.map(|m| m.players.iter().map(|p| self.name(p)).collect())
			.unwrap_or_default()
	}

	pub fn won_view(
		&mut self,
		window: &mut Window,
		cx: &mut Context<Self>,
	) -> Div {
		let Some(m) = &self.current else {
			return div();
		};
		let game = m.game();
		let Some(w) = model::won(&game) else {
			return div();
		};
		let turned = land();
		let n = m.players.len();
		let many = n > 4;
		let rows = model::table(&game);
		let names = self.names();
		let (name, image) = self.player(w.winner);
		let (name, image) = (name.to_string(), image.cloned());
		let next = names[w.next].clone();
		let (dw, dh) = design();

		let face_size = match (turned, many) {
			(_, false) => 420.,
			(false, true) => 260.,
			(true, true) => 300.,
		};
		// the column of the winner: the whole width upright, turned the
		// left part
		let main_w = if turned { 760. } else { dw - 168. };
		let bg = self.dots_area(dw, dh, GREEN, DOTS, window);
		let (bw, bh) = if many && !turned {
			(700., 530.)
		} else {
			(1000., 760.)
		};
		let burst = self.burst_art(bw, bh, -6., window);
		let stamp = self.letters(
			&format!("LEG {}!", w.leg),
			&Letters::shout(if many { 90. } else { 120. }, INK, 0., 10.)
				.turned(-10.)
				.on(Sticker {
					bg: YELLOW,
					border: 8.,
					pad_x: 34.,
					pad_y: 9.,
					radius: 0.,
				}),
			window,
		);
		let title_text =
			format!("{} CHECKS OUT {}", name.to_uppercase(), w.finish);
		let mut title_size = match (turned, many) {
			(true, _) => 88.,
			(false, true) => 96.,
			(false, false) => 130.,
		};
		let mut title = self.letters(
			&title_text,
			&Letters::shout(title_size, CARD, 6., 9.),
			window,
		);
		// a long name: smaller, it stays on one line
		if title.w > main_w {
			title_size *= main_w / title.w;
			title = self.letters(
				&title_text,
				&Letters::shout(title_size, CARD, 6., 9.),
				window,
			);
		}

		// the winner, the burst behind, the sticker on the portrait's edge:
		// (scx, scy) is where its left edge and middle are
		let face_top = 0.;
		let (scx, scy) = (
			main_w / 2. + if turned { 130. } else { 150. },
			face_top + face_size * 0.6 + stamp.h / 2.,
		);
		let main = div()
			.relative()
			.flex_none()
			.w(u(main_w))
			.flex()
			.flex_col()
			.items_center()
			.child(
				burst
					.view()
					.absolute()
					.left(u((main_w - burst.w) / 2.))
					.top(u(face_top + face_size / 2. + 50. - burst.h / 2.)),
			)
			.child(
				face(image.as_ref(), &name, face_size, 10.)
					.shadow(vec![hard(14.)]),
			)
			.child(title.view().mt(u(match (turned, many) {
				(true, _) => 80.,
				(false, true) => 50.,
				(false, false) => 90.,
			})))
			.child(
				text(format!("with {}", w.darts.join(" · ")), 40., 700.)
					.mt(u(16.))
					.opacity(0.8),
			)
			.child(
				img(stamp.image.clone())
					.absolute()
					.object_fit(ObjectFit::Fill)
					.with_animation(
						("won-stamp", self.won_id as usize),
						Animation::new(std::time::Duration::from_millis(550)),
						move |el, t| {
							let (k, alpha) = crate::comic::won_curve(t);
							let (w, h) = (stamp.w * k, stamp.h * k);
							el.left(u(scx + stamp.w / 2. - w / 2.))
								.top(u(scy - h / 2.))
								.w(u(w))
								.h(u(h))
								.opacity(alpha)
						},
					),
			);

		let fact = |v: String, l: &str, first: bool| {
			div()
				.flex_1()
				.flex()
				.flex_col()
				.items_center()
				.py(u(if many { 20. } else { 28. }))
				.px(u(10.))
				.when(!first, |d| d.border_l(u(5.)).border_color(rgb(INK)))
				.child(
					num(v, if many || turned { 80. } else { 96. })
						.text_color(rgb(INK)),
				)
				.child(
					caps(l, if turned { 24. } else { 28. }, 900., 0.12)
						.text_color(rgb(RED)),
				)
		};
		let facts = div()
			.w_full()
			.flex()
			.rounded(u(30.))
			.overflow_hidden()
			.bg(rgb(CARD))
			.border(u(6.))
			.border_color(rgb(INK))
			.shadow(vec![hard(8.)])
			.child(fact(w.leg_darts.to_string(), "Darts", true))
			.child(fact(avg(w.leg_average), "Ø Leg", false))
			.child(fact(w.leg_high.to_string(), "Best visit", false))
			.child(fact(percent(w.leg_checkout), "Checkout", false));
		let table = (n > 1).then(|| {
			div()
				.w_full()
				.mt(u(if many { 30. } else { 46. }))
				.child(table(
					&rows,
					&names,
					if many { 30. } else { 38. },
					if many { 12. } else { 18. },
					false,
				))
		});
		let actions =
			div()
				.w_full()
				.flex()
				.flex_col()
				.gap(u(30.))
				.child(
					btn(
						"next-leg",
						format!("Next leg · {next} starts"),
						Btn::Primary,
						170.,
						50.,
					)
					.on_click(cx.listener(
						|this, _: &ClickEvent, _, cx| this.next_leg(cx),
					)),
				)
				.child(
					div()
						.flex()
						.gap(u(30.))
						.child(
							btn("won-undo", "Undo", Btn::Plain, 120., 34.)
								.flex_1()
								.on_click(cx.listener(
									|this, _: &ClickEvent, _, cx| this.undo(cx),
								)),
						)
						.child(
							btn("won-quit", "End game", Btn::Plain, 120., 34.)
								.flex_1()
								.on_click(cx.listener(
									|this, _: &ClickEvent, _, cx| {
										this.end_match(cx)
									},
								)),
						),
				);

		let screen = div().relative().text_color(rgb(CARD)).child(bg);
		if turned {
			screen.child(
				div()
					.absolute()
					.top_0()
					.left_0()
					.size_full()
					.flex()
					.items_center()
					.gap(u(80.))
					.pt(u(60.))
					.pb(u(60.))
					.pl(u(80.))
					.pr(u(88.))
					.child(main)
					.child(
						div()
							.flex_1()
							.flex()
							.flex_col()
							.justify_center()
							.child(facts)
							.children(table)
							.child(actions.mt(u(60.))),
					),
			)
		} else {
			screen.child(
				div()
					.absolute()
					.top_0()
					.left_0()
					.size_full()
					.flex()
					.flex_col()
					.items_center()
					.pt(u(if many { 90. } else { 140. }))
					.pl(u(80.))
					.pr(u(88.))
					.pb(u(88.))
					.child(main)
					.child(facts.mt(u(if many { 40. } else { 60. })))
					.children(table)
					.child(actions.mt_auto()),
			)
		}
	}
}
