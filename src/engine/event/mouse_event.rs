use std::fmt;

use super::{Event, EventCategory, EventType};
use crate::core::MouseCode;

const MOUSE_FLAGS: i32 = EventCategory::Mouse.value() | EventCategory::Input.value();
const BUTTON_FLAGS: i32 = MOUSE_FLAGS | EventCategory::MouseButton.value();

macro_rules! mouse_event {
    ($event:ident, $type:ident, $flags:expr, |$e:ident| $($text:tt)+) => {
        impl Event for $event {
            fn event_type(&self) -> EventType {
                EventType::$type
            }

            fn category_flags(&self) -> i32 {
                $flags
            }

            fn name(&self) -> &'static str {
                stringify!($type)
            }
        }

        impl fmt::Display for $event {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let $e = self;
                write!(f, "{}: ", self.name())?;
                write!(f, $($text)+)
            }
        }
    };
}

pub struct MouseButtonPressedEvent {
    pub button: MouseCode,
}

pub struct MouseButtonReleasedEvent {
    pub button: MouseCode,
}

pub struct MouseMovedEvent {
    pub x: f32,
    pub y: f32,
}

pub struct MouseScrolledEvent {
    pub offset_x: f32,
    pub offset_y: f32,
}

mouse_event!(MouseButtonPressedEvent, MouseButtonPressed, BUTTON_FLAGS, |e| "{:?}", e.button);
mouse_event!(MouseButtonReleasedEvent, MouseButtonReleased, BUTTON_FLAGS, |e| "{:?}", e.button);
mouse_event!(MouseMovedEvent, MouseMoved, MOUSE_FLAGS, |e| "{}, {}", e.x, e.y);
mouse_event!(MouseScrolledEvent, MouseScrolled, MOUSE_FLAGS, |e| "{}, {}", e.offset_x, e.offset_y);
