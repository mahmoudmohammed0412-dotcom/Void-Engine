use glam::{Vec2, Vec4};
use imgui::{TextureId, Ui, sys};

use super::components::{Align, Rect};
use crate::imgui::{TextLine, font_for, has_arabic, measure, split_lines, starts_right};

/// Where the UI of the game is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// In the ImGui window that is open now, such as the Game tab.
    Window,
    /// On the whole screen, behind the ImGui windows.
    Background,
}

/// Draws with ImGui. imgui-rs has no text in another size, so this uses the C functions.
pub(super) struct Painter<'ui> {
    list: *mut sys::ImDrawList,
    /// The list is valid as long as the frame.
    _ui: &'ui Ui,
}

fn point(value: Vec2) -> sys::ImVec2 {
    sys::ImVec2::new(value.x, value.y)
}

fn pack(color: Vec4) -> u32 {
    let [x, y, z, w] = color.clamp(Vec4::ZERO, Vec4::ONE).to_array();
    unsafe { sys::igColorConvertFloat4ToU32(sys::ImVec4::new(x, y, z, w)) }
}

/// How much space the text takes when a line is not longer than `width`.
pub(super) fn text_size(text: &str, size: f32, width: f32) -> Vec2 {
    let has_ui = unsafe { !sys::igGetCurrentContext().is_null() };
    let font = if has_ui { font_for(size) } else { std::ptr::null_mut() };
    if font.is_null() || size < 1.0 {
        return Vec2::ZERO;
    }
    let lines = split_lines(font, text, size, width);
    let longest = lines.iter().map(|line| measure(font, line, size)).fold(0.0, f32::max);
    // one more pixel, so that rounding never breaks a line
    Vec2::new(longest.ceil() + 1.0, lines.len() as f32 * size)
}

impl<'ui> Painter<'ui> {
    pub fn new(ui: &'ui Ui, layer: Layer) -> Self {
        let list = unsafe {
            match layer {
                Layer::Window => sys::igGetWindowDrawList(),
                Layer::Background => sys::igGetBackgroundDrawList_Nil(),
            }
        };
        Self { list, _ui: ui }
    }

    /// Nothing outside `rect` is drawn.
    pub fn clip(&self, rect: Rect, draw: impl FnOnce()) {
        unsafe { sys::ImDrawList_PushClipRect(self.list, point(rect.min), point(rect.max), true) };
        draw();
        unsafe { sys::ImDrawList_PopClipRect(self.list) };
    }

    pub fn rect(&self, rect: Rect, color: Vec4, rounding: f32) {
        let (min, max) = (point(rect.min), point(rect.max));
        unsafe { sys::ImDrawList_AddRectFilled(self.list, min, max, pack(color), rounding, 0) };
    }

    /// A line around `rect`.
    pub fn frame(&self, rect: Rect, color: Vec4, rounding: f32, width: f32) {
        let (min, max) = (point(rect.min), point(rect.max));
        unsafe {
            sys::ImDrawList_AddRect(self.list, min, max, pack(color), rounding, 0, width);
        }
    }

    pub fn image(&self, rect: Rect, texture: u32, color: Vec4, rounding: f32) {
        unsafe {
            sys::ImDrawList_AddImageRounded(
                self.list,
                TextureId::new(texture as usize).id() as sys::ImTextureID,
                point(rect.min),
                point(rect.max),
                // pictures are loaded upside down for OpenGL
                sys::ImVec2::new(0.0, 1.0),
                sys::ImVec2::new(1.0, 0.0),
                pack(color),
                rounding,
                0,
            );
        }
    }

    /// In the middle of `rect` from top to bottom. `shadow` is how far it goes.
    pub fn text(
        &self,
        rect: Rect,
        text: &str,
        size: f32,
        color: Vec4,
        align: Align,
        shadow: Option<f32>,
    ) {
        let font = font_for(size);
        if font.is_null() || size < 1.0 {
            return;
        }
        let lines = split_lines(font, text, size, rect.size().x);
        let mut y = (rect.min.y + rect.max.y - lines.len() as f32 * size) / 2.0;
        for line in lines {
            let free = rect.size().x - measure(font, line, size);
            let x = rect.min.x
                + match align {
                    Align::Left => 0.0,
                    Align::Center => free / 2.0,
                    Align::Right => free,
                };
            let place = Vec2::new(x, y).floor();
            if let Some(distance) = shadow {
                let dark = Vec4::new(0.0, 0.0, 0.0, color.w * 0.6);
                self.line(font, text, line, size, place + distance, dark);
            }
            self.line(font, text, line, size, place, color);
            y += size;
        }
    }

    /// `line` is a part of `text`.
    fn line(
        &self,
        font: *mut sys::ImFont,
        text: &str,
        line: &str,
        size: f32,
        place: Vec2,
        color: Vec4,
    ) {
        if has_arabic(line) {
            // the whole paragraph has one direction, not every line of it
            let start = line.as_ptr() as usize - text.as_ptr() as usize;
            let paragraph = text[..start].rfind('\n').map_or(0, |end| end + 1);
            let letters: Vec<_> = line.chars().collect();
            let rtl = starts_right(text[paragraph..].chars());
            TextLine::new(font, size, &letters, rtl).draw(self.list, place, pack(color));
            return;
        }
        let range = line.as_bytes().as_ptr_range();
        unsafe {
            sys::ImDrawList_AddText_FontPtr(
                self.list,
                font,
                size,
                point(place),
                pack(color),
                range.start.cast(),
                range.end.cast(),
                0.0,
                std::ptr::null(),
            );
        }
    }
}
