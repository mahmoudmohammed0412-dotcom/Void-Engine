use glam::Vec3;

use super::{Component, Transform};
use crate::EngineContext;
use crate::ecs::{EngineObject, Scene};
use crate::scripting::spawn;

/// A script. `start` runs once, before the first `update`.
pub trait Behaviour: Component {
    fn start(&mut self, _ctx: &mut ScriptContext) {}
    fn update(&mut self, _ctx: &mut ScriptContext) {}

    /// The collider of this object, or of one of its children, touched another one.
    fn on_collision_enter(&mut self, _ctx: &mut ScriptContext, _other: EngineObject) {}
    fn on_collision_exit(&mut self, _ctx: &mut ScriptContext, _other: EngineObject) {}
    /// Like `on_collision_enter`, when one of the two colliders is a trigger.
    fn on_trigger_enter(&mut self, _ctx: &mut ScriptContext, _other: EngineObject) {}
    fn on_trigger_exit(&mut self, _ctx: &mut ScriptContext, _other: EngineObject) {}

    /// The UiButton of this object was clicked.
    fn on_click(&mut self, _ctx: &mut ScriptContext) {}
}

/// What a script can reach: its own object, the scene and the engine.
pub struct ScriptContext<'a> {
    pub object: EngineObject,
    pub scene: &'a mut Scene,
    pub engine: &'a mut EngineContext,
}

impl ScriptContext<'_> {
    pub fn transform(&mut self) -> &mut Transform {
        self.scene.transform_mut(self.object)
    }

    pub fn get_component<T: Component>(&self) -> Option<&T> {
        self.scene.get_component(self.object)
    }

    pub fn get_component_mut<T: Component>(&mut self) -> Option<&mut T> {
        self.scene.get_component_mut(self.object)
    }

    /// Replaces the component of the same type, if there is one.
    pub fn add_component<T: Component>(&mut self, component: T) {
        self.scene.add_component(self.object, component);
    }

    /// Makes a copy of a prefab. `Enemy` is the same as `Prefabs/Enemy.prefab`.
    /// None when it can not be read, and the Console says why.
    pub fn spawn(&mut self, prefab: &str, position: Vec3) -> Option<EngineObject> {
        spawn(self, prefab, Some(position)).inspect_err(|e| report!(Error, "{e}")).ok()
    }
}
