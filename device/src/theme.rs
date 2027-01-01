//! Pop art of the Pfilomat can: black ink outlines with hard shadows on
//! cream paper, halftone green, can yellow and orange; red for busts,
//! deleting, what isn't saved and as the accent of small labels, never for
//! keys or states. And the building blocks every screen uses.
//! Sizes are design px, `u` turns them into window pixels. The Surface
//! Go 2 below gliss' 52 px bar is 1280 x 1868 upright and 1920 x 1228
//! turned; the window's shape picks the design.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use gpui::{
	BoxShadow, Div, ElementId, FontWeight, Hsla, Image, ObjectFit, Pixels,
	SharedString, Stateful, StyledImage, div, img, point, prelude::*, px, rgb,
	rgba,
};

use crate::ui::Press;

pub const PAPER: u32 = 0xfbf1d6;
pub const PAPER_2: u32 = 0xf1e2b8;
pub const CARD: u32 = 0xfffaf0;
pub const INK: u32 = 0x161616;
/// rgba(22, 22, 22, .55)
pub const INK_SOFT: u32 = 0x1616168c;
pub const GREEN: u32 = 0x1f7a44;
pub const YELLOW: u32 = 0xffd02a;
pub const YELLOW_2: u32 = 0xffe98a;
pub const ORANGE: u32 = 0xf7941d;
pub const ORANGE_2: u32 = 0xfcc98a;
pub const RED: u32 = 0xe8432b;
/// around the stage when the window has another shape
pub const OUTSIDE: u32 = 0x2a2a22;

/// text
pub const FONT: &str = "Archivo";
/// numbers: comic, with a 1 and a 7 that can't be mixed up
pub const NUMS: &str = "Luckiest Guy";
/// the shouting words: headlines, bursts, stickers
pub const COMIC: &str = "Bangers";

pub const PORTRAIT: (f32, f32) = (1280., 1868.);
pub const LANDSCAPE: (f32, f32) = (1920., 1228.);

/// window px per design px, set before each frame
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// the turned design, set before each frame
static LAND: AtomicBool = AtomicBool::new(false);

pub fn set_stage(scale: f32, land: bool) {
	SCALE.store(scale.to_bits(), Ordering::Relaxed);
	LAND.store(land, Ordering::Relaxed);
}

