use serde::{Deserialize, Serialize};

use crate::graphics_card::GraphicsCard;

/// The options for `Graphics::anti_aliasing`. 0 is off.
pub const SAMPLES: [u32; 4] = [0, 2, 4, 8];
/// The options for `Graphics::texture_sharpness`. 1 is off.
pub const SHARPNESS: [u32; 5] = [1, 2, 4, 8, 16];
/// The options for `Graphics::shadows`. 0 is off.
pub const SHADOWS: [u32; 4] = [0, 1024, 2048, 4096];

const MIN_SCALE: f32 = 0.25;
const MAX_SCALE: f32 = 2.0;
pub const MIN_DISTANCE: f32 = 5.0;
pub const MAX_DISTANCE: f32 = 1000.0;
const MIN_FPS: u32 = 10;

// not in the core of OpenGL 3.3, but every graphics card has it
const TEXTURE_MAX_ANISOTROPY: u32 = 0x84FE;
const MAX_TEXTURE_MAX_ANISOTROPY: u32 = 0x84FF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    /// Anti-aliasing, texture sharpness, shadows, HDR, render scale and ambient occlusion.
    fn values(self) -> (u32, u32, u32, bool, f32, bool) {
        match self {
            Self::Low => (0, 1, 0, false, 0.75, false),
            Self::Medium => (2, 4, 1024, true, 1.0, true),
            Self::High => (4, 16, 2048, true, 1.0, true),
        }
    }
}

/// How good the picture is, and how much work it is for the graphics card.
/// A change works from the next frame on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graphics {
    /// Smooth edges: 0 is off, or 2, 4 or 8.
    pub anti_aliasing: u32,
    /// Keeps the ground sharp when you look along it: 1 is off, 16 is the best.
    pub texture_sharpness: u32,
    /// How many pixels wide a shadow map is: 0 is off, or 1024, 2048 or 4096.
    pub shadows: u32,
    /// How far from the camera there are shadows. Less makes them sharper.
    pub shadow_distance: f32,
    /// Light can be brighter than white, and bright things glow. See `Scene::effects`.
    pub hdr: bool,
    /// The size of the picture of the scene. 0.5 is half as wide and high, and faster.
    pub render_scale: f32,
    /// Darker corners, where the scene has them. See `Effects::ambient_occlusion`.
    pub ambient_occlusion: bool,
    /// Waits for the screen, so the picture has no torn lines.
    pub vsync: bool,
    /// 0 is no limit.
    pub fps_limit: u32,
    /// The game uses it from its next start on. In the editor it changes only the game.
    pub card: GraphicsCard,
}

impl Default for Graphics {
    fn default() -> Self {
        let (anti_aliasing, texture_sharpness, shadows, hdr, render_scale, ambient_occlusion) =
            Quality::High.values();
        Self {
            anti_aliasing,
            texture_sharpness,
            shadows,
            shadow_distance: 60.0,
            hdr,
            render_scale,
            ambient_occlusion,
            vsync: true,
            fps_limit: 0,
            card: GraphicsCard::Automatic,
        }
    }
}

impl Graphics {
    /// None when the values are not the ones of a preset.
    pub fn quality(&self) -> Option<Quality> {
        let values = (
            self.anti_aliasing,
            self.texture_sharpness,
            self.shadows,
            self.hdr,
            self.render_scale,
            self.ambient_occlusion,
        );
        Quality::ALL.into_iter().find(|quality| quality.values() == values)
    }

    /// Leaves the shadow distance, VSync, the FPS limit and the card as they are.
    pub fn set_quality(&mut self, quality: Quality) {
        (
            self.anti_aliasing,
            self.texture_sharpness,
            self.shadows,
            self.hdr,
            self.render_scale,
            self.ambient_occlusion,
        ) = quality.values();
    }

