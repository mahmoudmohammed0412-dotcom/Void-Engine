use std::time::Instant;

use super::SystemBase;
use crate::EngineContext;
use crate::ecs::Scene;
use crate::ecs::manager::ComponentListener;
use crate::profiler::Section;

/// Moves the objects that have a Rigidbody. It runs after the scripts, while the scene plays.
#[derive(Default)]
pub struct PhysicsSystem;

impl SystemBase for PhysicsSystem {
    fn update(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        let started = Instant::now();
        scene.update_physics(ctx.time.delta());
        ctx.profiler.add(Section::Physics, started);
    }
}

impl ComponentListener for PhysicsSystem {}
