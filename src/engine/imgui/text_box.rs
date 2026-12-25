use std::cell::Cell;

use glam::Vec2;
use imgui::{MouseButton, StyleColor, Ui, sys};

use super::arabic::{has_arabic, starts_right};
use super::text_line::TextLine;

thread_local! {
    /// The cursor is in a line that goes from right to left.
    static CURSOR_IN_RTL: Cell<bool> = const { Cell::new(false) };
}

/// The left arrow key goes to the next letter there, and ImGui does not know it.
/// Every frame has to say it again.
pub(super) fn take_cursor_in_rtl() -> bool {
    CURSOR_IN_RTL.take()
}

pub(super) fn cursor_in_rtl() -> bool {
    CURSOR_IN_RTL.get()
}

/// Shows the text box that `draw` makes. ImGui still does the typing, but when there are
/// Arabic letters its own text is invisible and this draws them, the cursor and the selection.
pub fn text_box(ui: &Ui, text: &mut String, draw: impl FnOnce(&Ui, &mut String) -> bool) -> bool {
    if !has_arabic(text) {
        return draw(ui, text);
    }
    let colors = [StyleColor::Text, StyleColor::TextSelectedBg].map(|color| ui.style_color(color));
    let changed = {
        let _text = ui.push_style_color(StyleColor::Text, [0.0; 4]);
        let _selection = ui.push_style_color(StyleColor::TextSelectedBg, [0.0; 4]);
        draw(ui, text)
    };
    draw_text(ui, text, colors.map(imgui::ImColor32::from).map(u32::from));
    changed
}

/// The window inside a text box with many lines.
fn inner_window(min: Vec2) -> Option<&'static sys::ImGuiWindow> {
    let window = unsafe {
        let children = &(*sys::igGetCurrentWindow()).DC.ChildWindows;
        let last = usize::try_from(children.Size).ok()?.checked_sub(1)?;
        (*children.Data.add(last)).as_ref()?
    };
    let is_here = Vec2::new(window.Pos.x, window.Pos.y).distance(min) < 1.0;
    (is_here && window.Active && !window.Hidden).then_some(window)
}

fn draw_text(ui: &Ui, text: &str, [color, selection_color]: [u32; 2]) {
    let min = Vec2::from(ui.item_rect_min());
    let mut max = Vec2::from(ui.item_rect_max());
    let padding = Vec2::from(ui.clone_style().frame_padding);
    let height = ui.current_font_size();
    let mut list = unsafe { sys::igGetWindowDrawList() };
    let mut top = min.y + padding.y;
    if let Some(window) = inner_window(min) {
        list = window.DrawList;
        top -= window.Scroll.y;
        max.x -= window.ScrollbarSizes.x;
    }
    let (left, right) = (min.x + padding.x, max.x - padding.x);

    let state = unsafe {
        let id = sys::igGetItemID();
        let is_active = id != 0 && sys::igGetActiveID() == id;
        is_active.then(|| sys::igGetInputTextState(id).as_mut()).flatten()
    };
    // the state is newer than `text` in some frames
    let letters: Vec<char> = match &state {
        Some(state) => {
            let length = state.CurLenW.clamp(0, state.TextW.Size) as usize;
            let letters = unsafe { std::slice::from_raw_parts(state.TextW.Data, length) };
            letters.iter().map(|c| char::from_u32(*c).unwrap_or('?')).collect()
        }
        None => text.chars().collect(),
    };

    // the first letter of each line, and its shapes
    let font = unsafe { sys::igGetFont() };
    let mut lines = Vec::new();
    let mut start = 0;
    for line in letters.split(|letter| *letter == '\n') {
        lines.push((start, line.len(), {
            TextLine::new(font, height, line, starts_right(line.iter().copied()))
        }));
        start += line.len() + 1;
    }
    let line_of = |letter: usize| lines.partition_point(|(start, ..)| *start <= letter) - 1;
    let cursor = state.as_ref().map(|state| (state.Stb.cursor.max(0) as usize).min(letters.len()));
    let left_of = |index: usize| {
        let (start, _, line) = &lines[index];
        let mut x = if line.is_rtl() { right - line.width() } else { left };
        // a long line moves, so the cursor stays in the box
        if let Some(cursor) = cursor.filter(|cursor| line_of(*cursor) == index) {
            let place = x + line.cursor(cursor - start);
            x += place.clamp(left, right.max(left)) - place;
        }
        x
    };

    let point = |x: f32, y: f32| sys::ImVec2::new(x, y);
    unsafe {
        sys::ImDrawList_PushClipRect(list, point(min.x, min.y), point(max.x, max.y), true);
    }
    let selection = state.as_ref().map(|state| {
        let (a, b) = (state.Stb.select_start.max(0), state.Stb.select_end.max(0));
        (a.min(b) as usize, a.max(b) as usize)
    });
    for (index, (start, length, line)) in lines.iter().enumerate() {
        let y = top + index as f32 * height;
        if y > max.y || y + height < min.y {
            continue;
        }
        let x = left_of(index);
        if let Some((from, to)) = selection {
            let inside = |letter: usize| letter.saturating_sub(*start).min(*length);
            for (from, to) in line.parts(inside(from), inside(to)) {
                let (a, b) = (point(x + from, y), point(x + to, y + height));
                unsafe { sys::ImDrawList_AddRectFilled(list, a, b, selection_color, 0.0, 0) };
            }
        }
        line.draw(list, Vec2::new(x, y), color);
    }
    if let (Some(state), Some(cursor)) = (state, cursor) {
        let index = line_of(cursor);
        let (start, _, line) = &lines[index];
        let x = (left_of(index) + line.cursor(cursor - start)).floor();
        let y = top + index as f32 * height;
        // it blinks like the one of ImGui
        if state.CursorAnim <= 0.0 || state.CursorAnim % 1.2 <= 0.8 {
            let (a, b) = (point(x, y + 1.0), point(x, y + height - 1.0));
            unsafe { sys::ImDrawList_AddLine(list, a, b, color, 1.0) };
        }
        CURSOR_IN_RTL.set(line.is_rtl());

        // ImGui looked for the letter under the mouse in its own, invisible text
        let mouse = Vec2::from(ui.io().mouse_pos);
        let clicked = ui.is_mouse_clicked(MouseButton::Left);
        let moved = ui.is_mouse_down(MouseButton::Left) && ui.io().mouse_delta != [0.0; 2];
        let is_double = ui.is_mouse_double_clicked(MouseButton::Left);
        if (clicked || moved) && !is_double && !state.SelectedAllMouseLock {
            let index = ((mouse.y - top) / height).max(0.0) as usize;
            let index = index.min(lines.len() - 1);
            let (start, length, line) = &lines[index];
            let letter = start + line.letters_at(mouse.x - left_of(index)).min(*length);
            state.Stb.cursor = letter as i32;
            state.Stb.select_end = letter as i32;
            if clicked {
                state.Stb.select_start = letter as i32;
            }
        }
    }
    unsafe { sys::ImDrawList_PopClipRect(list) };
}
