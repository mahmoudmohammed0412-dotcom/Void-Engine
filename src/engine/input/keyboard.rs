use super::buttons::Buttons;
use crate::core::KeyCode;

const KEY_COUNT: usize = 349;
/// Shift, Ctrl, Alt and the Windows key, left and right.
const MODIFIERS: std::ops::RangeInclusive<usize> =
    KeyCode::LeftShift as usize..=KeyCode::RightSuper as usize;

#[derive(Default)]
pub struct Input {
    keys: Buttons<KEY_COUNT>,
}

impl Input {
    pub fn key_callback(&mut self, key: i32, down: bool) {
        self.keys.set(key, down);
    }

    /// Called at the end of the frame, before the new events are read.
    pub fn update(&mut self) {
        self.keys.update();
    }

    pub fn release_all(&mut self) {
        self.keys.release_all();
    }

    pub fn is_key_down(&self, key: KeyCode) -> bool {
        self.keys.is_down(key as usize)
    }

    pub fn is_key_pressed(&self, key: KeyCode) -> bool {
        self.keys.is_pressed(key as usize)
    }

    /// Not for keys such as Ctrl, which do nothing alone.
    pub fn is_any_key_pressed(&self) -> bool {
        (0..KEY_COUNT).any(|key| !MODIFIERS.contains(&key) && self.keys.is_pressed(key))
    }

    pub fn is_key_released(&self, key: KeyCode) -> bool {
        self.keys.is_released(key as usize)
    }
}
