use glam::Vec3;
use serde::{Deserialize, Serialize};

/// What happens to the picture of a scene before the player sees it.
/// Most of it needs `Graphics::hdr`.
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
    /// 1 changes nothing. More makes dark places darker and bright ones brighter.
    pub contrast: f32,
    /// 1 changes nothing, 0 is gray.
    pub saturation: f32,
    /// All colors are multiplied by it.
    pub tint: Vec3,
    /// How dark the corners are. 0 changes nothing.
    pub vignette: f32,
    /// Rays of light around the sun, where nothing covers it. 0 is none.
    pub sun_shafts: f32,
    /// Spots of light in the lens of the camera. 0 is none.
    pub lens_flare: f32,
    /// Blurs the sides of the picture away from its middle, as when moving fast. 0 is none.
    pub speed_blur: f32,
    /// Colored edges at the sides of the picture, as in a real lens. 0 is none.
    pub fringe: f32,
    /// The noise of film. 0 is none.
    pub grain: f32,
    /// How dark corners and the places under things are (SSAO). 0 is none, 1 is natural.
    /// It needs `Graphics::ambient_occlusion`, but not `Graphics::hdr`.
    pub ambient_occlusion: f32,
    /// How far away a thing can be to make a place darker.
    pub ambient_occlusion_radius: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            glow: 0.5,
            glow_threshold: 1.0,
            soft_highlights: true,
            contrast: 1.0,
            saturation: 1.0,
            tint: Vec3::ONE,
            vignette: 0.0,
            sun_shafts: 0.0,
            lens_flare: 0.0,
            speed_blur: 0.0,
            fringe: 0.0,
            grain: 0.0,
            ambient_occlusion: 0.0,
            ambient_occlusion_radius: 0.6,
        }
    }
}

impl Effects {
    /// Sprites keep the colors of their pictures.
    pub fn flat() -> Self {
        Self { soft_highlights: false, ..Default::default() }
    }
}
