//! Gravity and collisions. Rapier does the work, only `world.rs` and `world_2d.rs` talk to it.
//! 3D and 2D are two separate worlds, so their objects never touch each other.

mod collider;
mod collider_2d;
mod rigidbody;
mod rigidbody_2d;
mod world;
mod world_2d;
#[cfg(test)]
mod world_2d_tests;

pub use collider::{Collider, ColliderShape};
pub use collider_2d::{Collider2D, Collider2DShape};
pub use rigidbody::Rigidbody;
pub use rigidbody_2d::Rigidbody2D;
pub use world::{Collision, PhysicsWorld, RaycastHit};
pub use world_2d::{PhysicsWorld2D, RaycastHit2D};
