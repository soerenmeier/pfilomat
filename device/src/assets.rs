//! The poster, the icons and the fonts are part of the binary.

use std::borrow::Cow;

use gpui::{App, AssetSource, Result, SharedString};

pub struct Assets;

const fn icon(path: &'static str) -> &'static [u8] {
	path.as_bytes()
}

const FILES: &[(&str, &[u8])] = &[
	("poster.jpg", include_bytes!("../assets/poster.jpg")),
	(
		"poster-land.jpg",
		include_bytes!("../assets/poster-land.jpg"),
	),
	(
		"icons/back.svg",
		icon(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M20 11H7.8l5.6-5.6L12 4l-8 8 8 8 1.4-1.4L7.8 13H20z"/></svg>"#,
		),
	),
	(
		"icons/home.svg",
		icon(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 3 2 12h3v8h6v-6h2v6h6v-8h3z"/></svg>"#,
		),
	),
	(
		"icons/undo.svg",
		icon(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12.5 8c-2.6 0-5 1-6.9 2.6L2 7v9h9l-3.6-3.6A8 8 0 0 1 20.1 16l2.4-.8A10.5 10.5 0 0 0 12.5 8z"/></svg>"#,
		),
	),
	(
		"icons/backspace.svg",
		icon(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M22 3H7c-.69 0-1.23.35-1.59.88L0 12l5.41 8.11c.36.53.9.89 1.59.89h15c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zm-3 12.59L17.59 17 14 13.41 10.41 17 9 15.59 12.59 12 9 8.41 10.41 7 14 10.59 17.59 7 19 8.41 15.41 12 19 15.59z"/></svg>"#,
		),
	),
	(
		"icons/up.svg",
		icon(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M11 20V7.8l-5.6 5.6L4 12l8-8 8 8-1.4 1.4L13 7.8V20z"/></svg>"#,
		),
	),
	(
		"icons/down.svg",
		icon(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M13 4v12.2l5.6-5.6L20 12l-8 8-8-8 1.4-1.4 5.6 5.6V4z"/></svg>"#,
		),
	),
];

/// Archivo for text (static instances of the variable font the web app
/// uses), Luckiest Guy for numbers, Bangers for the shouting words.
const FONTS: &[&[u8]] = &[
	include_bytes!("../assets/fonts/Archivo-400.ttf"),
	include_bytes!("../assets/fonts/Archivo-500.ttf"),
	include_bytes!("../assets/fonts/Archivo-600.ttf"),
	include_bytes!("../assets/fonts/Archivo-700.ttf"),
	include_bytes!("../assets/fonts/Archivo-800.ttf"),
	include_bytes!("../assets/fonts/Archivo-900.ttf"),
	include_bytes!("../assets/fonts/LuckiestGuy.ttf"),
	include_bytes!("../assets/fonts/Bangers.ttf"),
];

impl AssetSource for Assets {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok(FILES
			.iter()
			.find(|(p, _)| *p == path)
			.map(|(_, b)| Cow::Borrowed(*b)))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		Ok(FILES
			.iter()
			.filter(|(p, _)| p.starts_with(path))
			.map(|(p, _)| (*p).into())
			.collect())
	}
}

pub fn add_fonts(cx: &mut App) {
	let fonts = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
	cx.text_system().add_fonts(fonts).expect("fonts");
}
