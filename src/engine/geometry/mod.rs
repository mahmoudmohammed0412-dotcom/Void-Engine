mod capsule_geo;
mod cube_geo;
mod plane_geo;
mod primitive;
mod simplify;
mod sphere_geo;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub use capsule_geo::CapsuleGeo;
pub use cube_geo::CubeGeo;
pub use plane_geo::PlaneGeo;
pub use primitive::Primitive;
pub(crate) use simplify::simplify;
pub use sphere_geo::SphereGeo;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    pub vertex: Vec<Vec3>,
    pub index: Vec<u32>,
    pub uv: Vec<Vec2>,
    pub color: Vec<Vec3>,
    pub normal: Vec<Vec3>,
}

/// A shape that can build its own geometry.
pub trait IGeo {
    fn build(&self) -> Geometry;
}

impl Geometry {
    fn push(&mut self, vertex: Vec3, normal: Vec3, uv: Vec2, color: Vec3) {
        self.vertex.push(vertex);
        self.normal.push(normal);
        self.uv.push(uv);
        self.color.push(color);
    }

    /// Joins `rings` strips of quads. Every ring has `segments + 1` vertices.
    fn push_rings(&mut self, start: u32, segments: u32, rings: u32) {
        let verts_per_ring = segments + 1;
        for y in 0..rings {
            for x in 0..segments {
                let i0 = start + y * verts_per_ring + x;
                let i1 = i0 + verts_per_ring;
                self.index.extend([i0, i1, i0 + 1, i0 + 1, i1, i1 + 1]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(geometry: &Geometry) {
        let count = geometry.vertex.len();
        assert!(count > 0 && geometry.index.len().is_multiple_of(3));
        assert_eq!(geometry.uv.len(), count);
        assert_eq!(geometry.color.len(), count);
        assert_eq!(geometry.normal.len(), count);
        assert!(geometry.index.iter().all(|&i| (i as usize) < count));
        assert!(geometry.normal.iter().all(|n| (n.length() - 1.0).abs() < 1e-4));
    }

    #[test]
    fn shapes_are_consistent() {
        check(&CubeGeo.build());
        check(&SphereGeo::new(5.0, 30, 100).build());
        check(&CapsuleGeo::default().build());
        for primitive in Primitive::ALL {
            check(&primitive.build());
        }
        assert_eq!(CubeGeo.build().index.len(), 36);
        assert_eq!(SphereGeo::new(1.0, 30, 30).build().vertex.len(), 31 * 31);
    }

    #[test]
    fn capsule_has_the_right_height() {
        let capsule = CapsuleGeo::new(1.0, 2.0, 30, 30).build();
        let top = capsule.vertex.iter().map(|v| v.y).fold(f32::MIN, f32::max);
        let bottom = capsule.vertex.iter().map(|v| v.y).fold(f32::MAX, f32::min);
        assert!((top - 2.0).abs() < 1e-5 && (bottom + 2.0).abs() < 1e-5);
    }
}
