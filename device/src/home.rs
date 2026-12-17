//! Home: the pop-art poster with the two games as comic badges and the
//! pill to continue a running match. Turned, the poster is a landscape
//! print with the title and the games beside it.

use gpui::{
	ClickEvent, Context, Div, ObjectFit, StyledImage, Window, div, img,
	prelude::*, rgb,
};

use crate::app::{Device, sync_view};
use crate::comic::Letters;
use crate::model;
use crate::theme::*;

impl Device {
	pub fn home(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
		let turned = land();
		let (top, lefts) = if turned {
			(470., [1110., 1500.])
		} else {
			(1257., [268., 700.])
		};
		let mut home = div().relative().child(
			img(if turned {
				"poster-land.jpg"
			} else {
				"poster.jpg"
			})
			.absolute()
			.top_0()
			.left_0()
			.size_full()
			.object_fit(ObjectFit::Cover),
		);
		if turned {
			let title = self.letters(
				"PFILOMAT",
				&Letters::shout(210., YELLOW, 8., 12.).turned(-4.),
				window,
			);
			home = home.child(
				div()
					.absolute()
					.top(u(120.))
					.left(u(1080.))
					.w(u(760.))
					.flex()
					.justify_center()
					.child(title.view()),
			);
		}
		for (i, (mode, sub, bg, angle)) in [
			(501, "S-IN D-OUT", YELLOW, -6.),
			(301, "S-IN S-OUT", CARD, 5.),
		]
		.into_iter()
		.enumerate()
		{
			let badge = self.badge(&mode.to_string(), sub, bg, angle, window);
			home = home.child(
				div()
					.id(("mode", mode as usize))
					.absolute()
					.top(u(top))
					.left(u(lefts[i]))
					.rounded_full()
					.on_click(cx.listener(
						move |this, _: &ClickEvent, _, cx| {
							this.choose_mode(mode, cx)
						},
					))
					.child(badge.view()),
			);
		}
		home.children(self.resume_pill(cx)).child(
			div()
				.absolute()
				.top(u(40.))
				.right(u(40.))
				.px(u(22.))
				.py(u(12.))
				.rounded_full()
				.bg(rgb(CARD))
				.border(u(4.))
				.border_color(rgb(INK))
				.child(sync_view(self.sync, true).text_color(rgb(INK))),
		)
	}

	/// "Leg n running … Continue" while a match is running.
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
			format!("{n} players · {} to throw", self.player(b.thrower).0)
		};
		let mut faces = div().flex().flex_none();
		for i in 0..n.min(4) {
			let (name, image) = self.player(i);
			faces = faces.child(
				face(image, name, 88., 4.).when(i > 0, |d| d.ml(u(-24.))),
			);
		}
		if n > 4 {
			faces = faces.child(
				div()
					.flex_none()
					.size(u(88.))
					.ml(u(-24.))
					.rounded_full()
					.bg(rgb(YELLOW))
					.border(u(4.))
					.border_color(rgb(INK))
					.flex()
					.items_center()
					.justify_center()
					.child(text(format!("+{}", n - 4), 30., 900.)),
			);
		}

		let (left, width) = if land() { (1030., 860.) } else { (60., 1160.) };
		Some(
			div()
				.absolute()
				.top(u(if land() { 950. } else { 1668. }))
				.left(u(left))
				.w(u(width))
				.flex()
				.justify_center()
				.child(
					div()
						.id("resume")
						.flex()
						.items_center()
						.gap(u(24.))
						.h(u(124.))
						.max_w(u(width))
						.pl(u(12.))
						.pr(u(14.))
						.rounded_full()
						.bg(rgb(CARD))
						.border(u(5.))
						.border_color(rgb(INK))
						.shadow(vec![hard(8.)])
						.active(|s| s.shadow(vec![hard(2.)]))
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
								.text_size(u(38.))
								.font_weight(weight(800.))
								.child(
									div().flex_none().child(format!(
										"Leg {} running",
										b.leg
									)),
								)
								.child(
									div()
										.min_w_0()
										.ml(u(12.))
										.text_size(u(32.))
										.font_weight(weight(600.))
										.text_color(rgba_hsla(INK_SOFT))
										.truncate()
										.child(sub),
								),
						)
						.child(
							div()
								.flex_none()
								.ml(u(20.))
								.px(u(34.))
								.py(u(12.))
								.rounded_full()
								.bg(rgb(YELLOW))
								.border(u(4.))
								.border_color(rgb(INK))
								.child(comic("CONTINUE", 40.)),
						),
				),
		)
	}
}
