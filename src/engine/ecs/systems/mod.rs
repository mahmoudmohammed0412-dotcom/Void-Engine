mod ambient_occlusion;
mod audio_updates;
mod behaviour_system;
mod draw_list;
mod effect_updates;
mod lamp_list;
mod particle_updates;
mod physics_system;
mod probe_list;
mod render_system;
mod screen_effects;
mod sprite_system;
mod sun_view;
mod transform_system;

use std::any::Any;

pub use audio_updates::AudioUpdates;
pub use behaviour_system::BehaviourSystem;
pub use effect_updates::EffectUpdates;
pub use particle_updates::ParticleUpdates;
pub use physics_system::PhysicsSystem;
pub use render_system::RenderSystem;
pub use sprite_system::SpriteSystem;
pub use transform_system::TransformSystem;

use crate::EngineContext;
use crate::ecs::Scene;
use crate::ecs::manager::ComponentListener;

pub trait SystemBase: ComponentListener + Any {
    fn start(&mut self, _scene: &mut Scene, _ctx: &mut EngineContext) {}
    fn update(&mut self, _scene: &mut Scene, _ctx: &mut EngineContext) {}
    fn render(&mut self, _scene: &mut Scene, _ctx: &mut EngineContext) {}
}
