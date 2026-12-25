use glam::{Vec2, Vec3};

use super::{Geometry, IGeo};

/// A cube with a side of 1 around the origin.
pub struct CubeGeo;

const UVS: [Vec2; 4] =
    [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];

/// normal, direction of u, color. The direction of v is normal x u.
const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::Z, Vec3::X, Vec3::new(1.0, 0.0, 0.0)), // front - red
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::new(0.0, 1.0, 0.0)), // back - green
    (Vec3::NEG_X, Vec3::Z, Vec3::new(0.0, 0.0, 1.0)), // left - blue
    (Vec3::X, Vec3::NEG_Z, Vec3::new(1.0, 1.0, 0.0)), // right - yellow
    (Vec3::Y, Vec3::X, Vec3::new(1.0, 0.0, 1.0)), // top - magenta
    (Vec3::NEG_Y, Vec3::X, Vec3::new(0.0, 1.0, 1.0)), // bottom - cyan
];

impl IGeo for CubeGeo {
    fn build(&self) -> Geometry {
        let mut geometry = Geometry::default();
        for (normal, u, color) in FACES {
            let start = geometry.vertex.len() as u32;
            let v = normal.cross(u);
            for uv in UVS {
                let vertex = normal * 0.5 + u * (uv.x - 0.5) + v * (uv.y - 0.5);
                geometry.push(vertex, normal, uv, color);
            }
            geometry.index.extend([0, 1, 2, 2, 3, 0].map(|i| start + i));
        }
        geometry
    }
}
