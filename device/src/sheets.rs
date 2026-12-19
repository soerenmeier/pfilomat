//! The panels over a screen (leaving a game, a new guest) with a small
//! text field for the hardware keyboard, and the connect screen with its
//! number pad for the setup code.

use std::time::Duration;

use gpui::{
	Animation, AnimationExt, ClickEvent, Context, Div, ElementInputHandler,
	Stateful, Window, canvas, div, ease_out_quint, prelude::*, rgb, svg,
};

use crate::app::{CODE_LEN, Device, Sheet};
use crate::comic::{Letters, Sticker};
use crate::game::PAD_LANDSCAPE;
use crate::model;
use crate::theme::*;
use crate::ui::{Btn, btn, cta};
use crate::won::table;

/// What is typed, with a caret.
pub fn field(value: &str, placeholder: &str, focused: bool) -> Div {
	let empty = value.is_empty();
	div()
		.h(u(140.))
		.rounded(u(28.))
		.bg(rgb(0xffffff))
		.border(u(5.))
		.border_color(rgb(INK))
		.shadow(vec![hard(6.)])
		.px(u(40.))
		.flex()
		.items_center()
		.overflow_hidden()
		.text_size(u(40.))
		.font_weight(weight(700.))
		.text_color(rgb(INK))
		.when(!empty, |d| {
			d.child(
				div()
					.min_w_0()
					.whitespace_nowrap()
					.text_ellipsis_start()
					.overflow_hidden()
					.child(value.to_string()),
			)
		})
		.when(focused, |d| {
			d.child(div().flex_none().w(u(3.)).h(u(48.)).bg(rgb(INK)))
		})
		.when(empty, |d| {
			d.child(
				div()
					.ml(u(4.))
					.text_color(rgba_hsla(0x16161673))
					.child(placeholder.to_string()),
			)
		})
}

