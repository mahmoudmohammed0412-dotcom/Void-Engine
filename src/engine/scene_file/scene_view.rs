use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Where the editor looks at the scene from. It is saved next to the scene.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneView {
    pub position: Vec3,
    pub rotation: Vec3,
    pub distance: f32,
    /// The 2D view.
    #[serde(default)]
    pub flat: bool,
}
