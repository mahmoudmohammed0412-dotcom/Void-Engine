use glam::{Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use crate::component::Component;

/// How many pixels of a picture are one unit in the world.
const PIXELS_PER_UNIT: f32 = 100.0;

/// A flat picture in the world, for 2D. It has its own colors, so it needs no light.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteRender {
    /// A picture in the assets folder, such as `Textures/hero.png`. None is a plain rectangle.
    pub texture: Option<String>,
    /// The picture is multiplied by it. The last value is the opacity.
    pub color: Vec4,
    /// Width and height in the world, before the scale of the object.
    pub size: Vec2,
    /// A higher layer is in front, whatever the z position is.
    pub layer: i32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Sharp pixels instead of smooth ones.
    pub pixel_art: bool,
    /// How many frames are next to each other in the picture.
    pub columns: u32,
    /// How many rows of frames are in the picture.
    pub rows: u32,
    /// The frame that shows. It counts from the top left, and starts again after the last one.
    pub frame: u32,
}

impl Component for SpriteRender {}

impl Default for SpriteRender {
    fn default() -> Self {
        Self {
            texture: None,
            color: Vec4::ONE,
            size: Vec2::ONE,
            layer: 0,
            flip_x: false,
            flip_y: false,
            pixel_art: false,
            columns: 1,
            rows: 1,
            frame: 0,
        }
    }
}

impl SpriteRender {
    pub fn new(texture: &str, size: Vec2) -> Self {
        Self { texture: Some(texture.to_string()), size, ..Self::default() }
    }

    /// The natural size of one frame, for a picture with this many pixels.
    pub fn fit_picture(&mut self, width: u32, height: u32) {
        let frames = Vec2::new(self.columns.max(1) as f32, self.rows.max(1) as f32);
        self.size = Vec2::new(width as f32, height as f32) / frames / PIXELS_PER_UNIT;
    }

    /// The lowest and the highest corner, before the transform.
    pub fn bounds(&self) -> [Vec3; 2] {
        let half = (self.size.abs() / 2.0).extend(0.0);
        [-half, half]
    }

    /// The part of the picture that shows: the bottom left and the top right corner, from 0 to 1.
    /// `inset` keeps the neighbor frames out of the edges.
    pub(crate) fn picture_part(&self, inset: Vec2) -> [Vec2; 2] {
        let (columns, rows) = (self.columns.max(1), self.rows.max(1));
        let (mut low, mut high) = (Vec2::ZERO, Vec2::ONE);
        if columns > 1 || rows > 1 {
            let frame = u64::from(self.frame) % (u64::from(columns) * u64::from(rows));
            let column = (frame % u64::from(columns)) as f32;
            let row = (frame / u64::from(columns)) as f32;
            let size = Vec2::new(1.0 / columns as f32, 1.0 / rows as f32);
            // pictures are loaded upside down for OpenGL, so the first row is at the top
            low = Vec2::new(column * size.x, 1.0 - (row + 1.0) * size.y);
            high = low + size;
            low += inset;
            high -= inset;
        }
        if self.flip_x {
            std::mem::swap(&mut low.x, &mut high.x);
        }
        if self.flip_y {
            std::mem::swap(&mut low.y, &mut high.y);
        }
        [low, high]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_go_from_the_top_left() {
        let mut sprite = SpriteRender { columns: 4, rows: 2, ..Default::default() };
        let mut part = |frame, flip_x| {
            (sprite.frame, sprite.flip_x) = (frame, flip_x);
            sprite.picture_part(Vec2::ZERO)
        };
        assert_eq!(part(0, false), [Vec2::new(0.0, 0.5), Vec2::new(0.25, 1.0)]);
        assert_eq!(part(5, false), [Vec2::new(0.25, 0.0), Vec2::new(0.5, 0.5)]);
        assert_eq!(part(8, false), part(0, false));
        assert_eq!(part(0, true), [Vec2::new(0.25, 0.5), Vec2::new(0.0, 1.0)]);

        sprite.fit_picture(400, 100);
        assert_eq!(sprite.size, Vec2::new(1.0, 0.5));
        assert_eq!(SpriteRender::default().picture_part(Vec2::ONE), [Vec2::ZERO, Vec2::ONE]);
    }
}
