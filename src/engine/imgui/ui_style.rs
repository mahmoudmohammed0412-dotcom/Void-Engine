use imgui::{Direction, Style, StyleColor};
use serde::{Deserialize, Serialize};

use super::Color;

/// How the user interface looks: flat dark panels, darker fields and one accent color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiStyle {
    pub text: TextSizes,
    pub colors: UiColors,
    pub sizes: UiSizes,
}

/// In pixels, for a screen without scaling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextSizes {
    pub size: f32,
    pub symbols: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiColors {
    pub text: Color,
    /// Names and notes.
    pub quiet_text: Color,
    /// Behind the panels: the menu, the toolbar and the tabs.
    pub background: Color,
    pub panel: Color,
    pub popup: Color,
    /// Around popups and fields.
    pub border: Color,
    /// A box to type in.
    pub field: Color,
    pub field_hovered: Color,
    pub field_active: Color,
    pub button: Color,
    pub button_hovered: Color,
    /// The title of a component.
    pub header: Color,
    pub header_hovered: Color,
    pub row_hovered: Color,
    /// The row of the selected object.
    pub selected: Color,
    pub accent: Color,
    pub separator: Color,
    /// Over everything behind a dialog.
    pub dim: Color,
    pub good: Color,
    pub warning: Color,
    pub error: Color,
}

/// In pixels, for a screen without scaling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiSizes {
    pub panel_padding: [f32; 2],
    /// Inside a field or a button. The second number makes them higher.
    pub field_padding: [f32; 2],
    /// Between two widgets, and between two lines.
    pub spacing: [f32; 2],
    pub field_rounding: f32,
    pub popup_rounding: f32,
    pub tab_rounding: f32,
    pub field_border: f32,
    pub indent: f32,
    pub scrollbar: f32,
}

impl TextSizes {
    pub const DEFAULT: Self = Self { size: 17.0, symbols: 14.0 };
}

