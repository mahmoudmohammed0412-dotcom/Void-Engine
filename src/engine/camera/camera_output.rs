use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Where the picture of a camera is on the screen, and what is in it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraOutput {
    /// The lower left corner of its picture. The whole screen goes from 0 to 1.
    pub area_position: Vec2,
    pub area_size: Vec2,
    /// A picture with a higher order is on top.
    pub order: i32,
    /// Bit 3 is switched on when it sees the objects on layer 3.
    pub layers: u32,
    /// Its picture has the game UI on top.
    pub show_ui: bool,
    /// The UI already fits the size of the picture. This makes it bigger or smaller.
    pub ui_scale: f32,
}

impl Default for CameraOutput {
    fn default() -> Self {
        Self {
            area_position: Vec2::ZERO,
            area_size: Vec2::ONE,
            order: 0,
            layers: Self::ALL_LAYERS,
            show_ui: true,
            ui_scale: 1.0,
        }
    }
}

impl CameraOutput {
    /// An object is on one of the layers from 0 to 15.
    pub const LAYERS: u8 = 16;
    pub const ALL_LAYERS: u32 = (1 << Self::LAYERS) - 1;

    pub fn sees_layer(&self, layer: u8) -> bool {
        self.layers >> layer & 1 == 1
    }

    pub fn set_layout(&mut self, layout: Layout) {
        (self.area_position, self.area_size) = layout.area();
    }

    /// None when the area is not one of the usual ones.
    pub fn layout(&self) -> Option<Layout> {
        let area = (self.area_position, self.area_size);
        Layout::ALL.into_iter().find(|layout| layout.area() == area)
    }
}

/// The usual places for a picture on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    FullScreen,
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// A small picture in the upper right corner.
    Corner,
}

impl Layout {
    pub const ALL: [Self; 10] = [
        Self::FullScreen,
        Self::LeftHalf,
        Self::RightHalf,
        Self::TopHalf,
        Self::BottomHalf,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::Corner,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::FullScreen => "Full Screen",
            Self::LeftHalf => "Left Half",
            Self::RightHalf => "Right Half",
            Self::TopHalf => "Top Half",
            Self::BottomHalf => "Bottom Half",
            Self::TopLeft => "Top Left",
            Self::TopRight => "Top Right",
            Self::BottomLeft => "Bottom Left",
            Self::BottomRight => "Bottom Right",
            Self::Corner => "Corner",
        }
    }

    /// The lower left corner and the size.
    pub fn area(self) -> (Vec2, Vec2) {
        let (x, y, width, height) = match self {
            Self::FullScreen => (0.0, 0.0, 1.0, 1.0),
            Self::LeftHalf => (0.0, 0.0, 0.5, 1.0),
            Self::RightHalf => (0.5, 0.0, 0.5, 1.0),
            Self::TopHalf => (0.0, 0.5, 1.0, 0.5),
            Self::BottomHalf => (0.0, 0.0, 1.0, 0.5),
            Self::TopLeft => (0.0, 0.5, 0.5, 0.5),
            Self::TopRight => (0.5, 0.5, 0.5, 0.5),
            Self::BottomLeft => (0.0, 0.0, 0.5, 0.5),
            Self::BottomRight => (0.5, 0.0, 0.5, 0.5),
            Self::Corner => (0.72, 0.7, 0.25, 0.25),
        };
        (Vec2::new(x, y), Vec2::new(width, height))
    }
}
