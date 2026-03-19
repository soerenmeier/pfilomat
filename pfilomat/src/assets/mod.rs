use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub struct Assets {}

impl Assets {
	pub fn new() -> Self {
		Self {}
	}
}

const ASSETS: &[(&str, &[u8])] =
	&[("background.png", include_bytes!("background.png"))];

impl AssetSource for Assets {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		let Some(path) = path.strip_prefix("assets/") else {
			return Ok(None);
		};

		Ok(ASSETS
			.iter()
			.find(|(p, _)| *p == path)
			.map(|(_, data)| Cow::Borrowed(*data)))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		// todo this function is not used
		eprintln!("list {path}");

		if path != "" {
			return Ok(vec![]);
		}

		Ok(ASSETS
			.iter()
			.map(|(p, _)| SharedString::new_static(p))
			.collect())
	}
}
