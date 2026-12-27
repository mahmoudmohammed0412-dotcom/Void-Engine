use glam::{Vec2, Vec4};
use serde::{Deserialize, Serialize};

use crate::component::Component;

/// The side of the parent, or of the screen, that an element stays at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    /// Fills the parent. The position and the size are not used.
    Stretch,
}

impl Anchor {
    pub const ALL: [Self; 10] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Center,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
        Self::Stretch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top Left",
            Self::Top => "Top",
            Self::TopRight => "Top Right",
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
            Self::BottomLeft => "Bottom Left",
            Self::Bottom => "Bottom",
            Self::BottomRight => "Bottom Right",
            Self::Stretch => "Stretch",
        }
    }

    /// From 0 at the top left to 1 at the bottom right.
    fn part(self) -> Vec2 {
        let x = match self {
            Self::TopLeft | Self::Left | Self::BottomLeft => 0.0,
            Self::TopRight | Self::Right | Self::BottomRight => 1.0,
            _ => 0.5,
        };
        let y = match self {
            Self::TopLeft | Self::Top | Self::TopRight => 0.0,
            Self::BottomLeft | Self::Bottom | Self::BottomRight => 1.0,
            _ => 0.5,
        };
        Vec2::new(x, y)
    }
}

/// A place on the screen, in pixels. y grows down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn size(self) -> Vec2 {
        self.max - self.min
    }

    pub fn contains(self, point: Vec2) -> bool {
        point.cmpge(self.min).all() && point.cmplt(self.max).all()
    }
}

/// Puts an object on the screen, not in the world. The sizes are for a screen of 1280 x 720,
/// and grow with a bigger one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RectTransform {
    pub anchor: Anchor,
    /// From the anchor, to the right and up. Not used when a UiLayout above it arranges the element.
    pub position: Vec2,
    pub size: Vec2,
    /// Its part of the free space in a row or a column. 0 keeps the size.
    pub grow: f32,
    /// As big as its text, or as what its UiLayout arranges.
    pub fit: bool,
}

impl Default for RectTransform {
    fn default() -> Self {
        Self {
            anchor: Anchor::Center,
            position: Vec2::ZERO,
            size: Vec2::splat(100.0),
            grow: 0.0,
            fit: false,
        }
    }
}

impl RectTransform {
    pub fn new(anchor: Anchor, position: Vec2, size: Vec2) -> Self {
        Self { anchor, position, size, ..Default::default() }
    }

    pub fn place(&self, parent: Rect, scale: f32) -> Rect {
        if self.anchor == Anchor::Stretch {
            return parent;
        }
        self.place_size(parent, self.size.max(Vec2::ZERO) * scale, scale)
    }

    /// `size` is in pixels.
    pub(super) fn place_size(&self, parent: Rect, size: Vec2, scale: f32) -> Rect {
        if self.anchor == Anchor::Stretch {
            return parent;
        }
        let position = Vec2::new(self.position.x, -self.position.y) * scale;
        let min = parent.min + (parent.size() - size) * self.anchor.part() + position;
        Rect { min, max: min + size }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

impl Align {
    pub const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }
}

/// Words inside the RectTransform of the object. A long line continues on the next one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiText {
    pub text: String,
    pub size: f32,
    pub color: Vec4,
    pub align: Align,
    /// Makes it easy to read in front of a bright picture.
    pub shadow: bool,
}

impl Default for UiText {
    fn default() -> Self {
        Self {
            text: "Text".to_string(),
            size: 28.0,
            color: Vec4::ONE,
            align: Align::Center,
            shadow: true,
        }
    }
}

/// A picture, or a plain color without a texture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiImage {
    pub color: Vec4,
    /// A file in the assets folder, such as `Textures/heart.png`.
    pub texture: Option<String>,
    /// The part that shows, from the left. Use it for a health bar: 0 is empty and 1 is full.
    pub fill: f32,
    /// Round corners, in pixels.
    pub rounding: f32,
}

impl Default for UiImage {
    fn default() -> Self {
        Self { color: Vec4::ONE, texture: None, fill: 1.0, rounding: 0.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ButtonAction {
    /// Only the scripts of the object hear about it, in `on_click`.
    #[default]
    None,
    LoadScene(String),
    Quit,
}

/// Can be clicked. The scripts of the object get `on_click`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiButton {
    pub action: ButtonAction,
    /// The arrow keys and gamepads can select it. Switch it off for a button that shows while
    /// the player moves with them.
    pub navigation: bool,
}

impl Default for UiButton {
    fn default() -> Self {
        Self { action: ButtonAction::None, navigation: true }
    }
}

impl Component for RectTransform {}
impl Component for UiText {}
impl Component for UiImage {}
impl Component for UiButton {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_stay_at_their_side() {
        let screen = Rect { min: Vec2::new(100.0, 50.0), max: Vec2::new(1100.0, 550.0) };
        let place = |anchor, x, y| {
            RectTransform::new(anchor, Vec2::new(x, y), Vec2::new(200.0, 100.0)).place(screen, 0.5)
        };
        // 20 right and 10 down of the corner, half as big
        let corner = place(Anchor::TopLeft, 20.0, -10.0);
        assert_eq!((corner.min, corner.size()), (Vec2::new(110.0, 55.0), Vec2::new(100.0, 50.0)));
        let corner = place(Anchor::BottomRight, 0.0, 0.0);
        assert_eq!(corner.max, screen.max);
        let middle = place(Anchor::Center, 0.0, 0.0);
        assert_eq!((middle.min + middle.max) / 2.0, Vec2::new(600.0, 300.0));
        assert_eq!(place(Anchor::Stretch, 5.0, 5.0), screen);
        assert!(corner.contains(corner.min) && !corner.contains(corner.max));
    }
}