impl Default for TextSizes {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl UiColors {
    pub const DEFAULT: Self = Self {
        text: Color::rgb(0xD9DBDF),
        quiet_text: Color::rgb(0x8D929B),
        background: Color::rgb(0x18191B),
        panel: Color::rgb(0x26282B),
        popup: Color::rgb(0x2A2C30),
        border: Color::rgb(0x3A3D43),
        field: Color::rgb(0x191A1C),
        field_hovered: Color::rgb(0x1F2124),
        field_active: Color::rgb(0x1B2634),
        button: Color::rgb(0x393C42),
        button_hovered: Color::rgb(0x484C54),
        header: Color::rgb(0x303338),
        header_hovered: Color::rgb(0x3A3E45),
        row_hovered: Color::rgb(0x34373C),
        selected: Color::rgb(0x2A5A94),
        accent: Color::rgb(0x4C94F8),
        separator: Color::rgb(0x36393F),
        dim: Color::rgb(0x000000).alpha(0.5),
        good: Color::rgb(0x66D67A),
        warning: Color::rgb(0xFFCC4D),
        error: Color::rgb(0xFF736B),
    };
}

impl Default for UiColors {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl UiSizes {
    pub const DEFAULT: Self = Self {
        panel_padding: [8.0, 6.0],
        field_padding: [7.0, 2.0],
        spacing: [6.0, 4.0],
        field_rounding: 3.0,
        popup_rounding: 6.0,
        tab_rounding: 4.0,
        field_border: 1.0,
        indent: 14.0,
        scrollbar: 10.0,
    };
}

impl Default for UiSizes {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl UiStyle {
    /// `scale` is 1.5 for a screen that Windows shows at 150%.
    pub fn apply(&self, style: &mut Style, scale: f32) {
        let sizes = &self.sizes;
        let px = |size: f32| (size * scale).round();
        let pair = |size: [f32; 2]| size.map(px);
        style.use_dark_colors();
        style.window_padding = pair(sizes.panel_padding);
        style.window_rounding = px(sizes.popup_rounding);
        style.window_border_size = 1.0;
        style.window_menu_button_position = Direction::None;
        style.child_rounding = px(sizes.field_rounding);
        style.child_border_size = 0.0;
        style.popup_rounding = px(sizes.popup_rounding);
        style.popup_border_size = 1.0;
        style.frame_padding = pair(sizes.field_padding);
        style.frame_rounding = px(sizes.field_rounding);
        style.frame_border_size = sizes.field_border;
        style.item_spacing = pair(sizes.spacing);
        style.item_inner_spacing = [px(6.0), px(4.0)];
        style.indent_spacing = px(sizes.indent);
        style.scrollbar_size = px(sizes.scrollbar);
        style.scrollbar_rounding = px(sizes.scrollbar / 2.0);
        style.grab_min_size = px(12.0);
        style.grab_rounding = px(sizes.field_rounding);
        style.tab_rounding = px(sizes.tab_rounding);
        style.color_button_position = Direction::Left;
        for (name, color) in self.colors.of_widgets() {
            style[name] = color.array();
        }
    }
}

impl UiColors {
    #[rustfmt::skip]
    fn of_widgets(&self) -> [(StyleColor, Color); 48] {
        let clear = Color::CLEAR;
        [
            (StyleColor::Text, self.text),
            (StyleColor::TextDisabled, self.quiet_text),
            (StyleColor::WindowBg, self.panel),
            (StyleColor::ChildBg, clear),
            (StyleColor::PopupBg, self.popup),
            (StyleColor::Border, self.border),
            (StyleColor::BorderShadow, clear),
            (StyleColor::FrameBg, self.field),
            (StyleColor::FrameBgHovered, self.field_hovered),
            (StyleColor::FrameBgActive, self.field_active),
            (StyleColor::TitleBg, self.background),
            (StyleColor::TitleBgActive, self.background),
            (StyleColor::TitleBgCollapsed, self.background),
            (StyleColor::MenuBarBg, self.background),
            (StyleColor::ScrollbarBg, clear),
            (StyleColor::ScrollbarGrab, self.button),
            (StyleColor::ScrollbarGrabHovered, self.button_hovered),
            (StyleColor::ScrollbarGrabActive, self.accent),
            (StyleColor::CheckMark, self.accent),
            (StyleColor::SliderGrab, self.accent),
            (StyleColor::SliderGrabActive, self.accent),
            (StyleColor::Button, self.button),
            (StyleColor::ButtonHovered, self.button_hovered),
            (StyleColor::ButtonActive, self.selected),
            (StyleColor::Header, self.selected),
            (StyleColor::HeaderHovered, self.row_hovered),
            (StyleColor::HeaderActive, self.selected),
            (StyleColor::Separator, self.separator),
            (StyleColor::SeparatorHovered, self.accent),
            (StyleColor::SeparatorActive, self.accent),
            (StyleColor::ResizeGrip, clear),
            (StyleColor::ResizeGripHovered, self.button_hovered),
            (StyleColor::ResizeGripActive, self.accent),
            (StyleColor::Tab, self.background),
            (StyleColor::TabHovered, self.header_hovered),
            (StyleColor::TabActive, self.panel),
            (StyleColor::TabUnfocused, self.background),
            (StyleColor::TabUnfocusedActive, self.panel),
            (StyleColor::DockingPreview, self.accent.alpha(0.4)),
            (StyleColor::DockingEmptyBg, self.background),
            (StyleColor::PlotLines, self.accent),
            (StyleColor::PlotHistogram, self.accent),
            (StyleColor::TableHeaderBg, self.header),
            (StyleColor::TableRowBgAlt, self.text.alpha(0.03)),
            (StyleColor::TextSelectedBg, self.accent.alpha(0.4)),
            (StyleColor::DragDropTarget, self.accent),
            (StyleColor::NavHighlight, self.accent),
            (StyleColor::ModalWindowDimBg, self.dim),
        ]
    }
}
