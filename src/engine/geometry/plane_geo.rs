use glam::{Vec2, Vec3};

use super::{Geometry, IGeo};

/// A flat square that looks up.
pub struct PlaneGeo {
    size: f32,
    /// More of them let a shader bend it.
    segments: u32,
}

impl Default for PlaneGeo {
    fn default() -> Self {
        Self::new(10.0, 1)
    }
}

impl PlaneGeo {
    pub fn new(size: f32, segments: u32) -> Self {
        Self { size, segments: segments.max(1) }
    }
}

impl IGeo for PlaneGeo {
    fn build(&self) -> Geometry {
        let mut geometry = Geometry::default();
        let row = self.segments + 1;
        for index in 0..row * row {
            let place = Vec2::new((index % row) as f32, (index / row) as f32);
            let Vec2 { x, y: z } = place / self.segments as f32;
            let vertex = Vec3::new(x - 0.5, 0.0, z - 0.5) * self.size;
            geometry.push(vertex, Vec3::Y, Vec2::new(x, 1.0 - z), Vec3::ONE);
        }
        for z in 0..self.segments {
            for x in 0..self.segments {
                let back = z * row + x;
                let front = back + row;
                geometry.index.extend([front, front + 1, back + 1, back + 1, back, front]);
            }
        }
        geometry
    }
}
