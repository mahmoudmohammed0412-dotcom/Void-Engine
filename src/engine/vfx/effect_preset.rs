use glam::{Vec3, Vec4};

use super::{EffectPart, EffectPlayer};
use crate::component::Component;
use crate::ecs::{EngineObject, Scene};
use crate::lamp::Lamp;
use crate::particle::{EmitShape, OverLife, ParticleBlend, ParticlePreset, ParticleSystem};

/// Ready effects to start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectPreset {
    /// A player without parts.
    Empty,
    /// A flash, a ball of fire, a ring, sparks, and smoke at the end.
    BigExplosion,
}

fn add_part<T: Component>(
    scene: &mut Scene,
    parent: EngineObject,
    name: &str,
    component: T,
    part: EffectPart,
) -> EngineObject {
    let object = scene.create_engine_object(&scene.unique_name(name));
    scene.set_parent(object, Some(parent));
    // keeping its place in the world can leave a -0
    scene.transform_mut(object).rotation = Vec3::ZERO;
    scene.add_component(object, component);
    scene.add_component(object, part);
    object
}

fn part(start: f32, length: f32) -> EffectPart {
    EffectPart { start, length, ..Default::default() }
}

impl EffectPreset {
    pub const ALL: [Self; 2] = [Self::Empty, Self::BigExplosion];

    pub fn name(self) -> &'static str {
        match self {
            Self::Empty => "Effect",
            Self::BigExplosion => "Big Explosion",
        }
    }

    /// Creates the object of the player and its parts. `flat` is for 2D.
    pub fn create(self, scene: &mut Scene, flat: bool) -> EngineObject {
        let object = scene.create_engine_object(&scene.unique_name(self.name()));
        scene.add_component(object, EffectPlayer::default());
        if self == Self::BigExplosion {
            add_explosion(scene, object, flat);
        }
        object
    }
}

fn add_explosion(scene: &mut Scene, parent: EngineObject, flat: bool) {
    let once = |preset: ParticlePreset, burst: u32| ParticleSystem {
        looping: false,
        duration: 0.1,
        rate: 0.0,
        burst,
        shape: EmitShape::Sphere,
        flat,
        ..preset.system()
    };
    // sprites get no light
    if !flat {
        let lamp = Lamp {
            color: Vec3::new(1.0, 0.65, 0.3),
            intensity: 8.0,
            range: 14.0,
            ..Default::default()
        };
        let flash = EffectPart { fade_in: 0.04, fade_out: 0.5, ..part(0.0, 0.6) };
        let flash = add_part(scene, parent, "Flash", lamp, flash);
        // not in the floor
        scene.transform_mut(flash).position.y = 0.5;
    }
    add_part(scene, parent, "Fire", once(ParticlePreset::Explosion, 150), part(0.0, 0.2));
    let ring = ParticleSystem {
        shape: EmitShape::Circle,
        radius: 0.1,
        lifetime: 0.6,
        lifetime_random: 0.05,
        speed: 14.0,
        speed_random: 0.04,
        size: 0.5,
        size_random: 0.2,
        drag: 3.0,
        blend: ParticleBlend::Add,
        colors: OverLife::new(&[
            (0.0, Vec4::new(1.0, 0.8, 0.5, 0.5)),
            (1.0, Vec4::new(1.0, 0.35, 0.1, 0.0)),
        ]),
        ..once(ParticlePreset::Simple, 160)
    };
    let ring = add_part(scene, parent, "Ring", ring, part(0.05, 0.2));
    if !flat {
        // it lies on the floor
        scene.transform_mut(ring).rotation.x = 90.0;
    }
    let sparks = ParticleSystem { speed: 10.0, ..once(ParticlePreset::Sparks, 80) };
    add_part(scene, parent, "Sparks", sparks, part(0.05, 0.2));
    let smoke = ParticleSystem {
        radius: 0.8,
        speed: 1.2,
        speed_random: 0.6,
        ..once(ParticlePreset::Smoke, 24)
    };
    add_part(scene, parent, "Smoke", smoke, part(0.25, 0.3));
}
