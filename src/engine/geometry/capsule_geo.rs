use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3};

use super::{Geometry, IGeo};

pub struct CapsuleGeo {
    radius: f32,
    height: f32,
    segments: u32,
    rings: u32,
}

impl Default for CapsuleGeo {
    fn default() -> Self {
        Self::new(1.0, 2.0, 100, 30)
    }
}

impl CapsuleGeo {
    /// `height` is the height of the cylinder, without the two half spheres.
    pub fn new(radius: f32, height: f32, segments: u32, rings: u32) -> Self {
        Self { radius, height, segments, rings }
    }

    /// `side` is 1 for the top half sphere and -1 for the bottom one.
    fn push_half_sphere(&self, geometry: &mut Geometry, side: f32, color: Vec3) {
        let start = geometry.vertex.len() as u32;
        let center = Vec3::Y * side * self.height / 2.0;
        for y in 0..=self.rings {
            let v = y as f32 / self.rings as f32;
            let phi = v * FRAC_PI_2; // 0 → π/2
            for x in 0..=self.segments {
                let u = x as f32 / self.segments as f32;
                let theta = u * TAU;
                let normal =
                    Vec3::new(theta.cos() * phi.cos(), side * phi.sin(), theta.sin() * phi.cos());
                let uv_y = if side > 0.0 { 1.0 - v * 0.5 } else { 0.5 - v * 0.5 };
                geometry.push(normal * self.radius + center, normal, Vec2::new(u, uv_y), color);
            }
        }
        geometry.push_rings(start, self.segments, self.rings);
    }

    fn push_cylinder(&self, geometry: &mut Geometry, color: Vec3) {
        let start = geometry.vertex.len() as u32;
        for (t, y) in [(0.0, -self.height / 2.0), (1.0, self.height / 2.0)] {
            for x in 0..=self.segments {
                let u = x as f32 / self.segments as f32;
                let theta = u * TAU;
                let normal = Vec3::new(theta.cos(), 0.0, theta.sin());
                let vertex = normal * self.radius + Vec3::Y * y;
                geometry.push(vertex, normal, Vec2::new(u, 0.5 + t * 0.5), color);
            }
        }
        geometry.push_rings(start, self.segments, 1);
    }
}

impl IGeo for CapsuleGeo {
    fn build(&self) -> Geometry {
        let mut geometry = Geometry::default();
        self.push_half_sphere(&mut geometry, 1.0, Vec3::new(0.5, 0.7, 1.0));
        self.push_cylinder(&mut geometry, Vec3::new(0.2, 0.5, 1.0));
        self.push_half_sphere(&mut geometry, -1.0, Vec3::new(0.0, 0.4, 1.0));
        geometry
    }
}
