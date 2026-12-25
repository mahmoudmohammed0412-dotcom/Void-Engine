use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::Rigidbody;
use crate::component::Component;

/// Lets the 2D physics move an object. It only touches objects with a `Collider2D`, at any z.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rigidbody2D {
    pub mass: f32,
    /// Slows the movement down, like air.
    pub drag: f32,
    /// Slows the turning down.
    pub angular_drag: f32,
    /// 0 floats, 2 falls twice as fast.
    pub gravity_scale: f32,
    /// Only scripts move it. It pushes others, but nothing pushes it.
    pub is_kinematic: bool,
    /// For small and fast objects, so they do not pass through others.
    pub continuous: bool,
    /// The world axes x and y that the object can not move along.
    pub freeze_position: [bool; 2],
    pub freeze_rotation: bool,
    /// Units per second. Set it to throw the object.
    pub velocity: Vec2,
    /// Radians per second, against the clock.
    pub angular_velocity: f32,
    #[serde(skip)]
    pub(super) push: Push2D,
}

/// What scripts asked for since the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Push2D {
    pub force: Vec2,
    pub torque: f32,
    pub impulse: Vec2,
    pub torque_impulse: f32,
}

impl Component for Rigidbody2D {}

impl Default for Rigidbody2D {
    fn default() -> Self {
        Self {
            mass: 1.0,
            drag: 0.0,
            angular_drag: 0.05,
            gravity_scale: 1.0,
            is_kinematic: false,
            continuous: false,
            freeze_position: [false; 2],
            freeze_rotation: false,
            velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            push: Push2D::default(),
        }
    }
}

impl From<&Rigidbody> for Rigidbody2D {
    /// Without its z.
    fn from(body: &Rigidbody) -> Self {
        let [x, y, _] = body.freeze_position;
        Self {
            mass: body.mass,
            drag: body.drag,
            angular_drag: body.angular_drag,
            gravity_scale: if body.use_gravity { 1.0 } else { 0.0 },
            is_kinematic: body.is_kinematic,
            continuous: body.continuous,
            freeze_position: [x, y],
            freeze_rotation: body.freeze_rotation[2],
            velocity: body.velocity.truncate(),
            angular_velocity: body.angular_velocity.z,
            push: Push2D::default(),
        }
    }
}

impl Rigidbody2D {
    pub fn with_mass(mass: f32) -> Self {
        Self { mass, ..Self::default() }
    }

    /// A steady push, call it in every `update` while it lasts.
    pub fn add_force(&mut self, force: Vec2) {
        self.push.force += force;
    }

    /// A single hit, such as a jump.
    pub fn add_impulse(&mut self, impulse: Vec2) {
        self.push.impulse += impulse;
    }

    /// Turns the object, call it in every `update` while it lasts.
    pub fn add_torque(&mut self, torque: f32) {
        self.push.torque += torque;
    }

    /// A single hit that turns the object.
    pub fn add_torque_impulse(&mut self, impulse: f32) {
        self.push.torque_impulse += impulse;
    }

    /// Everything except the movement is the same.
    pub(super) fn same_settings(&self, other: &Self) -> bool {
        let settings = |body: &Self| Self {
            velocity: Vec2::ZERO,
            angular_velocity: 0.0,
            push: Push2D::default(),
            ..body.clone()
        };
        settings(self) == settings(other)
    }
}
