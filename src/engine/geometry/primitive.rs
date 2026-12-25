use serde::{Deserialize, Serialize};

use super::{CapsuleGeo, CubeGeo, Geometry, IGeo, PlaneGeo, SphereGeo};

/// A built-in shape with its settings, so the editor can show and change them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Primitive {
    Cube,
    Sphere {
        radius: f32,
        segments: u32,
        rings: u32,
    },
    Capsule {
        radius: f32,
        height: f32,
        segments: u32,
        rings: u32,
    },
    Plane {
        size: f32,
        // older scenes do not have it
        #[serde(default = "one")]
        segments: u32,
    },
}

fn one() -> u32 {
    1
}

impl Primitive {
    pub const ALL: [Self; 4] = [
        Self::Cube,
        Self::Sphere { radius: 0.5, segments: 30, rings: 30 },
        Self::Capsule { radius: 0.5, height: 1.0, segments: 30, rings: 15 },
        Self::Plane { size: 10.0, segments: 1 },
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cube => "Cube",
            Self::Sphere { .. } => "Sphere",
            Self::Capsule { .. } => "Capsule",
            Self::Plane { .. } => "Plane",
        }
    }
}

impl IGeo for Primitive {
    fn build(&self) -> Geometry {
        match *self {
            Self::Cube => CubeGeo.build(),
            Self::Sphere { radius, segments, rings } => {
                SphereGeo::new(radius, segments, rings).build()
            }
            Self::Capsule { radius, height, segments, rings } => {
                CapsuleGeo::new(radius, height, segments, rings).build()
            }
            Self::Plane { size, segments } => PlaneGeo::new(size, segments).build(),
        }
    }
}
