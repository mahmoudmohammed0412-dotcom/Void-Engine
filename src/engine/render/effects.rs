use serde::{Deserialize, Serialize};

/// What happens to the picture of a scene before the player sees it.
/// It needs `Graphics::hdr`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// How bright the picture is. 1 changes nothing.
    pub exposure: f32,
    /// How strong the light around bright things is. 0 is none.
    pub glow: f32,
    /// How bright a thing must be to glow. 1 is white.
    pub glow_threshold: f32,
    /// Keeps the detail in very bright places. Without it, all colors stay exactly the same.
    pub soft_highlights: bool,
}

impl Default for Effects {
    fn default() -> Self {
        Self { exposure: 1.0, glow: 0.5, glow_threshold: 1.0, soft_highlights: true }
    }
}

impl Effects {
    /// Sprites keep the colors of their pictures.
    pub fn flat() -> Self {
        Self { soft_highlights: false, ..Default::default() }
    }
}
