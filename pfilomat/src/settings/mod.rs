use gpui::{Context, IntoElement, Render, Window, div};

pub struct SettingsView {}

impl Render for SettingsView {
	fn render(
		&mut self,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> impl IntoElement {
		div()
	}
}
