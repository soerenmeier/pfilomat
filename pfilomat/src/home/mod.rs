use gpui::{Context, IntoElement, Render, Window, div};

pub struct HomeView {}

impl Render for HomeView {
	fn render(
		&mut self,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> impl IntoElement {
		div()
	}
}
