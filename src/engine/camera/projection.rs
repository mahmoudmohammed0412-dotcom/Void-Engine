use serde::{Deserialize, Serialize};

/// How a camera makes a flat picture of the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Projection {
    /// Far things are smaller, for 3D.
    #[default]
    Perspective,
    /// Things have the same size at any distance, for 2D.
    Orthographic,
}

impl Projection {
    pub const ALL: [Self; 2] = [Self::Perspective, Self::Orthographic];

    pub fn name(self) -> &'static str {
        match self {
            Self::Perspective => "Perspective",
            Self::Orthographic => "Orthographic",
        }
    }
}
