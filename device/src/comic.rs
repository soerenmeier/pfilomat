//! What gpui can't draw itself: outlined comic lettering with a hard
//! shadow (the rest, headlines, BUST!), turned stickers (LEG 2!, the
//! game), the bursts and the halftone dots. Each is an svg with the
//! app's fonts, rendered by gpui's svg renderer and kept per text, size
//! and scale.

use std::f32::consts::PI;
use std::sync::Arc;

use gpui::{
	Div, Image, ImageFormat, ObjectFit, SharedString, StyledImage, TextRun,
	Window, div, font, img, prelude::*, px, rgb,
};

use crate::app::Device;
use crate::theme::*;

/// An svg image and its size in design px
#[derive(Clone)]
pub struct Art {
	pub image: Arc<Image>,
	pub w: f32,
	pub h: f32,
}

impl Art {
	/// The image at its size.
	pub fn view(&self) -> Div {
		div().flex_none().w(u(self.w)).h(u(self.h)).child(
			img(self.image.clone())
				.size_full()
				.object_fit(ObjectFit::Fill),
		)
	}
}

/// A box behind the lettering, like a sticker
#[derive(Clone, Copy)]
pub struct Sticker {
	pub bg: u32,
	pub border: f32,
	pub pad_x: f32,
	pub pad_y: f32,
	pub radius: f32,
}

/// How a text is lettered
#[derive(Clone, Copy)]
pub struct Letters {
	pub font: &'static str,
	pub size: f32,
	pub fill: u32,
	/// the ink outline outside the letters, design px
	pub stroke: f32,
	/// the hard shadow's offset, design px
	pub shadow: f32,
	/// degrees
	pub angle: f32,
	pub sticker: Option<Sticker>,
}

impl Letters {
	/// Comic lettering in Bangers: a fill with an ink outline and shadow.
	pub fn shout(size: f32, fill: u32, stroke: f32, shadow: f32) -> Self {
		Self {
			font: COMIC,
			size,
			fill,
			stroke,
			shadow,
			angle: 0.,
			sticker: None,
		}
	}

	/// The same for a number, in the numbers' font.
	pub fn number(size: f32, fill: u32, stroke: f32, shadow: f32) -> Self {
		Self {
			font: NUMS,
			..Self::shout(size, fill, stroke, shadow)
		}
	}

	pub fn turned(mut self, angle: f32) -> Self {
		self.angle = angle;
		self
	}

	pub fn on(mut self, sticker: Sticker) -> Self {
		self.sticker = Some(sticker);
		self
	}
}

/// where the baseline sits below the middle of a line, of the size: both
/// fonts are capitals only
fn baseline(font: &str) -> f32 {
	if font == NUMS { 0.36 } else { 0.33 }
}

fn hex(c: u32) -> String {
	format!("#{c:06x}")
}

