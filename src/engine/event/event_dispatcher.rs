use std::any::Any;

use super::Event;

pub struct EventDispatcher<'a> {
    event: &'a mut dyn Event,
    handled: bool,
}

impl<'a> EventDispatcher<'a> {
    pub fn new(event: &'a mut dyn Event) -> Self {
        Self { event, handled: false }
    }

    /// Runs `fun` only when the event is a `T`. `fun` returns true when it handled the event.
    pub fn dispatch<T: Event>(&mut self, fun: impl FnOnce(&mut T) -> bool) -> bool {
        let event: &mut dyn Any = self.event;
        let Some(event) = event.downcast_mut::<T>() else { return false };
        self.handled |= fun(event);
        true
    }

    pub fn is_handled(&self) -> bool {
        self.handled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::KeyCode;
    use crate::event::{EventCategory, KeyPressedEvent, KeyReleasedEvent};

    #[test]
    fn dispatches_only_to_the_matching_type() {
        let mut event = KeyPressedEvent::new(KeyCode::W, false);
        let mut dispatcher = EventDispatcher::new(&mut event);
        assert!(!dispatcher.dispatch::<KeyReleasedEvent>(|_| true));
        assert!(!dispatcher.is_handled());
        assert!(dispatcher.dispatch::<KeyPressedEvent>(|e| e.key_code == KeyCode::W));
        assert!(dispatcher.is_handled());
        assert!(event.is_in_category(EventCategory::Keyboard));
        assert!(!event.is_in_category(EventCategory::Mouse));
        assert_eq!(event.to_string(), "KeyPressed : 87");
    }
}
