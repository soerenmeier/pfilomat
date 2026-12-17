//! Leg won: the portrait with the stamp, how the leg went, the table.

use gpui::{
	Animation, AnimationExt, ClickEvent, Context, Div, ObjectFit, Window, div,
	img, prelude::*, rgb,
};

use crate::app::Device;
use crate::model::{self, Row};
use crate::stamp;
use crate::theme::*;
use crate::ui::{Btn, btn};

/// The table of the leg won screen and the leave sheet: legs, the match
/// average, the highest visit and the visits of 100 and more.
pub fn table(rows: &[Row], names: &[String], size: f32, pad: f32) -> Div {
	let lead = rows.iter().map(|r| r.legs).max().unwrap_or(0);
	let widths = [150., 242., 288., 158.];
	let cell = |w: f32| div().flex_none().w(u(w)).flex().justify_end();
	let line = |first: bool| {
		div()
			.flex()
			.items_center()
			.py(u(pad))
			.px(u(8.))
			.when(!first, |d| {
				d.border_t(u(2.)).border_color(rgba_hsla(0xf4ecd61f))
			})
	};
	let head = ["Legs", "Ø Spiel", "Höchste", "100+"];
	let mut t = div().w_full().flex().flex_col().child(
		head.iter().zip(widths).fold(
			line(true)
				.opacity(0.55)
				.child(div().flex_1().child(caps("Spieler", 22., 700., 0.15))),
			|d, (h, w)| d.child(cell(w).child(caps(h, 22., 700., 0.15))),
		),
	);
	for r in rows {
		let values = [
			r.legs.to_string(),
			avg(r.average),
			r.high.to_string(),
			r.tons.to_string(),
		];
		let mut l = line(false).text_size(u(size)).font_weight(weight(700.));
		l = l.child(
			div()
				.flex_1()
				.min_w_0()
				.truncate()
				.child(names[r.player].clone()),
		);
		for (i, (v, w)) in values.into_iter().zip(widths).enumerate() {
			let yellow = i == 0 && lead > 0 && r.legs == lead;
			l = l.child(
				cell(w).when(yellow, |d| d.text_color(rgb(YELLOW))).child(v),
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
		let n = m.players.len();
		let many = n > 4;
		let rows = model::table(&game);
		let names = self.names();
		let (name, image) = self.player(w.winner);
		let name = name.to_string();
		let image = image.cloned();
		let next = names[w.next].clone();

		let face_size = if many { 260. } else { 420. };
		let st = stamp::Style {
			size: if many { 76. } else { 100. },
			pad_x: 34.,
			pad_y: 8.,
			border: 10.,
			radius: 24.,
			angle: -10.,
			fg: INK,
			bg: 0xf6c42aff,
		};
		let text_ = format!("LEG {}!", w.leg);
		let stp = self.stamp(&text_, &st, window);
		// the unrotated box starts at 50% + margin, it turns around its
		// centre
		let (left, top) = if many { (700., 290.) } else { (750., 470.) };
		let box_w = {
			let a = st.angle.to_radians();
			let (s, c) = (a.sin().abs(), a.cos().abs());
			// back from the rotated size to the box
			let bh = st.size + 2. * (st.pad_y + st.border);
			(stp.w - bh * s) / c
		};
		let bh = st.size + 2. * (st.pad_y + st.border);
		let (cxp, cyp) = (left + box_w / 2., top + bh / 2.);

		let fact = |v: String, l: &str, first: bool| {
			div()
				.flex_1()
				.flex()
				.flex_col()
				.items_center()
				.py(u(if many { 24. } else { 36. }))
				.px(u(10.))
				.when(!first, |d| {
					d.border_l(u(3.)).border_color(rgba_hsla(PAPER_LINE))
				})
				.child(
					num(v, if many { 84. } else { 110. }, 800.)
						.text_color(rgb(YELLOW)),
				)
				.child(caps(l, 24., 700., 0.15).opacity(0.6).mt(u(10.)))
		};

		div()
			.relative()
			.bg(rgb(INK))
			.text_color(rgb(PAPER))
			.flex()
			.flex_col()
			.items_center()
			.pt(u(if many { 90. } else { 140. }))
			.px(u(80.))
			.pb(u(80.))
			.child(
				div()
					.flex_none()
					.rounded_full()
					.shadow(vec![ring(16., 0xf6c42aff, false)])
					.child(face(image.as_ref(), &name, face_size, 180.)),
			)
			.child(
				text(
					format!("{name} checkt {}", w.finish),
					if many { 76. } else { 92. },
					900.,
				)
				.mt(u(if many { 50. } else { 90. }))
				.text_center()
				.line_height(relative_lh(if many {
					76.
				} else {
					92.
				})),
			)
			.child(
				text(format!("mit {}", w.darts.join(" · ")), 34., 400.)
					.mt(u(18.))
					.opacity(0.65),
			)
			.child(
				div()
					.mt(u(if many { 40. } else { 70. }))
					.w_full()
					.flex()
					.border_t(u(3.))
					.border_b(u(3.))
					.border_color(rgba_hsla(PAPER_LINE))
					.child(fact(w.leg_darts.to_string(), "Darts", true))
					.child(fact(avg(w.leg_average), "Ø im Leg", false))
					.child(fact(w.leg_high.to_string(), "Höchste", false)),
			)
			.when(n > 1, |d| {
				d.child(
					div().w_full().mt(u(if many { 30. } else { 50. })).child(
						table(
							&rows,
							&names,
							if many { 30. } else { 34. },
							if many { 12. } else { 18. },
						),
					),
				)
			})
			.child(
				div()
					.mt_auto()
					.w_full()
					.flex()
					.flex_col()
					.gap(u(22.))
					.child(
						btn(
							"next-leg",
							format!("Nächstes Leg · {next} beginnt"),
							Btn::Primary,
							170.,
							48.,
						)
						.on_click(cx.listener(
							|this, _: &ClickEvent, _, cx| this.next_leg(cx),
						)),
					)
					.child(
						div()
							.flex()
							.gap(u(22.))
							.child(
								btn(
									"won-undo",
									"Rückgängig",
									Btn::Outline,
									120.,
									34.,
								)
								.flex_1()
								.on_click(
									cx.listener(
										|this, _: &ClickEvent, _, cx| {
											this.undo(cx)
										},
									),
								),
							)
							.child(
								btn(
									"won-quit",
									"Spiel beenden",
									Btn::Outline,
									120.,
									34.,
								)
								.flex_1()
								.on_click(
									cx.listener(
										|this, _: &ClickEvent, _, cx| {
											this.end_match(cx)
										},
									),
								),
							),
					),
			)
			.child(
				img(stp.image.clone())
					.absolute()
					.object_fit(ObjectFit::Fill)
					.with_animation(
						("won-stamp", self.won_id as usize),
						Animation::new(std::time::Duration::from_millis(550)),
						move |el, t| {
							let (k, alpha) = stamp::won_curve(t);
							let (w, h) = (stp.w * k, stp.h * k);
							el.left(u(cxp - w / 2.))
								.top(u(cyp - h / 2.))
								.w(u(w))
								.h(u(h))
								.opacity(alpha)
						},
					),
			)
	}
}

/// line-height 1.05 of a size
fn relative_lh(size: f32) -> gpui::Pixels {
	u(size * 1.05)
}
