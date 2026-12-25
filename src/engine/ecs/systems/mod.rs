mod behaviour_system;
mod draw_list;
mod lamp_list;
mod physics_system;
mod render_system;
mod sprite_system;
mod sun_view;
mod transform_system;

use std::any::Any;

pub use behaviour_system::BehaviourSystem;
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
