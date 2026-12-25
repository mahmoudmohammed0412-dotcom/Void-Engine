use glam::Vec3;

use crate::component::Transform;

pub struct Light {
    pub transform: Transform,
    pub color: Vec3,
    pub intensity: f32,
    /// False when the scene has no light. Objects that follow it stay where they are.
    pub enabled: bool,
    /// How dark the shadows are. 0 is none.
    pub shadow_strength: f32,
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
        }
    }

    /// What the shaders get.
    pub(crate) fn shown(&self) -> (Vec3, f32) {
        if self.enabled { (self.color, self.intensity) } else { (Vec3::ZERO, 0.0) }
    }

    pub fn position(&self) -> Vec3 {
        self.transform.position
    }
}
