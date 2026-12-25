use glam::{Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use crate::component::Component;
use crate::light::Light;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LampKind {
    /// Shines to all sides, as a bulb.
    #[default]
    Point,
    /// Shines forward in a cone, as a torch.
    Spot,
    /// Far away, so it lights everything from one side. Only one of them works at a time.
    Sun,
}

impl LampKind {
    pub const ALL: [Self; 3] = [Self::Point, Self::Spot, Self::Sun];

    pub fn name(self) -> &'static str {
        match self {
            Self::Point => "Point",
            Self::Spot => "Spot",
            Self::Sun => "Directional",
        }
    }
}

/// A light at the place of its object. The scale of the object does not change it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lamp {
    pub kind: LampKind,
    pub color: Vec3,
    /// How bright it is close to the lamp.
    pub intensity: f32,
    /// Nothing farther away than this gets light.
    pub range: f32,
    /// How wide the cone of a spot is, in degrees.
    pub angle: f32,
    /// How much of the cone fades out to its edge, from 0 to 1.
    pub softness: f32,
    /// How dark the shadows are. 0 is none. A point has no shadows.
    pub shadow_strength: f32,
    /// A sun shines from its place to the middle of the world, not to where it looks.
    pub from_position: bool,
}

impl Component for Lamp {}

impl Default for Lamp {
    fn default() -> Self {
        Self {
            kind: LampKind::Point,
            color: Vec3::new(1.0, 0.9, 0.75),
            intensity: 1.0,
            range: 10.0,
            angle: 50.0,
            softness: 0.3,
            shadow_strength: 1.0,
            from_position: false,
        }
    }
}

/// A lamp as the shaders read it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LampRay {
    /// The position and the range.
    pub place: Vec4,
    /// The color, and how fast the edge of the cone fades.
    pub color: Vec4,
    /// Where it looks, and the cosine at the edge of the cone.
    pub front: Vec4,
}

impl Lamp {
    pub const MAX_ANGLE: f32 = 179.0;

    pub fn spot() -> Self {
        Self { kind: LampKind::Spot, intensity: 2.0, range: 15.0, ..Self::default() }
    }

    pub fn sun() -> Self {
        Self {
            kind: LampKind::Sun,
            color: Vec3::ONE,
            intensity: 5.0,
            shadow_strength: Light::SHADOW_STRENGTH,
            ..Self::default()
        }
    }

    /// Half of the cone, in radians.
    pub fn half_angle(&self) -> f32 {
        (self.angle.clamp(1.0, Self::MAX_ANGLE) / 2.0).to_radians()
    }

    /// None when it gives no light. The sun is `scene.light`.
    pub(crate) fn ray(&self, world: &Mat4) -> Option<LampRay> {
        let position = world.w_axis.truncate();
        let color = self.color * self.intensity;
        let shines = self.kind != LampKind::Sun && self.range > 0.0 && color.max_element() > 0.0;
        if !shines || !position.is_finite() || !color.is_finite() {
            return None;
        }
        // the light of a point has the same strength in every direction
        let (mut front, mut fade) = (Vec4::new(0.0, 0.0, 0.0, -1.0), 1.0);
        if self.kind == LampKind::Spot {
            let direction = (-world.z_axis.truncate()).try_normalize()?;
            let half = self.half_angle();
            let edge = half.cos();
            let full = (half * (1.0 - self.softness.clamp(0.0, 1.0))).cos();
            front = direction.extend(edge);
            fade = 1.0 / (full - edge).max(1e-4);
        }
        Some(LampRay { place: position.extend(self.range), color: color.extend(fade), front })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same as in `lamp.glsl`.
    fn cone(ray: &LampRay, direction: Vec3) -> f32 {
        ((ray.front.truncate().dot(direction) - ray.front.w) * ray.color.w).clamp(0.0, 1.0)
    }

    #[test]
    fn a_spot_shines_forward_and_a_point_everywhere() {
        let point = Lamp::default().ray(&Mat4::IDENTITY).unwrap();
        for side in [Vec3::X, Vec3::NEG_Z, Vec3::Z] {
            assert_eq!(cone(&point, side), 1.0);
        }

        let turned = Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let spot = Lamp { angle: 60.0, softness: 0.5, ..Lamp::spot() }.ray(&turned).unwrap();
        let at = |degrees: f32| {
            let (x, y) = degrees.to_radians().sin_cos();
            cone(&spot, Vec3::new(x, -y, 0.0))
        };
        assert_eq!([at(0.0), at(14.0), at(31.0), at(180.0)], [1.0, 1.0, 0.0, 0.0]);
        assert!((0.1..0.9).contains(&at(23.0)));
    }

    #[test]
    fn a_dark_lamp_is_left_out() {
        assert!(Lamp { intensity: 0.0, ..Lamp::default() }.ray(&Mat4::IDENTITY).is_none());
        assert!(Lamp { range: 0.0, ..Lamp::default() }.ray(&Mat4::IDENTITY).is_none());
        assert!(Lamp::spot().ray(&Mat4::ZERO).is_none());
    }
}
