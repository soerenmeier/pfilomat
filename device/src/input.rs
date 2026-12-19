//! The guest's name as gpui text input: the Surface's on-screen keyboard
//! (gliss, text-input-v3) only comes up while a focused element has an
//! input handler. Text is only appended, the field has no cursor; enter
//! and backspace come as key events (`Device::key_down`).

use std::ops::Range;

use gpui::{
	Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window,
};

use crate::app::Device;

impl EntityInputHandler for Device {
	fn text_for_range(
		&mut self,
		range: Range<usize>,
		adjusted: &mut Option<Range<usize>>,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> Option<String> {
		let utf16: Vec<u16> = self.field.encode_utf16().collect();
		let end = range.end.min(utf16.len());
		let range = range.start.min(end)..end;
		*adjusted = Some(range.clone());
		Some(String::from_utf16_lossy(&utf16[range]))
	}

	fn selected_text_range(
		&mut self,
		_ignore_disabled_input: bool,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> Option<UTF16Selection> {
		// the caret is always at the end
		let end = self.field.encode_utf16().count();
		Some(UTF16Selection {
			range: end..end,
			reversed: false,
		})
	}

	fn marked_text_range(
		&self,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> Option<Range<usize>> {
		None
	}

	fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

	fn replace_text_in_range(
		&mut self,
		_range: Option<Range<usize>>,
		text: &str,
		_window: &mut Window,
		cx: &mut Context<Self>,
	) {
		self.type_text(text, cx);
	}

	/// No text being composed is shown, the committed text comes after it
	fn replace_and_mark_text_in_range(
		&mut self,
		_range: Option<Range<usize>>,
		_text: &str,
		_selected: Option<Range<usize>>,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) {
	}

	fn bounds_for_range(
		&mut self,
		_range: Range<usize>,
		element_bounds: Bounds<Pixels>,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> Option<Bounds<Pixels>> {
		Some(element_bounds)
	}

	fn character_index_for_point(
		&mut self,
		_point: Point<Pixels>,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> Option<usize> {
		None
	}
}
