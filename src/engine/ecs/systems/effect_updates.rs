use std::any::TypeId;
use std::collections::HashMap;
use std::time::Instant;

use super::SystemBase;
use crate::EngineContext;
use crate::audio::AudioSource;
use crate::component::{Component, MeshRender};
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentEvent, ComponentListener, EngineObject};
use crate::particle::ParticleSystem;
use crate::profiler::Section;
use crate::vfx::{EffectLook, EffectPart, EffectPlayer, PartEvent};

/// Starts and ends the parts of the effects. `ParticleUpdates` runs after it, and also while the
/// scene does not play.
#[derive(Default)]
pub struct EffectUpdates {
    /// Objects that got or lost their part, so their mesh may look different.
    changed: Vec<EngineObject>,
}

/// The parts of one effect.
#[derive(Clone, Copy)]
struct Parts {
    /// Where the last one ends.
    end: f32,
    /// Nothing of them can be seen any more.
    over: bool,
}

impl Default for Parts {
    fn default() -> Self {
        Self { end: 0.0, over: true }
    }
}

fn is_on<T: Component>(scene: &Scene, object: EngineObject) -> bool {
    scene.is_active(object) && scene.is_component_active(object, TypeId::of::<T>())
}

/// Particles that still fly and a sound that is still heard belong to the effect too.
fn is_over(scene: &Scene, object: EngineObject, part: &EffectPart) -> bool {
    let particles = scene.get_component::<ParticleSystem>(object);
    let empty = particles
        .is_none_or(|system| !is_on::<ParticleSystem>(scene, object) || system.count() == 0);
    let silent = scene
        .get_component::<AudioSource>(object)
        .is_none_or(|source| !is_on::<AudioSource>(scene, object) || !source.is_playing());
    !part.live.is_now() && empty && silent
}

fn update_part(scene: &mut Scene, object: EngineObject, player: Option<EngineObject>) {
    let player = player.filter(|_| scene.is_component_active(object, TypeId::of::<EffectPart>()));
    let owner = player.and_then(|player| scene.get_component::<EffectPlayer>(player));
    let led = owner.is_some();
    let clock = owner.and_then(EffectPlayer::clock);
    // after Stop in the editor everything is there, to work on it
    let is_edited = !scene.is_playing()
        && owner.is_some_and(EffectPlayer::is_stopped)
        && scene.preview.and_then(|object| EffectPlayer::of(scene, object)) == player;
    let Some(part) = scene.get_component_mut::<EffectPart>(object) else { return };
    let event = part.step(clock);
    let look = match clock {
        _ if !led || is_edited => EffectLook::default(),
        Some((time, _)) => part.look_at(time),
        None => EffectLook::HIDDEN,
    };
    let is_new = part.live.look != look;
    (part.live.led, part.live.look) = (led, look);
    let is_now = part.live.is_now();
    if is_new {
        scene.components_mut().mark_changed(object, TypeId::of::<MeshRender>());
    }
    if !led {
        return;
    }
    let throws = scene.get_component::<ParticleSystem>(object).is_some_and(|s| s.is_playing());
    let starts = event == Some(PartEvent::Start);
    // it would also start on its own
    if (starts || throws && !is_now)
        && let Some(system) = scene.get_component_mut::<ParticleSystem>(object)
    {
        if starts { system.play() } else { system.stop() }
    }
    if let Some(source) = scene.get_component_mut::<AudioSource>(object) {
        if starts {
            source.play();
        } else if event == Some(PartEvent::End) && source.looping {
            source.stop();
        }
    }
}

impl SystemBase for EffectUpdates {
    fn update(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        for object in self.changed.drain(..) {
            scene.components_mut().mark_changed(object, TypeId::of::<MeshRender>());
        }
        if !scene.has_any::<EffectPlayer>() && !scene.has_any::<EffectPart>() {
            return;
        }
        let started = Instant::now();
        let mut parts: HashMap<EngineObject, Parts> = HashMap::new();
        let mut objects = Vec::new();
        for (object, part) in scene.components_of::<EffectPart>() {
            let player = EffectPlayer::of(scene, object);
            objects.push((object, player));
            let Some(player) = player.filter(|_| is_on::<EffectPart>(scene, object)) else {
                continue;
            };
            let known = parts.entry(player).or_default();
            known.end = known.end.max(part.end());
            known.over &= is_over(scene, object, part);
        }

        let preview = scene.preview.filter(|_| !scene.is_playing());
        let preview = preview.and_then(|object| EffectPlayer::of(scene, object));
        let players: Vec<_> = scene.components_of::<EffectPlayer>().map(|(o, _)| o).collect();
        let mut ended = Vec::new();
        for object in players {
            let on = is_on::<EffectPlayer>(scene, object);
            let playing = scene.is_playing();
            let Parts { end, over } = parts.get(&object).copied().unwrap_or_default();
            let Some(player) = scene.get_component_mut::<EffectPlayer>(object) else { continue };
            if !on {
                // it starts from the beginning when it is switched on again
                player.live = Default::default();
                continue;
            }
            if playing && player.destroy_on_end && player.has_ended() && over {
                ended.push(object);
                continue;
            }
            player.advance(end, ctx.time.delta(), over, preview == Some(object));
        }
        for (object, player) in objects {
            let player = player.filter(|player| !ended.contains(player));
            update_part(scene, object, player);
        }
        for object in ended {
            scene.destroy_engine_object(object);
        }
        ctx.profiler.add(Section::Particles, started);
    }
}

