use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::component::Component;

/// Takes a picture of everything around its object. The shiny things inside its box reflect
/// this picture, and not only the sky.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReflectionProbe {
    /// The box in which it works. The scale of the object makes it larger too.
    pub size: Vec3,
    /// How bright the reflections are. 1 changes nothing.
    pub intensity: f32,
    /// How soft it changes to the sky at the sides of the box, from 0 to 1.
    pub blend: f32,
    /// The walls of the box are the walls of a room, so the reflections stay at their place.
    pub box_projection: bool,
    /// How many pixels wide each of the six sides of the picture is.
    pub resolution: u32,
    /// Takes the picture again and again. Without it, moving things stay where they were.
    pub realtime: bool,
}

impl Component for ReflectionProbe {}

impl Default for ReflectionProbe {
    fn default() -> Self {
        Self {
            size: Vec3::splat(10.0),
            intensity: 1.0,
            blend: 0.1,
            box_projection: false,
            resolution: 256,
            realtime: false,
        }
    }
}

impl ReflectionProbe {
    pub const RESOLUTIONS: [u32; 5] = [64, 128, 256, 512, 1024];

    pub(crate) fn resolution(&self) -> u32 {
        let fits = |size: &u32| *size <= self.resolution;
        Self::RESOLUTIONS.into_iter().rfind(fits).unwrap_or(Self::RESOLUTIONS[0])
    }

    /// From the world to the box, where all its sides are at 1 and -1.
    /// None when the box has no space inside.
    pub(crate) fn to_box(self, world: &Mat4) -> Option<Mat4> {
        let matrix = *world * Mat4::from_scale(self.size / 2.0);
        let size = matrix.determinant();
        (size.is_finite() && size != 0.0).then(|| matrix.inverse())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_follows_the_object() {
        let probe = ReflectionProbe { size: Vec3::new(4.0, 2.0, 2.0), ..Default::default() };
        let world = Mat4::from_translation(Vec3::X * 10.0);
        let to_box = probe.to_box(&world).unwrap();
        assert!(to_box.transform_point3(Vec3::new(12.0, 0.0, 0.0)).abs_diff_eq(Vec3::X, 1e-5));
        assert!(probe.to_box(&Mat4::from_scale(Vec3::ZERO)).is_none());
    }

    #[test]
    fn a_strange_resolution_becomes_a_possible_one() {
        let size = |resolution| ReflectionProbe { resolution, ..Default::default() }.resolution();
        assert_eq!((size(0), size(300), size(9999)), (64, 256, 1024));
    }
}
