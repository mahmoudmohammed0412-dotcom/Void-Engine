use std::fmt;

use super::{Event, EventCategory, EventType};
use crate::core::KeyCode;

const KEY_FLAGS: i32 = EventCategory::Keyboard.value() | EventCategory::Input.value();

macro_rules! key_event {
    ($event:ident, $type:ident) => {
        impl Event for $event {
            fn event_type(&self) -> EventType {
                EventType::$type
            }

            fn category_flags(&self) -> i32 {
                KEY_FLAGS
            }

            fn name(&self) -> &'static str {
                stringify!($type)
            }
        }

        impl fmt::Display for $event {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{} : {}", self.name(), self.key_code.key())
            }
        }
    };
}

pub struct KeyPressedEvent {
    pub key_code: KeyCode,
    pub is_repeat: bool,
}

impl KeyPressedEvent {
    pub fn new(key_code: KeyCode, is_repeat: bool) -> Self {
        Self { key_code, is_repeat }
    }
}

pub struct KeyReleasedEvent {
    pub key_code: KeyCode,
}

pub struct KeyTypedEvent {
    pub key_code: KeyCode,
}

key_event!(KeyPressedEvent, KeyPressed);
key_event!(KeyReleasedEvent, KeyReleased);
key_event!(KeyTypedEvent, KeyTyped);
