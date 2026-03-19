mod assets;
mod gpui_tokio;
mod home;
mod settings;
mod utils;

use std::path::Path;

use gpui::{
	App, Application, AsyncApp, Context, Entity, Window, div, img, prelude::*,
	px, rems, rgb,
};

use crate::{
	assets::Assets, gpui_tokio::Tokio, home::HomeView, settings::SettingsView,
};

#[cfg(debug_assertions)]
const SCALE: f32 = 2.0;
#[cfg(not(debug_assertions))]
const SCALE: f32 = 1.0;

enum SectionsView {
	Home(HomeView),
	Settings(SettingsView),
}

struct PfilomatView {
	sections: Entity<SectionsView>,
}

impl Render for PfilomatView {
	fn render(
		&mut self,
		_window: &mut Window,
		cx: &mut Context<Self>,
	) -> impl IntoElement {
		div().size_full().bg(rgb(0x366D3F)).child(
			match self.sections.read(cx) {
				SectionsView::Home(home) => home.render(_window, cx),
				SectionsView::Settings(settings) => {
					settings.render(_window, cx)
				}
			},
		)
		// .child(img("assets/background.png").size_full())
	}
}

fn main() {
	Application::new()
		.with_assets(Assets::new())
		.run(|cx: &mut App| {
			gpui_tokio::init(cx);

			// cx.spawn(async move |cx: &mut AsyncApp| {
			// 	loop {
			// 		// spawn on tokio
			// 		let Ok(task) = Tokio::spawn(cx, Scores::load_scores())
			// 		else {
			// 			// if the application has closed let's just close as well
			// 			break;
			// 		};

			// 		let n_scores = task.await.expect("task failed");

			// 		let _ = task_scores.update(cx, |this, cx| {
			// 			*this = match n_scores {
			// 				Ok(sc) => ScoresState::Ok(sc),
			// 				Err(e) => ScoresState::Error(e),
			// 			};
			// 			cx.notify();
			// 		});

			// 		cx.background_executor()
			// 			.timer(Duration::from_secs(60))
			// 			.await;
			// 	}
			// })
			// .detach();

			let num = rems(125.0);

			#[cfg(debug_assertions)]
			let window = gpui::WindowOptions {
				window_bounds: Some(gpui::WindowBounds::Windowed(
					gpui::Bounds::centered(
						None,
						gpui::size(
							gpui::px(1280.0 / SCALE),
							gpui::px(1920.0 / SCALE),
						),
						cx,
					),
				)),
				..Default::default()
			};
			#[cfg(not(debug_assertions))]
			let window = Default::default();

			cx.open_window(window, |window, cx| {
				window.set_rem_size(16.0 / SCALE);

				cx.new(|_| PfilomatView {})
			})
			.unwrap();
		});
}