pub fn scale() -> f32 {
	f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Whether the Surface is turned (landscape).
pub fn land() -> bool {
	LAND.load(Ordering::Relaxed)
}

/// The design's size in design px.
pub fn design() -> (f32, f32) {
	if land() { LANDSCAPE } else { PORTRAIT }
}

/// Design px as window px.
pub fn u(design: f32) -> Pixels {
	px(design * scale())
}

pub fn rgba_hsla(color: u32) -> Hsla {
	rgba(color).into()
}

/// The comic shadow: ink, offset to the bottom right, no blur.
pub fn hard(offset: f32) -> BoxShadow {
	BoxShadow {
		color: rgb(INK).into(),
		offset: point(u(offset), u(offset)),
		blur_radius: px(0.),
		spread_radius: px(0.),
		inset: false,
	}
}

/// The shadow of a key: ink straight below, no blur.
pub fn lift(y: f32) -> BoxShadow {
	BoxShadow {
		color: rgb(INK).into(),
		offset: point(px(0.), u(y)),
		blur_radius: px(0.),
		spread_radius: px(0.),
		inset: false,
	}
}

/// The alpha of the halftone dots on green.
pub const DOTS: f32 = 0.31;

/// A key of a keypad: a card with an ink border and a lift that goes down
/// when pressed and comes back slowly, dimmed while the pad waits.
pub fn pad_key(
	id: impl Into<ElementId>,
	bg: u32,
	dimmed: bool,
) -> Stateful<Div> {
	div()
		.id(id)
		.flex()
		.items_center()
		.justify_center()
		.bg(rgb(bg))
		.border(u(4.))
		.border_color(rgb(INK))
		.rounded(u(18.))
		.when(dimmed, |d| d.opacity(0.6))
		.press(lift(6.), lift(1.))
}

/// The 6 px ink edge of a keypad towards the rest: left turned, on top
/// upright.
pub fn pad_edge(turned: bool) -> Div {
	div()
		.absolute()
		.top_0()
		.left_0()
		.when(turned, |d| d.h_full().w(u(6.)))
		.when(!turned, |d| d.w_full().h(u(6.)))
		.bg(rgb(INK))
}

/// A ring around an element (a box shadow without blur), inside or out.
pub fn ring(width: f32, color: u32, inset: bool) -> BoxShadow {
	BoxShadow {
		color: rgba_hsla(color),
		offset: point(px(0.), px(0.)),
		blur_radius: px(0.),
		spread_radius: u(width),
		inset,
	}
}

pub fn weight(w: f32) -> FontWeight {
	FontWeight(w)
}

/// Text in Archivo.
pub fn text(s: impl Into<SharedString>, size: f32, w: f32) -> Div {
	div()
		.font_family(FONT)
		.text_size(u(size))
		.font_weight(weight(w))
		.child(s.into())
}

/// A number in the comic font. Its capitals sit high in the line, the
/// padding puts them in the middle like `padding-top` in the web app.
pub fn num(s: impl Into<SharedString>, size: f32) -> Div {
	div()
		.font_family(NUMS)
		.text_size(u(size))
		.line_height(u(size))
		.pt(u(size * 0.1))
		.whitespace_nowrap()
		.child(s.into())
}

/// A word in the comic font (Double, Triple), not outlined.
pub fn comic(s: impl Into<SharedString>, size: f32) -> Div {
	div()
		.font_family(COMIC)
		.text_size(u(size))
		.line_height(u(size))
		.pt(u(size * 0.06))
		.whitespace_nowrap()
		.child(s.into())
}

/// Capitals with letter spacing (`em` of the size): gpui has no letter
/// spacing, every letter is its own box.
pub fn caps(s: &str, size: f32, w: f32, em: f32) -> Div {
	let gap = size * em;
	let mut row = div()
		.flex()
		.flex_none()
		.items_baseline()
		.font_family(FONT)
		.text_size(u(size))
		.font_weight(weight(w))
		.whitespace_nowrap();
	for (i, word) in s.to_uppercase().split(' ').enumerate() {
		if i > 0 {
			// a space is about a quarter of the size
			row = row.child(div().w(u(size * 0.25)));
		}
		for ch in word.chars() {
			row = row.child(div().pr(u(gap)).child(ch.to_string()));
		}
	}
	row
}

/// The initials of a name, at most two, for players without a portrait.
pub fn initials(name: &str) -> String {
	name.split_whitespace()
		.filter_map(|w| w.chars().next())
		.take(2)
		.collect::<String>()
		.to_uppercase()
}

/// A round portrait or the initials on green, with an ink outline of
/// `border` design px.
pub fn face(
	image: Option<&Arc<Image>>,
	name: &str,
	size: f32,
	border: f32,
) -> Div {
	let inner = match image {
		Some(image) => div().size_full().child(
			img(image.clone())
				.size_full()
				.rounded_full()
				.object_fit(ObjectFit::Cover),
		),
		None => div()
			.size_full()
			.rounded_full()
			.flex()
			.items_center()
			.justify_center()
			.bg(rgb(GREEN))
			.text_color(rgb(CARD))
			.child(comic(initials(name), size * 0.5)),
	};
	div()
		.flex_none()
		.size(u(size))
		.rounded_full()
		.overflow_hidden()
		.when(border > 0., |d| d.border(u(border)).border_color(rgb(INK)))
		.child(inner)
}

/// The legs a player won: yellow dots with an outline.
pub fn legs(won: usize) -> Div {
	div().flex().gap(u(8.)).children((0..won).map(|_| {
		div()
			.size(u(24.))
			.rounded_full()
			.bg(rgb(YELLOW))
			.border(u(4.))
			.border_color(rgb(INK))
	}))
}

/// The 3 dart average like the web app: one decimal.
pub fn avg(average: f64) -> String {
	format!("{average:.1}")
}

/// A rate, a dash when there is none. Halves go up like in the web app,
/// the format alone rounds them to even.
pub fn percent(rate: Option<f64>) -> String {
	rate.map_or("–".into(), |r| format!("{:.0}%", r.round()))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn initials_of_names() {
		assert_eq!(initials("Sören Meier"), "SM");
		assert_eq!(initials("anna"), "A");
		assert_eq!(initials("a b c"), "AB");
		assert_eq!(initials(""), "");
	}

	#[test]
	fn percent_of_rates() {
		assert_eq!(percent(Some(12.5)), "13%");
		assert_eq!(percent(Some(100.0)), "100%");
		assert_eq!(percent(None), "–");
	}
}