fn escape(s: &str) -> String {
	// control characters are invalid in XML and would fail the whole svg
	s.replace(|c: char| c.is_control(), "")
		.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

/// The lettering centred on (x, y): the shadow, the outline, the fill.
fn letters_svg(text: &str, l: &Letters, x: f32, y: f32) -> String {
	let by = y + l.size * baseline(l.font);
	let outline = if l.stroke > 0. {
		format!(
			r#" stroke="{ink}" stroke-width="{sw}" stroke-linejoin="round" paint-order="stroke fill""#,
			ink = hex(INK),
			sw = 2. * l.stroke,
		)
	} else {
		String::new()
	};
	let t = |dx: f32, fill: u32| {
		format!(
			r#"<text x="{tx}" y="{ty}" text-anchor="middle" font-family="{f}" font-size="{s}" fill="{fill}"{outline}>{text}</text>"#,
			tx = x + dx,
			ty = by + dx,
			f = l.font,
			s = l.size,
			fill = hex(fill),
			text = escape(text),
		)
	};
	let mut out = String::new();
	if l.shadow > 0. {
		out += &t(l.shadow, INK);
	}
	out += &t(0., l.fill);
	out
}

/// A size turned by an angle: the box around it.
fn turned(w: f32, h: f32, angle: f32) -> (f32, f32) {
	let a = angle.to_radians();
	let (s, c) = (a.sin().abs(), a.cos().abs());
	(w * c + h * s, w * s + h * c)
}

fn svg_doc(w: f32, h: f32, px: f32, body: &str) -> String {
	format!(
		r#"<svg xmlns="http://www.w3.org/2000/svg" width="{pw}" height="{ph}" viewBox="0 0 {w} {h}">{body}</svg>"#,
		pw = (w * px).ceil().max(1.),
		ph = (h * px).ceil().max(1.),
	)
}

/// The svg of a lettered text whose width is `text_w`, and its size.
pub fn lettered(
	text: &str,
	text_w: f32,
	l: &Letters,
	px: f32,
) -> (String, f32, f32) {
	let (bw, bh) = match l.sticker {
		Some(s) => (
			text_w + 2. * (s.pad_x + s.border),
			l.size + 2. * (s.pad_y + s.border),
		),
		None => (text_w + 2. * l.stroke, l.size + 2. * l.stroke),
	};
	// the shadow sticks out at the bottom right
	let (w, h) = turned(bw + l.shadow, bh + l.shadow, l.angle);
	let (cx, cy) = (w / 2., h / 2.);
	// the box without its shadow, centred
	let (x0, y0) = (cx - (bw + l.shadow) / 2., cy - (bh + l.shadow) / 2.);
	let mut body =
		format!(r#"<g transform="rotate({a} {cx} {cy})">"#, a = l.angle);
	match l.sticker {
		Some(s) => {
			let rect = |dx: f32, fill: u32| {
				format!(
					r#"<rect x="{x}" y="{y}" width="{rw}" height="{rh}" rx="{r}" fill="{fill}" stroke="{ink}" stroke-width="{b}"/>"#,
					x = x0 + s.border / 2. + dx,
					y = y0 + s.border / 2. + dx,
					rw = bw - s.border,
					rh = bh - s.border,
					r = s.radius,
					fill = hex(fill),
					ink = hex(INK),
					b = s.border,
				)
			};
			if l.shadow > 0. {
				body += &rect(l.shadow, INK);
			}
			body += &rect(0., s.bg);
			let plain = Letters { shadow: 0., ..*l };
			body += &letters_svg(text, &plain, x0 + bw / 2., y0 + bh / 2.);
		}
		None => body += &letters_svg(text, l, x0 + bw / 2., y0 + bh / 2.),
	}
	body += "</g>";
	(svg_doc(w, h, px, &body), w, h)
}

/// The points of a comic burst: 16 jagged spikes in a `w` x `h` box,
/// `inset` design px inside the outer edge (the burst of the web app).
fn star(w: f32, h: f32, outer: f32, inner: f32, inset: f32) -> String {
	const JITTER: [f32; 12] = [
		1., 0.93, 1.06, 0.9, 1.02, 0.97, 1.08, 0.94, 1., 1.04, 0.92, 1.05,
	];
	let (cx, cy) = (w / 2., h / 2.);
	let squash = h / w;
	(0..32)
		.map(|k| {
			let a = 0.1 + PI * k as f32 / 16.;
			let r = if k % 2 == 0 { outer } else { inner } * w
				- inset * if k % 2 == 0 { 1. } else { 0.85 };
			let r = r * JITTER[k % 12];
			format!("{},{}", cx + r * a.cos(), cy + r * a.sin() * squash)
		})
		.collect::<Vec<_>>()
		.join(" ")
}

/// A burst (ink edge, orange, yellow middle) in a `w` x `h` box.
fn burst_body(w: f32, h: f32) -> String {
	let k = w / 1000.;
	format!(
		r#"<polygon points="{a}" fill="{ink}"/><polygon points="{b}" fill="{orange}"/><polygon points="{c}" fill="{yellow}"/>"#,
		a = star(w, h, 0.49, 0.36, 0.),
		b = star(w, h, 0.49, 0.36, 13. * k),
		c = star(w, h, 0.40, 0.31, 0.),
		ink = hex(INK),
		orange = hex(0xf0502b),
		yellow = hex(YELLOW),
	)
}

/// A pattern of dots like a print's halftone, over a rounded panel.
fn dots_svg(w: f32, h: f32, radius: f32, fill: u32, alpha: f32) -> String {
	let dots: String = [(0., 0.), (28., 0.), (0., 28.), (28., 28.), (14., 14.)]
		.iter()
		.map(|(x, y)| {
			format!(
				r#"<circle cx="{x}" cy="{y}" r="3.6" fill-opacity="{alpha}"/>"#
			)
		})
		.collect();
	format!(
		r#"<defs><pattern id="d" width="28" height="28" patternUnits="userSpaceOnUse">{dots}</pattern></defs><rect width="{w}" height="{h}" rx="{radius}" fill="{f}"/><rect width="{w}" height="{h}" rx="{radius}" fill="url(#d)"/>"#,
		f = hex(fill),
	)
}

impl Device {
	fn art(
		&mut self,
		key: String,
		window: &Window,
		make: impl FnOnce(f32) -> (String, f32, f32),
	) -> Art {
		let px_per = scale() * window.scale_factor();
		let key = (key, px_per.to_bits());
		if let Some(a) = self.art.get(&key) {
			return a.clone();
		}
		// rests and names change all the time
		if self.art.len() > 400 {
			self.art.clear();
		}
		let (svg, w, h) = make(px_per);
		let a = Art {
			image: Arc::new(Image::from_bytes(
				ImageFormat::SVG,
				svg.into_bytes(),
			)),
			w,
			h,
		};
		self.art.insert(key, a.clone());
		a
	}

	/// The width of a text in a font, design px.
	fn text_width(
		text: &str,
		family: &'static str,
		size: f32,
		window: &Window,
	) -> f32 {
		let run = TextRun {
			len: text.len(),
			font: font(family),
			color: gpui::black(),
			background_color: None,
			underline: None,
			strikethrough: None,
		};
		f32::from(
			window
				.text_system()
				.shape_line(
					SharedString::from(text.to_string()),
					px(size),
					&[run],
					None,
				)
				.width(),
		)
	}

	/// A text lettered like a comic.
	pub fn letters(&mut self, text: &str, l: &Letters, window: &Window) -> Art {
		let key = format!(
			"t|{text}|{}|{}|{}|{}|{}|{}|{:?}",
			l.font,
			l.size,
			l.fill,
			l.stroke,
			l.shadow,
			l.angle,
			l.sticker.map(|s| (
				s.bg,
				s.border.to_bits(),
				s.pad_x.to_bits(),
				s.pad_y.to_bits()
			))
		);
		// shaping only on a miss: this runs for every lettering each frame
		self.art(key, window, |px| {
			let text_w = Self::text_width(text, l.font, l.size, window);
			lettered(text, text_w, l, px)
		})
	}

	/// A comic burst in a `w` x `h` box, turned by `angle`. Lettering
	/// goes on top as its own art (`burst_letters`), so the shape is made
	/// once.
	pub fn burst_art(
		&mut self,
		w: f32,
		h: f32,
		angle: f32,
		window: &Window,
	) -> Art {
		let key = format!("b|{w}|{h}|{angle}");
		self.art(key, window, |px| {
			let (tw, th) = turned(w, h, angle);
			let (cx, cy) = (tw / 2., th / 2.);
			let body = format!(
				r#"<g transform="rotate({angle} {cx} {cy}) translate({x} {y})">{b}</g>"#,
				x = (tw - w) / 2.,
				y = (th - h) / 2.,
				b = burst_body(w, h),
			);
			(svg_doc(tw, th, px, &body), tw, th)
		})
	}

	/// Lettering for a burst turned by the same angle, and where its
	/// middle goes from the burst's middle: a bit below, like the padding
	/// in the web app.
	pub fn burst_letters(
		&mut self,
		text: &str,
		l: &Letters,
		window: &Window,
	) -> (Art, (f32, f32)) {
		let art = self.letters(text, l, window);
		let down = l.size * 0.08;
		let a = l.angle.to_radians();
		(art, (-a.sin() * down, a.cos() * down))
	}

	/// Halftone dots over `fill` for a big area: tiles of one small svg,
	/// cut off at the area's edge.
	pub fn dots_area(
		&mut self,
		w: f32,
		h: f32,
		fill: u32,
		alpha: f32,
		window: &Window,
	) -> Div {
		// a multiple of the pattern, so the tiles join
		const TILE: f32 = 280.;
		let tile = self.dots(TILE, TILE, 0., fill, alpha, window);
		let mut area = div()
			.absolute()
			.top_0()
			.left_0()
			.w(u(w))
			.h(u(h))
			.overflow_hidden()
			.bg(rgb(fill));
		for row in 0..(h / TILE).ceil() as usize {
			for col in 0..(w / TILE).ceil() as usize {
				area = area.child(
					tile.view()
						.absolute()
						.left(u(col as f32 * TILE))
						.top(u(row as f32 * TILE)),
				);
			}
		}
		area
	}

	/// A round badge of the home screen: the game in big numbers and a
	/// small line, turned, with its hard shadow.
	pub fn badge(
		&mut self,
		game: &str,
		sub: &str,
		bg: u32,
		angle: f32,
		window: &Window,
	) -> Art {
		const SIZE: f32 = 312.;
		const SHADOW: f32 = 12.;
		let key = format!("c|{game}|{sub}|{bg}|{angle}");
		self.art(key, window, |px| {
			let w = SIZE + SHADOW;
			let c = SIZE / 2.;
			let num = Letters::number(170., INK, 0., 0.);
			let body = format!(
				r#"<circle cx="{cs}" cy="{cs}" r="{r}" fill="{ink}"/><circle cx="{c}" cy="{c}" r="{r}" fill="{bg}" stroke="{ink}" stroke-width="8"/><g transform="rotate({angle} {c} {c})">{n}<text x="{c}" y="{sy}" text-anchor="middle" font-family="{font}" font-weight="900" font-size="26" letter-spacing="2.6" fill="{ink}">{sub}</text></g>"#,
				cs = c + SHADOW,
				r = c - 4.,
				ink = hex(INK),
				bg = hex(bg),
				n = letters_svg(game, &num, c, c - 14.),
				sy = c + 92.,
				font = FONT,
				sub = escape(sub),
			);
			(svg_doc(w, w, px, &body), w, w)
		})
	}

	/// A panel with halftone dots, `w` x `h` design px.
	pub fn dots(
		&mut self,
		w: f32,
		h: f32,
		radius: f32,
		fill: u32,
		alpha: f32,
		window: &Window,
	) -> Art {
		let key = format!("d|{w}|{h}|{radius}|{fill}|{alpha}");
		self.art(key, window, |px| {
			(
				svg_doc(w, h, px, &dots_svg(w, h, radius, fill, alpha)),
				w,
				h,
			)
		})
	}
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
	fn lettered_size() {
		let l = Letters::shout(100., 0xffffff, 5., 10.);
		let (s, w, h) = lettered("A<B", 50., &l, 2.);
		// the text, the outline on both sides and the shadow
		assert_eq!((w, h), (70., 120.));
		assert!(s.contains("A&lt;B"));
		assert!(s.contains(r#"width="140""#));
	}

	#[test]
	fn escapes_names() {
		assert_eq!(escape("A&B\u{1}<C>"), "A&amp;B&lt;C&gt;");
	}

	#[test]
	fn sticker_size() {
		let l = Letters::shout(100., 0, 0., 0.).on(Sticker {
			bg: 0xffffff,
			border: 5.,
			pad_x: 10.,
			pad_y: 10.,
			radius: 0.,
		});
		let (_, w, h) = lettered("A", 50., &l, 1.);
		assert_eq!((w, h), (80., 130.));
	}
}
