use serde::{Deserialize, Serialize};

use crate::component::Component;

/// Draws the material of its object over the whole picture, behind everything see-through.
/// The shader knows how far away each pixel is, for clouds, haze and water from below.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenEffect {
    /// The size of its own picture. 1 is full size, 0.5 is four times faster and less sharp.
    pub scale: f32,
    /// How much of the last picture stays, from 0 to 0.98. It hides the noise of a fast shader.
    pub smoothing: f32,
    /// A higher one is drawn later, on top of the others.
    pub order: i32,
}

impl Component for ScreenEffect {}

impl Default for ScreenEffect {
    fn default() -> Self {
        Self { scale: 1.0, smoothing: 0.0, order: 0 }
    }
}

impl ScreenEffect {
    pub const MOST_SMOOTHING: f32 = 0.98;

    pub(crate) fn picture_size(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let scale = if self.scale.is_finite() { self.scale.clamp(0.1, 1.0) } else { 1.0 };
        let part = |size: u32| ((size as f32 * scale).round() as u32).max(1);
        (part(width), part(height))
    }

    pub(crate) fn smoothing(&self) -> f32 {
        if self.smoothing > 0.0 { self.smoothing.min(Self::MOST_SMOOTHING) } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_numbers_still_give_a_picture() {
        let size = |scale| ScreenEffect { scale, ..Default::default() }.picture_size((1600, 900));
        assert_eq!((size(0.5), size(1.0), size(7.0)), ((800, 450), (1600, 900), (1600, 900)));
        assert_eq!((size(0.0), size(f32::NAN)), ((160, 90), (1600, 900)));
        let smoothing = |smoothing| ScreenEffect { smoothing, ..Default::default() }.smoothing();
        assert_eq!((smoothing(-1.0), smoothing(f32::NAN), smoothing(3.0)), (0.0, 0.0, 0.98));
    }
}
