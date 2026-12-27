use serde::{Deserialize, Serialize};

use crate::component::Component;

/// How the elements below a UiLayout are arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLayoutKind {
    /// Next to each other.
    Row,
    /// Under each other.
    #[default]
    Column,
    /// Rows with the same number of elements.
    Grid,
}

impl UiLayoutKind {
    pub const ALL: [Self; 3] = [Self::Row, Self::Column, Self::Grid];

    pub fn name(self) -> &'static str {
        match self {
            Self::Row => "Row",
            Self::Column => "Column",
            Self::Grid => "Grid",
        }
    }
}

/// Where the elements are along the layout: from left to right, or from top to bottom in a column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutAlign {
    #[default]
    Start,
    Center,
    End,
    /// The first and the last one touch the sides, the others share the space.
    SpaceBetween,
}

impl LayoutAlign {
    pub const ALL: [Self; 4] = [Self::Start, Self::Center, Self::End, Self::SpaceBetween];

    pub fn name(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Center => "Center",
            Self::End => "End",
            Self::SpaceBetween => "Space Between",
        }
    }
}

/// Where the elements are across the layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossAlign {
    Start,
    #[default]
    Center,
    End,
    /// They become as big as the layout.
    Stretch,
}

impl CrossAlign {
    pub const ALL: [Self; 4] = [Self::Start, Self::Center, Self::End, Self::Stretch];

    pub fn name(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Center => "Center",
            Self::End => "End",
            Self::Stretch => "Stretch",
        }
    }
}

/// Arranges the elements below this object, so they need no positions.
/// One with the anchor `Stretch` stays out of it, and fills the whole layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiLayout {
    pub kind: UiLayoutKind,
    /// Only a Grid uses it.
    pub columns: u32,
    /// Between the elements.
    pub spacing: f32,
    /// Between the elements and the sides.
    pub padding: f32,
    pub align: LayoutAlign,
    pub cross_align: CrossAlign,
}

impl UiLayout {
    pub const MAX_COLUMNS: u32 = 100;

    pub fn new(kind: UiLayoutKind, spacing: f32, padding: f32) -> Self {
        Self { kind, spacing, padding, ..Default::default() }
    }
}

impl Default for UiLayout {
    fn default() -> Self {
        Self {
            kind: UiLayoutKind::Column,
            columns: 3,
            spacing: 10.0,
            padding: 10.0,
            align: LayoutAlign::Start,
            cross_align: CrossAlign::Center,
        }
    }
}

impl Component for UiLayout {}
