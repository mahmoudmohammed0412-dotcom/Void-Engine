use glam::{Vec3, Vec4};

use super::{EmitShape, OverLife, ParticleBlend, ParticleSystem};

/// Ready effects to start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticlePreset {
    Simple,
    Fire,
    Smoke,
    Sparks,
    Explosion,
    Rain,
}

fn colors(keys: &[(f32, [f32; 4])]) -> OverLife<Vec4> {
    let keys: Vec<_> = keys.iter().map(|&(time, color)| (time, Vec4::from(color))).collect();
    OverLife::new(&keys)
}

impl ParticlePreset {
    pub const ALL: [Self; 6] =
        [Self::Simple, Self::Fire, Self::Smoke, Self::Sparks, Self::Explosion, Self::Rain];

    pub fn name(self) -> &'static str {
        match self {
            Self::Simple => "Simple",
            Self::Fire => "Fire",
            Self::Smoke => "Smoke",
            Self::Sparks => "Sparks",
            Self::Explosion => "Explosion",
            Self::Rain => "Rain",
        }
    }

    pub fn find(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.name().eq_ignore_ascii_case(name))
    }

    pub fn system(self) -> ParticleSystem {
        let simple = ParticleSystem::default();
        match self {
            Self::Simple => simple,
            Self::Fire => ParticleSystem {
                rate: 60.0,
                radius: 0.25,
                angle: 20.0,
                lifetime: 1.0,
                lifetime_random: 0.3,
                speed: 1.6,
                speed_random: 0.3,
                size: 0.6,
                size_random: 0.3,
                blend: ParticleBlend::Add,
                colors: colors(&[
                    (0.0, [1.0, 0.75, 0.3, 0.0]),
                    (0.15, [1.0, 0.6, 0.14, 0.5]),
                    (0.6, [1.0, 0.28, 0.04, 0.35]),
                    (1.0, [0.3, 0.04, 0.02, 0.0]),
                ]),
                sizes: OverLife::new(&[(0.0, 0.6), (0.3, 1.0), (1.0, 0.15)]),
                brightness: 1.5,
                ..simple
            },
            Self::Smoke => ParticleSystem {
                rate: 15.0,
                radius: 0.2,
                angle: 25.0,
                lifetime: 4.0,
                speed: 1.0,
                size: 1.0,
                size_random: 0.3,
                drag: 0.2,
                colors: colors(&[
                    (0.0, [0.3, 0.3, 0.32, 0.0]),
                    (0.2, [0.35, 0.35, 0.37, 0.45]),
                    (1.0, [0.55, 0.55, 0.57, 0.0]),
                ]),
                sizes: OverLife::line(0.4, 2.0),
                ..simple
            },
            Self::Sparks => ParticleSystem {
                rate: 60.0,
                radius: 0.05,
                angle: 60.0,
                lifetime: 0.9,
                lifetime_random: 0.5,
                speed: 6.0,
                speed_random: 0.5,
                size: 0.06,
                gravity: 1.0,
                blend: ParticleBlend::Add,
                colors: colors(&[
                    (0.0, [1.0, 0.9, 0.6, 1.0]),
                    (0.5, [1.0, 0.55, 0.15, 1.0]),
                    (1.0, [0.8, 0.15, 0.02, 0.0]),
                ]),
                brightness: 4.0,
                stretch: 0.04,
                ..simple
            },
            Self::Explosion => ParticleSystem {
                looping: false,
                duration: 0.1,
                rate: 0.0,
                burst: 150,
                shape: EmitShape::Sphere,
                radius: 0.2,
                lifetime: 0.9,
                lifetime_random: 0.4,
                speed: 7.0,
                speed_random: 0.8,
                size: 0.8,
                size_random: 0.4,
                drag: 3.5,
                blend: ParticleBlend::Add,
                colors: colors(&[
                    (0.0, [1.0, 0.85, 0.55, 0.7]),
                    (0.3, [1.0, 0.45, 0.1, 0.5]),
                    (1.0, [0.35, 0.06, 0.02, 0.0]),
                ]),
                sizes: OverLife::new(&[(0.0, 0.5), (0.2, 1.0), (1.0, 0.4)]),
                brightness: 2.0,
                ..simple
            },
            Self::Rain => ParticleSystem {
                rate: 900.0,
                max_particles: 5000,
                shape: EmitShape::Box,
                box_size: Vec3::new(20.0, 0.0, 20.0),
                lifetime: 0.8,
                lifetime_random: 0.1,
                // it falls from its object
                speed: -14.0,
                speed_random: 0.15,
                size: 0.03,
                colors: OverLife::new(&[(0.0, Vec4::new(0.7, 0.8, 1.0, 0.45))]),
                stretch: 0.03,
                ..simple
            },
        }
    }
}
