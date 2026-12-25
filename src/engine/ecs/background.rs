use glam::Vec3;
use serde::{Deserialize, Serialize};

/// What is behind all objects of a scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Background {
    #[default]
    Sky,
    Color(Vec3),
}

impl Background {
    /// The first color when the sky is switched off.
    pub const DEFAULT_COLOR: Self = Self::Color(Vec3::new(0.19, 0.3, 0.47));
}
