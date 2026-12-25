use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::component::Component;

/// Lets physics move an object. It needs a Collider, on itself or on a child, to touch others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rigidbody {
    pub mass: f32,
    /// Slows the movement down, like air.
    pub drag: f32,
    /// Slows the turning down.
    pub angular_drag: f32,
    pub use_gravity: bool,
    /// Only scripts move it. It pushes others, but nothing pushes it.
    pub is_kinematic: bool,
    /// For small and fast objects, so they do not pass through others.
    pub continuous: bool,
    /// The world axes x, y and z that the object can not move along.
    pub freeze_position: [bool; 3],
    /// The world axes x, y and z that the object can not turn around.
    pub freeze_rotation: [bool; 3],
    /// Units per second. Set it to throw the object.
    pub velocity: Vec3,
    /// Radians per second.
    pub angular_velocity: Vec3,
    #[serde(skip)]
    pub(super) push: Push,
}

/// What scripts asked for since the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Push {
    pub force: Vec3,
    pub torque: Vec3,
    pub impulse: Vec3,
    pub torque_impulse: Vec3,
}

impl Component for Rigidbody {}

impl Default for Rigidbody {
    fn default() -> Self {
        Self {
            mass: 1.0,
            drag: 0.0,
            angular_drag: 0.05,
            use_gravity: true,
            is_kinematic: false,
            continuous: false,
            freeze_position: [false; 3],
            freeze_rotation: [false; 3],
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            push: Push::default(),
        }
    }
}

impl Rigidbody {
    pub fn with_mass(mass: f32) -> Self {
        Self { mass, ..Self::default() }
    }

    /// For 2D: it stays at its z position and only turns like the hand of a clock.
    pub fn flat() -> Self {
        let mut body = Self::default();
        body.set_flat(true);
        body
    }

    pub fn is_flat(&self) -> bool {
        self.freeze_position[2] && self.freeze_rotation[0] && self.freeze_rotation[1]
    }

    /// Freezes the axes that 2D does not use, or frees them again.
    pub fn set_flat(&mut self, flat: bool) {
        self.freeze_position[2] = flat;
        self.freeze_rotation[0] = flat;
        self.freeze_rotation[1] = flat;
    }

    /// A steady push, call it in every `update` while it lasts.
    pub fn add_force(&mut self, force: Vec3) {
        self.push.force += force;
    }

    /// A single hit, such as a jump.
    pub fn add_impulse(&mut self, impulse: Vec3) {
        self.push.impulse += impulse;
    }

    /// Turns the object around an axis, call it in every `update` while it lasts.
    pub fn add_torque(&mut self, torque: Vec3) {
        self.push.torque += torque;
    }

    /// A single hit that turns the object.
    pub fn add_torque_impulse(&mut self, impulse: Vec3) {
        self.push.torque_impulse += impulse;
    }

    /// Everything except the movement is the same.
    pub(super) fn same_settings(&self, other: &Self) -> bool {
        let settings = |body: &Self| Self {
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            push: Push::default(),
            ..body.clone()
        };
        settings(self) == settings(other)
    }
}
