//! Many small pictures that fly, such as fire, smoke, sparks and rain.

mod live_particles;
mod over_life;
mod particle_batch;
mod particle_preset;
mod particle_system;

#[doc(hidden)]
pub use live_particles::LiveParticles;
pub use over_life::{LifeKey, OverLife};
pub(crate) use particle_batch::{ParticleBatch, ParticleView};
pub use particle_preset::ParticlePreset;
pub use particle_system::{EmitShape, ParticleBlend, ParticleSystem};
