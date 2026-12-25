mod event_dispatcher;
mod event_type;
mod key_event;
mod mouse_event;

use std::any::Any;

pub use event_dispatcher::EventDispatcher;
pub use event_type::{EventCategory, EventType};
pub use key_event::{KeyPressedEvent, KeyReleasedEvent, KeyTypedEvent};
pub use mouse_event::{
    MouseButtonPressedEvent, MouseButtonReleasedEvent, MouseMovedEvent, MouseScrolledEvent,
};

pub trait Event: Any + std::fmt::Display {
    fn event_type(&self) -> EventType;
    fn category_flags(&self) -> i32;
    fn name(&self) -> &'static str;

    fn is_in_category(&self, category: EventCategory) -> bool {
        self.category_flags() & category.value() != 0
    }
}
