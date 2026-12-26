use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::{LiveParticles, OverLife};
use crate::component::Component;

/// Where new particles appear and where they fly to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EmitShape {
    /// From a round floor up, inside of a cone.
    #[default]
    Cone,
    /// From a ball to all sides.
    Sphere,
    /// From a disk to its edge, for 2D and for rings.
    Circle,
    /// From anywhere in a box, all of them up.
    Box,
}

impl EmitShape {
    pub const ALL: [Self; 4] = [Self::Cone, Self::Sphere, Self::Circle, Self::Box];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cone => "Cone",
            Self::Sphere => "Sphere",
            Self::Circle => "Circle",
            Self::Box => "Box",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticleBlend {
    /// Covers what is behind it, such as smoke.
    #[default]
    Normal,
    /// Makes what is behind it brighter, such as fire.
    Add,
}

impl ParticleBlend {
    pub const ALL: [Self; 2] = [Self::Normal, Self::Add];

    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Add => "Add",
        }
    }
}

/// Throws particles from the place of its object, to where the top of the object points.
/// They have their own colors, so they need no light.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParticleSystem {
    // when
    pub play_on_start: bool,
    pub looping: bool,
    /// How many seconds it throws particles, or how long one round of a loop is.
    pub duration: f32,
    /// New particles in a second.
    pub rate: f32,
    /// How many appear at once, when it starts and in every round.
    pub burst: u32,
    /// There are never more than this at the same time.
    pub max_particles: u32,
    /// Destroys the object after the last particle, for an explosion.
    pub destroy_on_end: bool,

    // where
    pub shape: EmitShape,
    /// Of a cone, a sphere and a circle.
    pub radius: f32,
    /// How wide a cone is, in degrees.
    pub angle: f32,
    /// Of a box.
    pub box_size: Vec3,
    /// Everything stays in a plane, for 2D.
    pub flat: bool,
    /// The particles follow the object. Off, they stay where they are in the world.
    pub local: bool,

    // each particle, the random ones go from 0 (all are the same) to 1
    /// In seconds.
    pub lifetime: f32,
    pub lifetime_random: f32,
    /// A negative one flies backwards.
    pub speed: f32,
    pub speed_random: f32,
    pub size: f32,
    pub size_random: f32,
    /// How strong they fall. A negative one rises.
    pub gravity: f32,
    /// How fast the air stops them.
    pub drag: f32,
    /// In degrees in a second, to both sides.
    pub spin: f32,
    /// They start turned to any side.
    pub random_rotation: bool,

    // the look
    /// A picture in the assets folder. None is a soft dot.
    pub texture: Option<String>,
    pub pixel_art: bool,
    /// How many frames are next to each other in the picture. They play once in a life.
    pub columns: u32,
    pub rows: u32,
    /// Each particle keeps one frame instead of playing all of them.
    pub random_frame: bool,
    pub blend: ParticleBlend,
    /// The picture and `colors` are multiplied by it. The last value is the opacity.
    pub color: Vec4,
    pub colors: OverLife<Vec4>,
    /// Multiplies `size`.
    pub sizes: OverLife<f32>,
    /// More than 1 glows.
    pub brightness: f32,
    /// Makes fast particles longer: how many seconds of their way they cover.
    pub stretch: f32,
    /// The same layers as the ones of sprites, a higher one is in front.
    pub layer: i32,

    #[serde(skip)]
    /// The particles right now. It is public, so `..Default::default()` works in scripts.
    #[doc(hidden)]
    pub live: LiveParticles,
}

impl Component for ParticleSystem {}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self {
            play_on_start: true,
            looping: true,
            duration: 5.0,
            rate: 20.0,
            burst: 0,
            max_particles: 1000,
            destroy_on_end: false,
            shape: EmitShape::Cone,
            radius: 0.3,
            angle: 40.0,
            box_size: Vec3::ONE,
            flat: false,
            local: false,
            lifetime: 2.0,
            lifetime_random: 0.2,
            speed: 2.0,
            speed_random: 0.2,
            size: 0.3,
            size_random: 0.2,
            gravity: 0.0,
            drag: 0.0,
            spin: 0.0,
            random_rotation: false,
            texture: None,
            pixel_art: false,
            columns: 1,
            rows: 1,
            random_frame: false,
            blend: ParticleBlend::Normal,
            color: Vec4::ONE,
            colors: OverLife::new(&[(0.0, Vec4::ONE), (0.7, Vec4::ONE), (1.0, FADED)]),
            sizes: OverLife::new(&[(0.0, 1.0)]),
            brightness: 1.0,
            stretch: 0.0,
            layer: 0,
            live: LiveParticles::default(),
        }
    }
}

/// White that can not be seen.
const FADED: Vec4 = Vec4::new(1.0, 1.0, 1.0, 0.0);

impl ParticleSystem {
    pub const MAX_PARTICLES: u32 = 200_000;

    /// Starts, also again when it is over. The particles that fly stay.
    pub fn play(&mut self) {
        self.live.play();
    }

    /// No new particles. The ones that fly live to their end.
    pub fn stop(&mut self) {
        self.live.stop();
    }

    /// Takes away all particles at once.
    pub fn clear(&mut self) {
        self.live.clear();
    }

    /// Throws this many at once. It also works while the system is stopped.
    pub fn emit(&mut self, count: u32) {
        self.live.emit(count.min(Self::MAX_PARTICLES));
    }

    /// If it throws new particles.
    pub fn is_playing(&self) -> bool {
        self.live.is_playing(self.play_on_start)
    }

    /// How many particles there are.
    pub fn count(&self) -> usize {
        self.live.count()
    }

    pub(crate) fn frames(&self) -> u32 {
        self.columns.max(1).saturating_mul(self.rows.max(1))
    }
}
