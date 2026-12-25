#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EventType {
    None = 0,
    WindowClose = 1,
    WindowResize = 2,
    WindowFocus = 3,
    WindowLostFocus = 4,
    WindowMoved = 5,
    AppTick = 6,
    AppUpdate = 7,
    AppRender = 8,
    KeyPressed = 9,
    KeyReleased = 10,
    KeyTyped = 11,
    MouseButtonPressed = 12,
    MouseButtonReleased = 13,
    MouseMoved = 14,
    MouseScrolled = 15,
}

/// Bit flags, an event can be in several categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EventCategory {
    None = 0,
    Application = 1,
    Input = 1 << 1,
    Keyboard = 1 << 2,
    Mouse = 1 << 3,
    MouseButton = 1 << 4,
}

impl EventCategory {
    pub const fn value(self) -> i32 {
        self as i32
    }
}
