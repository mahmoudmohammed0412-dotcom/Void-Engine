use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::component::Transform;

/// So far away that its light has the same direction everywhere.
const FAR: f32 = 1000.0;

/// The sun of the scene. It belongs to the object with the directional light.
pub struct Light {
    pub transform: Transform,
    pub color: Vec3,
    pub intensity: f32,
    /// False when the scene has no light. Objects that follow it stay where they are.
    pub enabled: bool,
    /// How dark the shadows are. 0 is none.
    pub shadow_strength: f32,
    /// The direction to the light. None when it shines from its position.
    pub(crate) sun: Option<Vec3>,
}

/// The light that is everywhere in the world, also in the shadows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalLight {
    pub color: Vec3,
    /// 0 is none.
    pub intensity: f32,
}

impl Default for GlobalLight {
    fn default() -> Self {
        Self { color: Vec3::ONE, intensity: 0.0 }
    }
}

impl GlobalLight {
    pub(crate) fn shown(&self) -> Vec3 {
        let light = self.color * self.intensity.max(0.0);
        if light.is_finite() { light } else { Vec3::ZERO }
    }
}

/// The rotation of an object that looks in this direction. None when it has no length.
pub(crate) fn looking_along(direction: Vec3) -> Option<Quat> {
    let front = direction.try_normalize()?;
    let yaw = if front.x == 0.0 && front.z == 0.0 { 0.0 } else { (-front.x).atan2(-front.z) };
    let pitch = front.y.clamp(-1.0, 1.0).asin();
    Some(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch))
}

impl Light {
    /// A little light still comes from the sky.
    pub const SHADOW_STRENGTH: f32 = 0.8;

    pub fn new(position: Vec3, color: Vec3, intensity: f32) -> Self {
        Self {
            transform: Transform::at(position),
            color,
            intensity,
            enabled: true,
            shadow_strength: Self::SHADOW_STRENGTH,
            sun: None,
        }
    }

    /// What the shaders get.
    pub(crate) fn shown(&self) -> (Vec3, f32) {
        if self.enabled { (self.color, self.intensity) } else { (Vec3::ZERO, 0.0) }
    }

    pub fn position(&self) -> Vec3 {
        self.transform.position
    }

    /// Where the light comes from, for the shaders and the shadows.
    pub(crate) fn source(&self) -> Vec3 {
        self.sun.map_or(self.position(), |sun| sun * FAR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_can_look_everywhere() {
        for direction in [Vec3::NEG_Y, Vec3::Y, Vec3::Z, Vec3::new(1.0, -2.0, 3.0)] {
            let front = looking_along(direction).unwrap() * Vec3::NEG_Z;
            assert!(front.abs_diff_eq(direction.normalize(), 1e-4), "{front}");
        }
        assert!(looking_along(Vec3::ZERO).is_none());
    }
}