impl ComponentListener for EffectUpdates {
    fn on_component_added(&mut self, event: ComponentEvent) {
        if event.type_id == TypeId::of::<EffectPart>() {
            self.changed.push(event.object);
        }
    }

    fn on_component_removed(&mut self, event: ComponentEvent) {
        self.on_component_added(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfx::EffectPreset;

    struct Rig {
        scene: Scene,
        ctx: EngineContext,
    }

    impl Rig {
        fn new() -> Self {
            let mut ctx = EngineContext::for_tests();
            ctx.time.advance(0.05);
            Self { scene: Scene::for_tests(), ctx }
        }

        fn update(&mut self, frames: usize) {
            for _ in 0..frames {
                self.scene.update(&mut self.ctx);
            }
        }

        fn look(&self, name: &str) -> EffectLook {
            self.scene.effect_look(self.scene.find_engine_object(name).unwrap())
        }

        fn particles(&self, name: &str) -> usize {
            let object = self.scene.find_engine_object(name).unwrap();
            self.scene.get_component::<ParticleSystem>(object).unwrap().count()
        }

        fn player(&mut self, object: EngineObject) -> &mut EffectPlayer {
            self.scene.get_component_mut(object).unwrap()
        }
    }

    #[test]
    fn an_explosion_plays_its_parts_one_after_the_other() {
        let mut rig = Rig::new();
        let object = EffectPreset::BigExplosion.create(&mut rig.scene, false);
        rig.player(object).destroy_on_end = true;
        rig.update(1);
        assert!(rig.look("Flash").shown);
        assert_eq!((rig.particles("Fire"), rig.particles("Smoke")), (150, 0));
        rig.update(6);
        assert_eq!(rig.particles("Smoke"), 24);
        rig.update(10);
        assert!(!rig.look("Flash").shown);
        // the smoke is still there, then everything is gone
        assert!(rig.scene.contains(object));
        rig.update(200);
        assert!(!rig.scene.contains(object));
        assert!(rig.scene.find_engine_object("Smoke").is_none());
    }

    #[test]
    fn scripts_start_an_effect() {
        let mut rig = Rig::new();
        let object = EffectPreset::BigExplosion.create(&mut rig.scene, false);
        rig.player(object).play_on_start = false;
        rig.update(3);
        assert!(!rig.look("Flash").shown);
        assert_eq!(rig.particles("Fire"), 0);
        rig.player(object).play();
        rig.update(1);
        assert!(rig.look("Flash").shown && rig.particles("Fire") == 150);
        rig.player(object).stop();
        rig.update(1);
        assert!(!rig.look("Flash").shown);
        rig.update(200);
        assert!(rig.scene.contains(object) && rig.particles("Smoke") == 0);
        rig.player(object).play();
        rig.update(1);
        assert_eq!(rig.particles("Fire"), 150);

        // a copy plays on its own
        let copy = rig.scene.copy_object(object);
        rig.player(copy).play();
        rig.update(1);
        assert!(rig.look("Flash (1)").shown);
    }

    #[test]
    fn a_loop_waits_and_starts_again() {
        let mut rig = Rig::new();
        let object = rig.scene.create_engine_object("Blink");
        let player = EffectPlayer { looping: true, loop_delay: 0.2, ..Default::default() };
        rig.scene.add_component(object, player);
        rig.scene.add_component(object, EffectPart { length: 0.2, ..Default::default() });
        let mut seen = String::new();
        for _ in 0..16 {
            rig.update(1);
            seen.push(if rig.look("Blink").shown { '1' } else { '0' });
        }
        assert!(seen.starts_with("1111") && seen.contains("0001111"), "{seen}");
    }

    #[test]
    fn the_editor_shows_the_selected_effect() {
        let mut rig = Rig::new();
        let object = EffectPreset::BigExplosion.create(&mut rig.scene, false);
        rig.scene.set_playing(false);
        rig.player(object).destroy_on_end = true;
        rig.update(200);
        assert!(rig.scene.contains(object) && !rig.look("Flash").shown);
        // one of its parts is enough, and it plays again and again
        rig.scene.preview = rig.scene.find_engine_object("Smoke");
        let mut starts = 0;
        let mut before = false;
        for _ in 0..300 {
            rig.update(1);
            let shown = rig.look("Flash").shown;
            starts += usize::from(shown && !before);
            before = shown;
        }
        assert!(starts >= 2, "{starts}");
        // stopped, everything is there to work on it
        rig.player(object).stop();
        rig.update(1);
        assert_eq!(rig.look("Flash"), EffectLook::default());
        rig.scene.preview = None;
        rig.update(1);
        assert!(!rig.look("Flash").shown);

        // without the player it is a normal lamp again
        rig.scene.remove_component::<EffectPlayer>(object);
        rig.update(1);
        assert_eq!(rig.look("Flash"), EffectLook::default());
    }
}
