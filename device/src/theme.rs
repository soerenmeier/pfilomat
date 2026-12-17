//! The colours of the Pfilomat can (label green, can yellow) on poster
//! paper, red only for busts and what isn't saved, and the building blocks
//! every screen uses.
//! Sizes are design px of the 1280 x 1868 portrait design (the Surface
//! Go 2 below gliss' 52 px bar), `u` turns them into window pixels.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock};

use gpui::{
	BoxShadow, Div, FontFeatureTag, FontFeatures, FontWeight, Hsla, Image,
	ObjectFit, Pixels, SharedString, StyledImage, div, img, point, prelude::*,
	px, rgb, rgba,
};

pub const PAPER: u32 = 0xf4ecd6;
pub const PAPER_2: u32 = 0xebe0c2;
pub const CARD: u32 = 0xfffaea;
pub const INK: u32 = 0x13301c;
pub const INK_2: u32 = 0x1d4529;
/// rgba(19, 48, 28, .55)
pub const INK_SOFT: u32 = 0x13301c8c;
pub const YELLOW: u32 = 0xf6c42a;
pub const RED: u32 = 0xe1452a;
pub const GREEN_TINT: u32 = 0xdde7c6;
/// rgba(19, 48, 28, .12)
pub const LINE: u32 = 0x13301c1f;
/// around the stage when the window isn't 2:3
pub const OUTSIDE: u32 = 0x2a2a22;
/// the light lines on the dark cards, rgba(244, 236, 214, .15)
pub const PAPER_LINE: u32 = 0xf4ecd626;

pub const FONT: &str = "Archivo";
/// the condensed numbers, like the lettering on the can
pub const CONDENSED: &str = "Archivo Condensed";

pub const DESIGN_WIDTH: f32 = 1280.0;
/// the Surface's 1920 px minus gliss' bar
pub const DESIGN_HEIGHT: f32 = 1868.0;

/// window px per design px, set before each frame
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

pub fn set_scale(scale: f32) {
	SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

pub fn scale() -> f32 {
	f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Design px as window px.
pub fn u(design: f32) -> Pixels {
	px(design * scale())
}

pub fn rgba_hsla(color: u32) -> Hsla {
	rgba(color).into()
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

pub fn drop_shadow(y: f32, blur: f32, color: u32) -> BoxShadow {
	BoxShadow {
		color: rgba_hsla(color),
		offset: point(px(0.), u(y)),
		blur_radius: u(blur),
		spread_radius: px(0.),
		inset: false,
	}
}

fn tabular() -> FontFeatures {
	static TNUM: LazyLock<FontFeatures> = LazyLock::new(|| {
		FontFeatures::new([(FontFeatureTag::expect_valid(*b"tnum"), 1)])
	});
	TNUM.clone()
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

/// A condensed number (font-stretch 62% in the web app), tabular.
pub fn num(s: impl Into<SharedString>, size: f32, w: f32) -> Div {
	div()
		.font_family(CONDENSED)
		.font_features(tabular())
		.text_size(u(size))
		.font_weight(weight(w))
		.line_height(u(size))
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

/// A round portrait or the initials on green.
pub fn face(
	image: Option<&Arc<Image>>,
	name: &str,
	size: f32,
	font: f32,
) -> Div {
	picked_face(image, name, size, font, true)
}

/// A face in grey while its player isn't picked (Wer spielt?).
pub fn picked_face(
	image: Option<&Arc<Image>>,
	name: &str,
	size: f32,
	font: f32,
	picked: bool,
) -> Div {
	let inner = match image {
		Some(image) => div().size_full().child(
			img(image.clone())
				.size_full()
				.rounded_full()
				.object_fit(ObjectFit::Cover)
				.when(!picked, |i| i.grayscale(true)),
		),
		None => div()
			.size_full()
			.rounded_full()
			.flex()
			.items_center()
			.justify_center()
			.bg(rgb(if picked { INK_2 } else { 0x3d3d3d }))
			.text_color(rgb(PAPER))
			.child(num(initials(name), font, 800.)),
	};
	div()
		.flex_none()
		.size(u(size))
		.rounded_full()
		.overflow_hidden()
		.child(inner)
}

/// The legs a player won: yellow dots.
pub fn legs(won: usize) -> Div {
	div().flex().gap(u(8.)).children((0..won).map(|_| {
		div()
			.size(u(22.))
			.rounded_full()
			.bg(rgb(YELLOW))
			.shadow(vec![ring(3., 0x13301c4d, true)])
	}))
}

/// The 3 dart average like the web app: one decimal.
pub fn avg(average: f64) -> String {
	format!("{average:.1}")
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
}