    /// Only what the graphics card can do. 0 is off.
    pub fn samples(&self, limits: &GraphicsLimits) -> u32 {
        let wanted = self.anti_aliasing.min(limits.samples);
        SAMPLES.into_iter().rfind(|samples| *samples <= wanted).unwrap_or(0)
    }

    pub fn sharpness(&self, limits: &GraphicsLimits) -> u32 {
        self.texture_sharpness.clamp(1, limits.sharpness.max(1))
    }

    pub fn shadow_size(&self) -> u32 {
        SHADOWS.into_iter().rfind(|size| *size <= self.shadows).unwrap_or(0)
    }

    /// How many pixels wide the map of a spotlight is. It covers less than the ones of the sun.
    pub(crate) fn spot_shadow_size(&self) -> u32 {
        self.shadow_size() / 2
    }

    pub fn shadow_distance(&self) -> f32 {
        let distance = self.shadow_distance;
        if distance.is_finite() { distance.clamp(MIN_DISTANCE, MAX_DISTANCE) } else { 60.0 }
    }

    /// The size of the picture for a place with this size on the screen.
    pub fn picture_size(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let scale = self.render_scale;
        let scale = if scale.is_finite() { scale.clamp(MIN_SCALE, MAX_SCALE) } else { 1.0 };
        let resize = |size: u32| ((size as f32 * scale).round() as u32).max(1);
        (resize(width), resize(height))
    }

    /// None when there is no limit.
    pub fn frame_time(&self) -> Option<std::time::Duration> {
        let fps = (self.fps_limit > 0).then(|| self.fps_limit.max(MIN_FPS))?;
        Some(std::time::Duration::from_secs_f64(1.0 / f64::from(fps)))
    }
}

/// The best that this graphics card can do.
#[derive(Clone, Copy, Debug)]
pub struct GraphicsLimits {
    pub samples: u32,
    pub sharpness: u32,
}

impl GraphicsLimits {
    pub(crate) fn read() -> Self {
        let (mut samples, mut sharpness) = (0, 1.0);
        unsafe {
            gl::GetIntegerv(gl::MAX_SAMPLES, &mut samples);
            // a card without it leaves the 1 and reports an error
            gl::GetFloatv(MAX_TEXTURE_MAX_ANISOTROPY, &mut sharpness);
            gl::GetError();
        }
        Self { samples: samples.max(0) as u32, sharpness: sharpness as u32 }
    }

    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self { samples: 8, sharpness: 16 }
    }
}

/// For the texture that is in use.
pub(crate) fn sharpen_texture(sharpness: u32) {
    unsafe { gl::TexParameterf(gl::TEXTURE_2D, TEXTURE_MAX_ANISOTROPY, sharpness as f32) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_is_known_by_its_values() {
        let mut graphics = Graphics { fps_limit: 60, ..Default::default() };
        for quality in Quality::ALL {
            graphics.set_quality(quality);
            assert_eq!(graphics.quality(), Some(quality));
        }
        assert_eq!(graphics.fps_limit, 60);
        graphics.anti_aliasing = 8;
        assert_eq!(graphics.quality(), None);
    }

    #[test]
    fn strange_values_become_possible_ones() {
        let limits = GraphicsLimits { samples: 4, sharpness: 8 };
        let graphics = |anti_aliasing, texture_sharpness, render_scale| Graphics {
            anti_aliasing,
            texture_sharpness,
            render_scale,
            fps_limit: 1,
            ..Default::default()
        };
        let high = graphics(100, 100, 100.0);
        assert_eq!((high.samples(&limits), high.sharpness(&limits)), (4, 8));
        assert_eq!(high.picture_size((100, 50)), (200, 100));
        assert_eq!(high.frame_time().unwrap().as_millis(), 100);

        let low = graphics(3, 0, f32::NAN);
        assert_eq!((low.samples(&limits), low.sharpness(&limits)), (2, 1));
        assert_eq!(low.picture_size((100, 0)), (100, 1));
        assert_eq!(Graphics::default().frame_time(), None);
    }
}
