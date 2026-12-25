use super::buttons::Buttons;
use crate::core::MouseCode;

const BUTTON_COUNT: usize = 8;

pub struct Mouse {
    buttons: Buttons<BUTTON_COUNT>,
    x: f64,
    y: f64,
    delta_x: f64,
    delta_y: f64,
    first_mouse: bool,
    cursor_visible: bool,
}

impl Default for Mouse {
    fn default() -> Self {
        Self {
            buttons: Buttons::default(),
            x: 0.0,
            y: 0.0,
            delta_x: 0.0,
            delta_y: 0.0,
            first_mouse: true,
            cursor_visible: true,
        }
    }
}

impl Mouse {
    pub fn button_callback(&mut self, button: i32, down: bool) {
        self.buttons.set(button, down);
    }

    pub fn cursor_pos_callback(&mut self, x: f64, y: f64) {
        // while the cursor is free it belongs to the UI, not to the camera
        if !self.first_mouse && !self.cursor_visible {
            // several events can arrive in one frame, so add them up
            self.delta_x += x - self.x;
            self.delta_y += y - self.y;
        }
        self.first_mouse = false;
        self.x = x;
        self.y = y;
    }

    /// Called at the end of the frame, before the new events are read.
    pub fn update(&mut self) {
        self.buttons.update();
        self.delta_x = 0.0;
        self.delta_y = 0.0;
    }

    pub fn release_all(&mut self) {
        self.buttons.release_all();
    }

    pub fn is_button_down(&self, button: MouseCode) -> bool {
        self.buttons.is_down(button.value() as usize)
    }

    pub fn is_button_pressed(&self, button: MouseCode) -> bool {
        self.buttons.is_pressed(button.value() as usize)
    }

    pub fn is_button_released(&self, button: MouseCode) -> bool {
        self.buttons.is_released(button.value() as usize)
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    pub fn delta_x(&self) -> f32 {
        self.delta_x as f32
    }

    pub fn delta_y(&self) -> f32 {
        self.delta_y as f32
    }

    /// The window applies the change at the end of the frame.
    pub fn show_cursor(&mut self) {
        self.set_cursor_visible(true);
    }

    pub fn hide_cursor(&mut self) {
        self.set_cursor_visible(false);
    }

    pub fn toggle_cursor(&mut self) {
        self.set_cursor_visible(!self.cursor_visible);
    }

    fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor_visible = visible;
        self.delta_x = 0.0;
        self.delta_y = 0.0;
        // the cursor can jump when its mode changes, ignore that jump
        self.first_mouse = true;
    }

    pub fn is_cursor_visible(&self) -> bool {
        self.cursor_visible
    }
}