impl Device {
	/// The setup code an admin made in the webui: six digit boxes and a
	/// number pad like the game's keypad; a keyboard types too.
	pub fn connect_view(
		&mut self,
		window: &Window,
		cx: &mut Context<Self>,
	) -> Div {
		let turned = land();
		let (dw, dh) = design();
		let typed: Vec<char> = self.field.chars().collect();
		let mut boxes = div().flex().justify_center().gap(u(20.));
		for i in 0..CODE_LEN {
			let next = i == typed.len() && !self.connecting;
			boxes = boxes.child(
				div()
					.w(u(if turned { 112. } else { 150. }))
					.h(u(if turned { 150. } else { 190. }))
					.rounded(u(28.))
					.bg(rgb(if next { YELLOW } else { CARD }))
					.border(u(5.))
					.border_color(rgb(INK))
					.shadow(vec![hard(6.)])
					.flex()
					.items_center()
					.justify_center()
					.children(typed.get(i).map(|d| {
						num(d.to_string(), if turned { 100. } else { 130. })
					})),
			);
		}

		// the pad: upright at the bottom, turned on the right like the
		// game's keypad
		let (pad_x, pad_y) = if turned {
			PAD_LANDSCAPE
		} else {
			(0., dh - 720.)
		};
		let pad_dots =
			self.dots_area(dw - pad_x, dh - pad_y, GREEN, DOTS, window);
		let key = |id: &'static str, label: Option<char>| {
			let bg = if label.is_some() { CARD } else { PAPER_2 };
			pad_key(id, bg, self.connecting)
				.flex_1()
				.h_full()
				.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
					this.code_key(label, cx)
				}))
				.child(match label {
					Some(d) => num(d.to_string(), 76.),
					None => div().child(
						svg()
							.path("icons/backspace.svg")
							.size(u(72.))
							.text_color(rgb(INK)),
					),
				})
		};
		let row = |keys: Vec<Stateful<Div>>| {
			div().flex_1().flex().gap(u(14.)).children(keys)
		};
		let pad = div()
			.absolute()
			.left(u(pad_x))
			.top(u(pad_y))
			.w(u(dw - pad_x))
			.h(u(dh - pad_y))
			.child(pad_dots)
			.child(pad_edge(turned))
			.child(
				div()
					.absolute()
					.top_0()
					.left_0()
					.size_full()
					.p(u(20.))
					.pt(u(26.))
					.flex()
					.flex_col()
					.gap(u(20.))
					.child(row(vec![
						key("code-1", Some('1')),
						key("code-2", Some('2')),
						key("code-3", Some('3')),
					]))
					.child(row(vec![
						key("code-4", Some('4')),
						key("code-5", Some('5')),
						key("code-6", Some('6')),
					]))
					.child(row(vec![
						key("code-7", Some('7')),
						key("code-8", Some('8')),
						key("code-9", Some('9')),
					]))
					.child(row(vec![
						key("code-0", Some('0')),
						key("code-back", None),
					])),
			);

		let head = self.head(None, "Pfilomat", "Connect device", window);
		div()
			.relative()
			.child(
				div()
					.when(turned, |d| d.w(u(880.)))
					.child(head)
					.child(
						div()
							.pt(u(36.))
							.pl(u(80.))
							.pr(u(88.))
							.text_size(u(34.))
							.line_height(u(34. * 1.4))
							.text_color(rgba_hsla(INK_SOFT))
							.child(concat!(
								"An admin makes a code on the website under ",
								"Admin → Devices. Enter its 6 digits here:",
							)),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.gap(u(28.))
							.pt(u(if turned { 40. } else { 60. }))
							.pl(u(80.))
							.pr(u(88.))
							.child(boxes)
							.child(
								div()
									.h(u(40.))
									.flex()
									.justify_center()
									.children(self.connect_error.as_ref().map(
										|e| {
											text(e.clone(), 30., 800.)
												.text_color(rgb(RED))
										},
									)),
							)
							.child(
								cta(
									"connect",
									if self.connecting {
										"Connecting…"
									} else {
										"Connect"
									},
									None,
									self.field.len() == CODE_LEN
										&& !self.connecting,
								)
								.on_click(
									cx.listener(
										|this, _: &ClickEvent, _, cx| {
											this.connect(cx)
										},
									),
								),
							),
					),
			)
			.child(pad)
	}

	/// A panel in the middle: paper, a thick outline, the title as a
	/// sticker on its edge. The guest's is at the top, the keyboard comes
	/// up from below.
	pub fn sheet_view(
		&mut self,
		window: &Window,
		cx: &mut Context<Self>,
	) -> Option<Div> {
		let sheet = self.sheet?;
		let top = sheet == Sheet::Guest;
		let title = self.letters(
			if top { "NEW GUEST" } else { "LEAVE THE GAME?" },
			&Letters::shout(104., INK, 0., 10.).turned(-3.).on(Sticker {
				bg: YELLOW,
				border: 7.,
				pad_x: 40.,
				pad_y: 13.,
				radius: 0.,
			}),
			window,
		);
		let body = match sheet {
			Sheet::Leave { confirm } => self.leave_sheet(confirm, cx),
			Sheet::Guest => self.guest_sheet(cx),
		};
		let wide = land() && !top;
		let panel = div()
			.w(u(if wide { 1640. } else { 1120. }))
			.bg(rgb(CARD))
			.text_color(rgb(INK))
			.border(u(8.))
			.border_color(rgb(INK))
			.rounded(u(40.))
			.shadow(vec![hard(18.)])
			.pt(u(130.))
			.px(u(64.))
			.pb(u(64.))
			.child(body);
		// the title beside the panel, not in it: gpui draws a border over
		// the children. It sticks out of the box, so it occludes the
		// overlay itself, else a tap on its top closes the sheet
		let panel = div()
			.id("sheet-box")
			.relative()
			.on_click(|_, _, cx| cx.stop_propagation())
			.child(panel)
			.child(title.view().occlude().absolute().top(u(-84.)).left(u(46.)));
		Some(
			div().absolute().top_0().left_0().size_full().child(
				div()
					.id("overlay")
					.size_full()
					.occlude()
					.bg(rgba_hsla(0x16161699))
					.flex()
					.flex_col()
					.items_center()
					.when(top, |d| d.justify_start().pt(u(170.)))
					.when(!top, |d| d.justify_center())
					.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
						this.close_sheet(cx)
					}))
					.child(
						panel.with_animation(
							if top { "sheet-guest" } else { "sheet-leave" },
							Animation::new(Duration::from_millis(180))
								.with_easing(ease_out_quint()),
							|el, t| el.opacity(t).mt(u((1. - t) * 60.)),
						),
					),
			),
		)
	}

	fn leave_sheet(&self, confirm: bool, cx: &mut Context<Self>) -> Div {
		let Some(m) = &self.current else {
			return div();
		};
		let game = m.game();
		let b = model::board(&game, false);
		let wide = land();
		// after a won leg it can only be ended
		let deletable = m.deletable();
		let main = div()
			.flex()
			.flex_col()
			.gap(u(if wide { 24. } else { 30. }))
			.when(wide, |d| d.flex_1().min_w_0())
			.child(
				text(format!("Leg {} · Round {}", b.leg, b.round), 36., 800.)
					.text_color(rgba_hsla(INK_SOFT)),
			)
			.child(div().mb(u(16.)).child(table(
				&model::table(&game),
				&self.names(),
				42.,
				20.,
				true,
			)));
		let later = btn("later", "Continue later", Btn::Plain, 130., 38.)
			.flex_1()
			.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
				this.go(crate::app::Screen::Home, cx)
			}));
		let end = btn("end", "End and save", Btn::Plain, 130., 38.)
			.flex_1()
			.on_click(
				cx.listener(|this, _: &ClickEvent, _, cx| this.end_match(cx)),
			);
		let delete = deletable.then(|| {
			let b = btn(
				"delete",
				if confirm {
					"Really? The results will be gone"
				} else {
					"Delete game"
				},
				if confirm { Btn::Confirm } else { Btn::Danger },
				104.,
				34.,
			)
			.on_click(cx.listener(
				|this, _: &ClickEvent, _, cx| this.confirm_delete(cx),
			));
			// small and in the middle until it asks
			if confirm || wide {
				div().w_full().mt(u(10.)).child(b)
			} else {
				div()
					.w_full()
					.mt(u(10.))
					.flex()
					.justify_center()
					.child(b.w(u(560.)))
			}
		});
		let actions = div()
			.flex()
			.flex_col()
			.gap(u(30.))
			.when(wide, |d| d.w(u(560.)).flex_none())
			.child(
				btn("stay", "Keep playing", Btn::Primary, 170., 50.).on_click(
					cx.listener(|this, _: &ClickEvent, _, cx| {
						this.close_sheet(cx)
					}),
				),
			)
			.child(if wide {
				div().flex().flex_col().gap(u(30.)).child(later).child(end)
			} else {
				div().flex().gap(u(30.)).child(later).child(end)
			})
			.children(delete);
		if wide {
			div()
				.flex()
				.items_start()
				.gap(u(60.))
				.child(main)
				.child(actions)
		} else {
			div()
				.flex()
				.flex_col()
				.gap(u(30.))
				.child(main)
				.child(actions)
		}
	}

	fn guest_sheet(&self, cx: &mut Context<Self>) -> Div {
		div()
			.flex()
			.flex_col()
			.gap(u(30.))
			.child(field(&self.field, "Name", true).relative().child({
				// the field takes text input while the panel is open, so the
				// on-screen keyboard comes up
				let (focus, entity) = (self.focus.clone(), cx.entity());
				canvas(
					|_, _, _| {},
					move |bounds, _, window, cx| {
						let handler = ElementInputHandler::new(bounds, entity);
						window.handle_input(&focus, handler, cx);
					},
				)
				.absolute()
				.size_full()
			}))
			.child(
				div()
					.flex()
					.gap(u(30.))
					.child(
						btn("guest-cancel", "Cancel", Btn::Plain, 120., 34.)
							.flex_1()
							.on_click(cx.listener(
								|this, _: &ClickEvent, _, cx| {
									this.close_sheet(cx)
								},
							)),
					)
					.child(
						btn("guest-add", "Add", Btn::Primary, 120., 34.)
							.flex_1()
							.on_click(cx.listener(
								|this, _: &ClickEvent, _, cx| {
									this.add_guest(cx)
								},
							)),
					),
			)
	}
}
