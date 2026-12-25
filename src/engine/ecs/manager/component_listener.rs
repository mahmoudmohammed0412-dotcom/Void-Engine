use std::any::TypeId;

use super::EngineObject;

/// Says which component was added or removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentEvent {
    pub object: EngineObject,
    pub type_id: TypeId,
    pub is_behaviour: bool,
}

impl ComponentEvent {
    pub fn is<T: 'static>(&self) -> bool {
        self.type_id == TypeId::of::<T>()
    }
}

/// Lets a system keep its own list instead of searching every component each frame.
pub trait ComponentListener {
    fn on_component_added(&mut self, _event: ComponentEvent) {}
    fn on_component_removed(&mut self, _event: ComponentEvent) {}
}
