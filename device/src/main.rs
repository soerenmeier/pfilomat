//! Pfilomat at the board: the scores are typed on a portrait touch screen
//! next to the dartboard, every input goes to the server. The native
//! version of `app/` (the web app), with gpui.

mod app;
mod assets;
mod config;
mod dev;
mod game;
mod home;
mod model;
mod net;
mod setup;
mod sheets;
mod stamp;
mod theme;
mod ui;
mod won;

use gpui::{
	App, AppContext, Bounds, WindowBounds, WindowOptions, point, px, size,
};

use crate::app::Device;
use crate::net::Net;
use crate::theme::{DESIGN_HEIGHT, DESIGN_WIDTH};

/// Waits up to 30 s for the compositor's socket: at boot the service can
/// start before the compositor listens, gpui then panics.
fn wait_for_wayland() {
	let (Ok(dir), Ok(name)) = (
		std::env::var("XDG_RUNTIME_DIR"),
		std::env::var("WAYLAND_DISPLAY"),
	) else {
		return;
	};
	let socket = std::path::Path::new(&dir).join(name);
	for _ in 0..300 {
		if socket.exists() {
			return;
		}
		std::thread::sleep(std::time::Duration::from_millis(100));
	}
	eprintln!("no wayland socket at {}", socket.display());
}

fn main() {
	wait_for_wayland();
	let net = Net::new(config::server(), config::key());
	gpui_platform::application()
		.with_assets(assets::Assets)
		.run(move |cx: &mut App| {
			assets::add_fonts(cx);
			cx.on_window_closed(|cx, _| cx.quit()).detach();
			let options = WindowOptions {
				titlebar: None,
				app_id: Some("pfilomat".into()),
				// a debug build gets a window of the design's size on a
				// desktop, the device's compositor shows it fullscreen
				window_bounds: cfg!(debug_assertions).then(|| {
					WindowBounds::Windowed(Bounds {
						origin: point(px(0.), px(0.)),
						size: size(px(DESIGN_WIDTH), px(DESIGN_HEIGHT)),
					})
				}),
				..Default::default()
			};
			cx.open_window(options, move |window, cx| {
				let view = cx.new(|cx| Device::new(net, cx));
				let focus = view.read(cx).focus.clone();
				window.focus(&focus, cx);
				view
			})
			.detach();
		});
}
