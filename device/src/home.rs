//! Home: the full poster with the two games as circles (Figma) and the
//! pill to continue a running match.

use gpui::{
	ClickEvent, Context, Div, ObjectFit, StyledImage, div, img, prelude::*,
	rgb, rgba,
};

use crate::app::{Device, sync_view};
use crate::model;
use crate::theme::*;

impl Device {
	pub fn home(&self, cx: &mut Context<Self>) -> Div {
		let circle = |mode: u32, sub: &str, left: f32| {
			div()
				.id(("mode", mode as usize))
				.absolute()
				.top(u(1257.))
				.left(u(left))
				.size(u(312.))
				.rounded_full()
				.bg(rgb(CARD))
				.flex()
				.flex_col()
				.items_center()
				.justify_center()
				.shadow(vec![drop_shadow(18., 40., 0x0000004d)])
				.active(|s| s.bg(rgb(PAPER_2)))
				.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
					this.choose_mode(mode, cx)
				}))
				.child(num(mode.to_string(), 150., 900.).line_height(u(142.)))
				.child(caps(sub, 26., 800., 0.12).mt(u(6.)))
		};

		div()
			.relative()
			.child(
				img("poster.jpg")
					.absolute()
					.top_0()
					.left_0()
					.size_full()
					.object_fit(ObjectFit::Cover),
			)
			.child(circle(501, "S-IN D-OUT", 268.))
			.child(circle(301, "S-IN S-OUT", 700.))
			.children(self.resume_pill(cx))
			.child(
				div()
					.absolute()
					.top(u(40.))
					.right(u(40.))
					.px(u(24.))
					.py(u(14.))
					.rounded_full()
					.bg(rgba(0xfffaead9))
					.child(sync_view(self.sync)),
			)
	}

	/// "Leg n läuft … Weiter" while a match is running.
	fn resume_pill(&self, cx: &mut Context<Self>) -> Option<Div> {
		let m = self.current.as_ref()?;
		let game = m.game();
		let n = m.players.len();
		let b = model::board(&game, false);
		// up to three players by name, more as a count, so the pill stays
		// short
		let sub = if n <= 3 {
			(0..n)
				.map(|i| format!("{} {}", self.player(i).0, b.rests[i]))
				.collect::<Vec<_>>()
				.join(" · ")
		} else {
			format!("{n} Spieler · {} ist dran", self.player(b.thrower).0)
		};
		let ring_face = |inner: Div, first: bool| {
			div()
				.flex_none()
				.size(u(88.))
				.rounded_full()
				.bg(rgb(INK))
				.p(u(4.))
				.when(!first, |d| d.ml(u(-24.)))
				.child(inner)
		};
		let mut faces = div().flex().flex_none();
		for i in 0..n.min(4) {
			let (name, image) = self.player(i);
			faces = faces.child(ring_face(face(image, name, 80., 34.), i == 0));
		}
		if n > 4 {
			faces = faces.child(ring_face(
				div()
					.size_full()
					.rounded_full()
					.bg(rgb(PAPER))
					.text_color(rgb(INK))
					.flex()
					.items_center()
					.justify_center()
					.child(text(format!("+{}", n - 4), 30., 800.)),
				false,
			));
		}

		Some(
			div()
				.absolute()
				.top(u(1668.))
				.left_0()
				.right_0()
				.flex()
				.justify_center()
				.child(
					div()
						.id("resume")
						.flex()
						.items_center()
						.gap(u(24.))
						.h(u(120.))
						.max_w(u(1120.))
						.pl(u(16.))
						.pr(u(20.))
						.rounded_full()
						.bg(rgb(INK))
						.text_color(rgb(PAPER))
						.shadow(vec![drop_shadow(14., 34., 0x00000059)])
						.active(|s| s.bg(rgb(INK_2)))
						.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
							this.resume(cx)
						}))
						.child(faces)
						.child(
							div()
								.flex()
								.items_baseline()
								.min_w_0()
								.overflow_hidden()
								.whitespace_nowrap()
								.text_size(u(32.))
								.font_weight(weight(700.))
								.child(
									div()
										.flex_none()
										.child(format!("Leg {} läuft", b.leg)),
								)
								.child(
									div()
										.min_w_0()
										.ml(u(12.))
										.font_weight(weight(500.))
										.opacity(0.7)
										.truncate()
										.child(sub),
								),
						)
						.child(
							div()
								.flex_none()
								.ml(u(20.))
								.px(u(34.))
								.py(u(18.))
								.rounded_full()
								.bg(rgb(YELLOW))
								.text_color(rgb(INK))
								.child(text("Weiter", 28., 800.)),
						),
				),
		)
	}
}
