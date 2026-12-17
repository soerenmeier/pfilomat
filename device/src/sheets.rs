//! The sheets over a screen (leaving a game, a new guest) with a small text
//! field for the hardware keyboard, and the connect screen with its number
//! pad for the setup code.

use std::time::Duration;

use gpui::{
	Animation, AnimationExt, ClickEvent, Context, Div, Stateful, div,
	ease_out_quint, prelude::*, rgb, svg,
};

use crate::app::{CODE_LEN, Device, Sheet};
use crate::model;
use crate::theme::*;
use crate::ui::{Btn, btn, cta, head};
use crate::won::table;

/// What is typed, with a caret. `bg` is the field's colour.
pub fn field(value: &str, placeholder: &str, bg: u32, focused: bool) -> Div {
	let empty = value.is_empty();
	div()
		.h(u(140.))
		.rounded(u(32.))
		.bg(rgb(bg))
		.shadow(vec![if focused {
			ring(4., 0x13301cff, true)
		} else {
			ring(3., LINE, true)
		}])
		.px(u(40.))
		.flex()
		.items_center()
		.overflow_hidden()
		.text_size(u(40.))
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
					.text_color(rgba_hsla(0x13301c73))
					.child(placeholder.to_string()),
			)
		})
}

impl Device {
	/// The setup code an admin made in the webui: six digit boxes and a
	/// number pad like the game's keypad; a keyboard types too.
	pub fn connect_view(&self, cx: &mut Context<Self>) -> Div {
		let typed: Vec<char> = self.field.chars().collect();
		let mut boxes = div().flex().justify_center().gap(u(20.));
		for i in 0..CODE_LEN {
			let next = i == typed.len() && !self.connecting;
			boxes = boxes.child(
				div()
					.w(u(150.))
					.h(u(190.))
					.rounded(u(32.))
					.bg(rgb(CARD))
					.shadow(vec![if next {
						ring(5., 0x13301cff, true)
					} else {
						ring(3., LINE, true)
					}])
					.flex()
					.items_center()
					.justify_center()
					.children(
						typed.get(i).map(|d| num(d.to_string(), 130., 800.)),
					),
			);
		}

		let key = |id: &'static str, label: Option<char>| {
			div()
				.id(id)
				.flex_1()
				.h_full()
				.flex()
				.items_center()
				.justify_center()
				.bg(rgb(if label.is_some() { CARD } else { PAPER_2 }))
				.active(|s| s.bg(rgb(PAPER_2)))
				.when(self.connecting, |d| d.opacity(0.7))
				.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
					this.code_key(label, cx)
				}))
				.child(match label {
					Some(d) => num(d.to_string(), 76., 800.),
					None => div().child(
						svg()
							.path("icons/backspace.svg")
							.size(u(72.))
							.text_color(rgb(INK)),
					),
				})
		};
		let row = |keys: Vec<Stateful<Div>>| {
			div().flex_1().flex().gap(u(8.)).children(keys)
		};
		let pad = div()
			.absolute()
			.left_0()
			.right_0()
			.bottom_0()
			.h(u(720.))
			.pt(u(8.))
			.bg(rgb(INK))
			.flex()
			.flex_col()
			.gap(u(8.))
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
			.child(
				div()
					.flex_1()
					.flex()
					.gap(u(8.))
					.child(key("code-0", Some('0')))
					.child(key("code-back", None).flex_none().w(u(421.))),
			);

		div()
			.relative()
			.child(head(None, "Pfilomat", "Gerät verbinden"))
			.child(
				div()
					.pt(u(36.))
					.px(u(80.))
					.text_size(u(34.))
					.line_height(u(34. * 1.4))
					.text_color(rgba_hsla(INK_SOFT))
					.child(concat!(
						"Ein Admin erstellt auf der Webseite unter ",
						"Admin → Geräte einen Code. Hier die 6 Ziffern ",
						"eingeben:",
					)),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.gap(u(28.))
					.pt(u(60.))
					.px(u(80.))
					.child(boxes)
					.child(div().h(u(40.)).flex().justify_center().children(
						self.connect_error.as_ref().map(|e| {
							text(e.clone(), 30., 700.).text_color(rgb(RED))
						}),
					))
					.child(
						cta(
							"connect",
							if self.connecting {
								"Verbinde…"
							} else {
								"Verbinden"
							},
							None,
							self.field.len() == CODE_LEN && !self.connecting,
						)
						.on_click(cx.listener(
							|this, _: &ClickEvent, _, cx| this.connect(cx),
						)),
					),
			)
			.child(pad)
	}

	pub fn sheet_view(&self, cx: &mut Context<Self>) -> Option<Div> {
		let sheet = self.sheet?;
		let top = sheet == Sheet::Guest;
		let body = match sheet {
			Sheet::Leave { confirm } => self.leave_sheet(confirm, cx),
			Sheet::Guest => self.guest_sheet(cx),
		};
		let panel = div()
			.id("sheet")
			.w_full()
			.bg(rgb(INK))
			.text_color(rgb(PAPER))
			.when(top, |d| d.rounded_b(u(56.)))
			.when(!top, |d| d.rounded_t(u(56.)))
			.pt(u(70.))
			.px(u(80.))
			.pb(u(80.))
			.flex()
			.flex_col()
			.gap(u(28.))
			.on_click(|_, _, cx| cx.stop_propagation())
			.child(body);
		Some(
			div().absolute().top_0().left_0().size_full().child(
				div()
					.id("overlay")
					.size_full()
					.occlude()
					.bg(rgba_hsla(0x13301c99))
					.flex()
					.flex_col()
					.when(top, |d| d.justify_start())
					.when(!top, |d| d.justify_end())
					.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
						this.close_sheet(cx)
					}))
					.child(
						panel.with_animation(
							if top { "sheet-down" } else { "sheet-up" },
							Animation::new(Duration::from_millis(200))
								.with_easing(ease_out_quint()),
							move |el, t| {
								let off = (1. - t) * 900.;
								if top {
									el.mt(u(-off))
								} else {
									el.mb(u(-off))
								}
							},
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
		// after a won leg it can only be ended
		let deletable = m.deletable();
		div()
			.flex()
			.flex_col()
			.gap(u(28.))
			.child(text("Spiel verlassen?", 72., 900.).line_height(u(72.)))
			.child(
				text(format!("Leg {} · Runde {}", b.leg, b.round), 32., 400.)
					.opacity(0.6)
					.mt(u(-10.)),
			)
			.child(div().mb(u(20.)).child(table(
				&model::table(&game),
				&self.names(),
				34.,
				18.,
			)))
			.child(
				btn("stay", "Weiterspielen", Btn::Primary, 170., 48.).on_click(
					cx.listener(|this, _: &ClickEvent, _, cx| {
						this.close_sheet(cx)
					}),
				),
			)
			.child(
				div()
					.flex()
					.gap(u(22.))
					.child(
						btn(
							"later",
							"Später weiterspielen",
							Btn::Outline,
							120.,
							34.,
						)
						.flex_1()
						.on_click(cx.listener(
							|this, _: &ClickEvent, _, cx| {
								this.go(crate::app::Screen::Home, cx)
							},
						)),
					)
					.child(
						btn(
							"end",
							"Beenden und speichern",
							Btn::Outline,
							120.,
							34.,
						)
						.flex_1()
						.on_click(cx.listener(
							|this, _: &ClickEvent, _, cx| this.end_match(cx),
						)),
					),
			)
			.when(deletable, |d| {
				d.child(
					btn(
						"delete",
						if confirm {
							"Wirklich? Die Ergebnisse sind dann weg"
						} else {
							"Spiel löschen"
						},
						if confirm { Btn::Confirm } else { Btn::Danger },
						140.,
						40.,
					)
					.on_click(cx.listener(
						|this, _: &ClickEvent, _, cx| this.confirm_delete(cx),
					)),
				)
			})
	}

	fn guest_sheet(&self, cx: &mut Context<Self>) -> Div {
		div()
			.flex()
			.flex_col()
			.gap(u(28.))
			.child(text("Neuer Gast", 72., 900.).line_height(u(72.)))
			.child(field(&self.field, "Name", PAPER, true))
			.child(
				div()
					.flex()
					.gap(u(22.))
					.child(
						btn(
							"guest-cancel",
							"Abbrechen",
							Btn::Outline,
							120.,
							34.,
						)
						.flex_1()
						.on_click(cx.listener(
							|this, _: &ClickEvent, _, cx| this.close_sheet(cx),
						)),
					)
					.child(
						btn("guest-add", "Hinzufügen", Btn::Primary, 120., 34.)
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
