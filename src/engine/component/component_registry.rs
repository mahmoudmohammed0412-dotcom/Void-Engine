use std::any::TypeId;

use super::{Behaviour, guard};
use crate::ecs::{EngineObject, Scene};
use crate::log::{self, Level};

pub struct ScriptEntry {
    pub name: String,
    pub type_id: TypeId,
    pub add: fn(&mut Scene, EngineObject),
}

/// The scripts of the "Add Component" menu. Rust can not list its types while
/// running, so each script is registered once.
#[derive(Default)]
pub struct ComponentRegistry {
    scripts: Vec<ScriptEntry>,
}

impl ComponentRegistry {
    pub fn register<T: Behaviour + Default>(&mut self) {
        let type_id = TypeId::of::<T>();
        if self.scripts.iter().any(|script| script.type_id == type_id) {
            return;
        }
        self.scripts.push(ScriptEntry {
            name: T::default().name().to_string(),
            type_id,
            add: |scene, object| match guard(T::default) {
                Ok(script) => scene.add_component(object, script),
                Err(panic) => log::write(Level::Error, panic.text, panic.place),
            },
        });
        self.scripts.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub fn scripts(&self) -> &[ScriptEntry] {
        &self.scripts
    }

    pub fn find(&self, type_id: TypeId) -> Option<&ScriptEntry> {
        self.scripts.iter().find(|script| script.type_id == type_id)
    }
}
