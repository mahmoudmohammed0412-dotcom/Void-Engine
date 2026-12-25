use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::{Geometry, IGeo};

pub struct SphereGeo {
    radius: f32,
    segments: u32,
    rings: u32,
}

impl Default for SphereGeo {
    fn default() -> Self {
        Self::new(1.0, 30, 30)
    }
}

impl SphereGeo {
    pub fn new(radius: f32, segments: u32, rings: u32) -> Self {
        Self { radius, segments, rings }
    }
}

impl IGeo for SphereGeo {
    fn build(&self) -> Geometry {
        let mut geometry = Geometry::default();
        for y in 0..=self.rings {
            let v = y as f32 / self.rings as f32;
            let phi = v * PI; // 0 → π (latitude)
            for x in 0..=self.segments {
                let u = x as f32 / self.segments as f32;
                let theta = u * TAU; // 0 → 2π (longitude)
                let normal = Vec3::new(theta.cos() * phi.sin(), phi.cos(), theta.sin() * phi.sin());
                let color = Vec3::new(0.2 + 0.8 * (1.0 - v), 0.3 + 0.5 * (1.0 - v), 1.0);
                geometry.push(normal * self.radius, normal, Vec2::new(u, 1.0 - v), color);
            }
        }
        geometry.push_rings(0, self.segments, self.rings);
        geometry
    }
}
