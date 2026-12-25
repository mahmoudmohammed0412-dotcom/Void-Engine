use VOID::component::{Behaviour, Material, ObjectRef, Ref, ScriptContext};
use VOID::ecs::EngineObject;
use glam::Vec3;

// the other scripts, for fields such as `pub other: Ref<OtherScript>`
use super::*;

#[derive(Default, Behaviour)]
pub struct Abdo {
    /// Public fields show in the Inspector.
    pub speed: f32,
    pub abdo: i32,
}

impl Behaviour for Abdo {
    /// Runs once, before the first update.
    fn start(&mut self, _ctx: &mut ScriptContext) {}

    /// Runs every frame.
    fn update(&mut self, _ctx: &mut ScriptContext) {}

    /// The object that was touched turns red.
    fn on_collision_enter(&mut self, ctx: &mut ScriptContext, other: EngineObject) {
        let Some(material) = ctx.scene.get_component_mut::<Material>(other) else { return };
        // without these two, the default shader shows the mesh colors or the texture
        for name in ["hasColor", "hasTexture"] {
            if material.get_uniform(name).is_some() {
                material.set_uniform(name, false);
            }
        }
        material.set_uniform("color", Vec3::new(1.0, 0.0, 0.0));
    }
}
