//! The rotated stamps (Bust!, 180, LEG 2!). gpui can't rotate boxes, so a
//! stamp is an svg with the text in Archivo Condensed, rendered by gpui's
//! svg renderer with the app's fonts.

use std::sync::Arc;

use gpui::{Image, ImageFormat, SharedString, TextRun, Window, font, px};

use crate::app::{Device, Stamp};
use crate::theme::{CONDENSED, scale, weight};

pub struct Style {
	pub size: f32,
	pub pad_x: f32,
	pub pad_y: f32,
	pub border: f32,
	pub radius: f32,
	/// degrees
	pub angle: f32,
	/// text and border, rgb
	pub fg: u32,
	/// rgba
	pub bg: u32,
}

/// The svg of a stamp and its size in design px. `text_w` is the width
/// of the text, `px` how many pixels a design px gets.
pub fn svg(text: &str, text_w: f32, st: &Style, px: f32) -> (String, f32, f32) {
	let bw = text_w + 2. * (st.pad_x + st.border);
	// line-height 1
	let bh = st.size + 2. * (st.pad_y + st.border);
	let a = st.angle.to_radians();
	let (sin, cos) = (a.sin().abs(), a.cos().abs());
	let w = bw * cos + bh * sin;
	let h = bw * sin + bh * cos;
	let b = st.border;
	let bg_alpha = (st.bg & 0xff) as f32 / 255.;
	let svg = format!(
		r##"<svg xmlns="http://www.w3.org/2000/svg" width="{pw}" height="{ph}" viewBox="0 0 {w} {h}"><g transform="rotate({angle} {cx} {cy}) translate({tx} {ty})"><rect x="{hb}" y="{hb}" width="{rw}" height="{rh}" rx="{rx}" fill="#{bg:06x}" fill-opacity="{bg_alpha}" stroke="#{fg:06x}" stroke-width="{b}"/><text x="{mx}" y="{my}" text-anchor="middle" dominant-baseline="central" font-family="{family}" font-weight="900" font-size="{size}" fill="#{fg:06x}">{text}</text></g></svg>"##,
		pw = (w * px).ceil(),
		ph = (h * px).ceil(),
		angle = st.angle,
		cx = w / 2.,
		cy = h / 2.,
		tx = (w - bw) / 2.,
		ty = (h - bh) / 2.,
		hb = b / 2.,
		rw = bw - b,
		rh = bh - b,
		rx = st.radius - b / 2.,
		bg = st.bg >> 8,
		fg = st.fg,
		mx = bw / 2.,
		my = bh / 2.,
		family = CONDENSED,
		size = st.size,
		text = escape(text),
	);
	(svg, w, h)
}

fn escape(s: &str) -> String {
	s.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

/// CSS ease-out
fn ease_out(t: f32) -> f32 {
	1. - (1. - t) * (1. - t)
}

/// `@keyframes stamp` of the web app over 1 s: in from 1.6 times the
/// size, stays, fades out. Returns scale and opacity.
pub fn burst_curve(t: f32) -> (f32, f32) {
	if t < 0.18 {
		let k = ease_out(t / 0.18);
		(1.6 - 0.6 * k, k)
	} else if t < 0.8 {
		(1., 1.)
	} else {
		(1., 1. - ease_out((t - 0.8) / 0.2))
	}
}

/// `stamp-in .35s ease-out .2s backwards`, over 0.55 s: from twice the
/// size and invisible.
pub fn won_curve(t: f32) -> (f32, f32) {
	let t = t * 0.55;
	if t < 0.2 {
		return (2., 0.);
	}
	let k = ease_out(((t - 0.2) / 0.35).min(1.));
	(2. - k, k)
}

impl Device {
	/// The stamp for a text, made once per text and scale.
	pub fn stamp(
		&mut self,
		text: &str,
		st: &Style,
		window: &mut Window,
	) -> Stamp {
		let px_per = scale() * window.scale_factor();
		let key = (
			format!("{text}|{}|{}|{}", st.size, st.fg, st.bg),
			px_per.to_bits(),
		);
		if let Some(s) = self.stamps.get(&key) {
			return s.clone();
		}
		let mut f = font(CONDENSED);
		f.weight = weight(900.);
		let run = TextRun {
			len: text.len(),
			font: f,
			color: gpui::black(),
			background_color: None,
			underline: None,
			strikethrough: None,
		};
		let text_w = f32::from(
			window
				.text_system()
				.shape_line(
					SharedString::from(text.to_string()),
					px(st.size),
					&[run],
					None,
				)
				.width(),
		);
		let (svg, w, h) = svg(text, text_w, st, px_per);
		let stamp = Stamp {
			image: Arc::new(Image::from_bytes(
				ImageFormat::SVG,
				svg.into_bytes(),
			)),
			w,
			h,
		};
		self.stamps.insert(key, stamp.clone());
		stamp
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn curves() {
		assert_eq!(burst_curve(0.), (1.6, 0.));
		assert_eq!(burst_curve(0.5), (1., 1.));
		assert!(burst_curve(1.).1.abs() < 1e-6);
		assert_eq!(won_curve(0.1), (2., 0.));
		assert_eq!(won_curve(1.), (1., 1.));
	}

	#[test]
	fn svg_size() {
		let st = Style {
			size: 100.,
			pad_x: 10.,
			pad_y: 10.,
			border: 5.,
			radius: 10.,
			angle: 0.,
			fg: 0,
			bg: 0xffffffff,
		};
		let (s, w, h) = svg("A<B", 50., &st, 2.);
		assert_eq!((w, h), (80., 130.));
		assert!(s.contains("A&lt;B"));
		assert!(s.contains(r#"width="160""#));
	}
}
