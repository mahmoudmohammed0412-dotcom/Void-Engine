use std::any::TypeId;
use std::time::Instant;

use super::SystemBase;
use crate::EngineContext;
use crate::component::Transform;
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentListener, EngineObject};
use crate::particle::ParticleSystem;
use crate::profiler::Section;
use crate::vfx::EffectPart;

/// Moves the particles. It runs after everything that can move their objects, and also while the
/// scene does not play, so effects can be seen while they are made. `SpriteSystem` draws them.
#[derive(Default)]
pub struct ParticleUpdates;

/// Returns true when the object was only there for its particles, and they are gone.
fn update(scene: &mut Scene, object: EngineObject, delta: f32) -> bool {
    let shown = scene.is_active(object)
        && scene.is_component_active(object, TypeId::of::<ParticleSystem>());
    let place = scene.get_component::<Transform>(object).map(Transform::world_matrix);
    let gravity = scene.physics.gravity;
    let playing = scene.is_playing();
    // an effect with several parts starts and destroys it
    let led = scene.get_component::<EffectPart>(object).is_some_and(|part| part.live.led);
    let repeat = !playing && !led && scene.preview == Some(object);
    let Some(system) = scene.get_component_mut::<ParticleSystem>(object) else { return false };
    let Some(place) = place.filter(|place| shown && place.is_finite()) else {
        // it starts from the beginning when it is switched on again
        system.live = Default::default();
        return false;
    };
    let mut live = std::mem::take(&mut system.live);
    live.update(system, place, gravity, delta, repeat);
    system.live = live;
    playing && !led && system.destroy_on_end && system.live.is_over()
}

impl SystemBase for ParticleUpdates {
    fn update(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        if !scene.has_any::<ParticleSystem>() {
            return;
        }
        let started = Instant::now();
        let objects: Vec<_> = scene.components_of::<ParticleSystem>().map(|(o, _)| o).collect();
        for object in objects {
            // an object above it may have been destroyed just now
            if update(scene, object, ctx.time.delta()) {
                scene.destroy_engine_object(object);
            }
        }
        ctx.profiler.add(Section::Particles, started);
    }
}

impl ComponentListener for ParticleUpdates {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_end_and_start_again_with_the_scene() {
        let mut ctx = EngineContext::for_tests();
        ctx.time.advance(0.05);
        let mut scene = Scene::for_tests();
        let object = scene.create_engine_object("Explosion");
        let system = ParticleSystem {
            looping: false,
            duration: 0.1,
            burst: 10,
            lifetime: 0.2,
            destroy_on_end: true,
            ..Default::default()
        };
        scene.add_component(object, system);
        let count =
            |scene: &Scene| scene.get_component::<ParticleSystem>(object).map(|s| s.count());
        scene.update(&mut ctx);
        assert!(count(&scene) >= Some(10));
        scene.set_active(object, false);
        scene.update(&mut ctx);
        assert_eq!(count(&scene), Some(0));

        // while the scene does not play nothing is destroyed
        scene.set_active(object, true);
        scene.set_playing(false);
        for _ in 0..20 {
            scene.update(&mut ctx);
        }
        assert_eq!(count(&scene), Some(0));
        scene.set_playing(true);
        scene.update(&mut ctx);
        assert!(count(&scene) >= Some(10));
        for _ in 0..20 {
            scene.update(&mut ctx);
        }
        assert!(!scene.contains(object));
    }
}
