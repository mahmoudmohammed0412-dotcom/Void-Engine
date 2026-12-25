use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;

use imgui::{StyleStackToken, StyleVar, Ui, sys};

use super::style;

thread_local! {
    /// How far each fade is, from 0 to 1. The ones at 0 are not in it.
    static FADES: RefCell<HashMap<u32, f32>> = RefCell::new(HashMap::new());
}

/// The number of `name` inside the current window and ids.
pub(super) fn id(name: &str) -> u32 {
    let name = CString::new(name.replace('\0', "")).unwrap_or_default();
    unsafe { sys::igGetID_Str(name.as_ptr()) }
}

pub(super) fn value(id: u32) -> f32 {
    FADES.with_borrow(|fades| fades.get(&id).copied().unwrap_or(0.0))
}

fn step(value: f32, on: bool, delta: f32, time: f32) -> f32 {
    let change = if time > 0.0 { delta / time } else { 1.0 };
    (value + if on { change } else { -change }).clamp(0.0, 1.0)
}

/// Goes to 1 while it is `on`, and back to 0. Once in each frame.
pub(super) fn track(ui: &Ui, id: u32, on: bool) -> f32 {
    let value = step(value(id), on, ui.io().delta_time, style::get().panels.fade);
    FADES.with_borrow_mut(|fades| {
        if value > 0.0 {
            fades.insert(id, value);
        } else {
            fades.remove(&id);
        }
    });
    value
}

pub(super) fn mix(from: [f32; 4], to: [f32; 4], part: f32) -> [f32; 4] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * part)
}

/// Before a popup with this name: it appears softly while the result is alive.
pub(super) fn popup<'ui>(ui: &'ui Ui, name: &str) -> StyleStackToken<'ui> {
    let text = CString::new(name).unwrap_or_default();
    let is_open = unsafe { sys::igIsPopupOpen_Str(text.as_ptr(), 0) };
    // it is gone at once when it closes, so the next time starts at 0 too
    let id = id(name);
    let part = if is_open { track(ui, id, true) } else { 0.0 };
    if !is_open {
        FADES.with_borrow_mut(|fades| fades.remove(&id));
    }
    let alpha = unsafe { ui.style() }.alpha;
    ui.push_style_var(StyleVar::Alpha(alpha * part.max(0.05)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_ends() {
        assert_eq!(step(0.0, true, 0.05, 0.1), 0.5);
        assert_eq!(step(0.8, true, 0.05, 0.1), 1.0);
        assert_eq!(step(0.2, false, 0.05, 0.1), 0.0);
        // no fades at all
        assert_eq!(step(0.0, true, 0.01, 0.0), 1.0);
        assert_eq!(mix([0.0; 4], [1.0; 4], 0.25), [0.25; 4]);
    }
}
