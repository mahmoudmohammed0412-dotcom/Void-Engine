use imgui::{Direction, Style, StyleColor};

pub struct ImGuiTheme;

impl ImGuiTheme {
    /// The gray theme of the Java engine.
    pub fn apply(style: &mut Style) {
        style.use_dark_colors();
        style.alpha = 1.0;
        style.disabled_alpha = 0.6;
        style.window_padding = [8.0, 8.0];
        style.window_rounding = 8.4;
        style.window_border_size = 1.0;
        style.window_min_size = [32.0, 32.0];
        style.window_title_align = [0.0, 0.5];
        style.window_menu_button_position = Direction::Right;
        style.child_rounding = 3.0;
        style.child_border_size = 1.0;
        style.popup_rounding = 3.0;
        style.popup_border_size = 1.0;
        style.frame_padding = [4.0, 3.0];
        style.frame_rounding = 3.0;
        style.frame_border_size = 1.0;
        style.item_spacing = [8.0, 4.0];
        style.item_inner_spacing = [4.0, 4.0];
        style.cell_padding = [4.0, 2.0];
        style.indent_spacing = 21.0;
        style.columns_min_spacing = 6.0;
        style.scrollbar_size = 5.6;
        style.scrollbar_rounding = 18.0;
        style.grab_min_size = 10.0;
        style.grab_rounding = 3.0;
        style.tab_rounding = 3.0;
        style.tab_border_size = 0.0;
        style.tab_min_width_for_close_button = 0.0;
        style.color_button_position = Direction::Right;
        style.button_text_align = [0.5, 0.5];
        style.selectable_text_align = [0.0, 0.0];
        set_colors(style, &GRAY_COLORS);
    }

    pub fn apply_dark(style: &mut Style) {
        style.use_dark_colors();
        style.window_rounding = 6.0;
        style.frame_rounding = 4.0;
        style.grab_rounding = 4.0;
        style.popup_rounding = 6.0;
        style.scrollbar_rounding = 9.0;
        style.tab_rounding = 5.0;
        style.frame_padding = [6.0, 4.0];
        style.item_spacing = [8.0, 6.0];
        style.window_padding = [10.0, 10.0];
        style.indent_spacing = 20.0;
        style.window_border_size = 1.0;
        style.frame_border_size = 0.0;
        set_colors(style, &DARK_COLORS);
    }
}

fn set_colors(style: &mut Style, colors: &[(StyleColor, [f32; 4])]) {
    for &(name, color) in colors {
        style[name] = color;
    }
}

#[rustfmt::skip]
const GRAY_COLORS: [(StyleColor, [f32; 4]); 53] = [
    (StyleColor::Text, [1.0, 1.0, 1.0, 1.0]),
    (StyleColor::TextDisabled, [0.6, 0.6, 0.6, 1.0]),
    (StyleColor::WindowBg, [0.125, 0.125, 0.125, 1.0]),
    (StyleColor::ChildBg, [0.125, 0.125, 0.125, 1.0]),
    (StyleColor::PopupBg, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::Border, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
    (StyleColor::FrameBg, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::FrameBgHovered, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::FrameBgActive, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::TitleBg, [0.125, 0.125, 0.125, 1.0]),
    (StyleColor::TitleBgActive, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::TitleBgCollapsed, [0.125, 0.125, 0.125, 1.0]),
    (StyleColor::MenuBarBg, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::ScrollbarBg, [0.125, 0.125, 0.125, 1.0]),
    (StyleColor::ScrollbarGrab, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::ScrollbarGrabHovered, [0.302, 0.302, 0.302, 1.0]),
    (StyleColor::ScrollbarGrabActive, [0.349, 0.349, 0.349, 1.0]),
    (StyleColor::CheckMark, [0.0, 0.471, 0.843, 1.0]),
    (StyleColor::SliderGrab, [0.0, 0.471, 0.843, 1.0]),
    (StyleColor::SliderGrabActive, [0.0, 0.329, 0.6, 1.0]),
    (StyleColor::Button, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::ButtonHovered, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::ButtonActive, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::Header, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::HeaderHovered, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::HeaderActive, [0.302, 0.302, 0.302, 1.0]),
    (StyleColor::Separator, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::SeparatorHovered, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::SeparatorActive, [0.302, 0.302, 0.302, 1.0]),
    (StyleColor::ResizeGrip, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::ResizeGripHovered, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::ResizeGripActive, [0.302, 0.302, 0.302, 1.0]),
    (StyleColor::Tab, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::TabHovered, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::TabActive, [0.251, 0.251, 0.251, 1.0]),
    (StyleColor::TabUnfocused, [0.168, 0.168, 0.168, 1.0]),
    (StyleColor::TabUnfocusedActive, [0.216, 0.216, 0.216, 1.0]),
    (StyleColor::PlotLines, [0.0, 0.471, 0.843, 1.0]),
    (StyleColor::PlotLinesHovered, [0.0, 0.329, 0.6, 1.0]),
    (StyleColor::PlotHistogram, [0.0, 0.471, 0.843, 1.0]),
    (StyleColor::PlotHistogramHovered, [0.0, 0.329, 0.6, 1.0]),
    (StyleColor::TableHeaderBg, [0.188, 0.188, 0.2, 1.0]),
    (StyleColor::TableBorderStrong, [0.310, 0.310, 0.349, 1.0]),
    (StyleColor::TableBorderLight, [0.227, 0.227, 0.247, 1.0]),
    (StyleColor::TableRowBg, [0.0, 0.0, 0.0, 0.0]),
    (StyleColor::TableRowBgAlt, [1.0, 1.0, 1.0, 0.06]),
    (StyleColor::TextSelectedBg, [0.0, 0.471, 0.843, 1.0]),
    (StyleColor::DragDropTarget, [1.0, 1.0, 0.0, 0.9]),
    (StyleColor::NavHighlight, [0.259, 0.588, 0.976, 1.0]),
    (StyleColor::NavWindowingHighlight, [1.0, 1.0, 1.0, 0.7]),
    (StyleColor::NavWindowingDimBg, [0.8, 0.8, 0.8, 0.2]),
    (StyleColor::ModalWindowDimBg, [0.8, 0.8, 0.8, 0.35]),
];

#[rustfmt::skip]
const DARK_COLORS: [(StyleColor, [f32; 4]); 32] = [
    (StyleColor::Text, [0.95, 0.96, 0.98, 1.0]),
    (StyleColor::TextDisabled, [0.50, 0.50, 0.50, 1.0]),
    (StyleColor::WindowBg, [0.10, 0.105, 0.11, 1.0]),
    (StyleColor::ChildBg, [0.10, 0.105, 0.11, 1.0]),
    (StyleColor::PopupBg, [0.08, 0.09, 0.10, 1.0]),
    (StyleColor::Border, [0.20, 0.20, 0.20, 0.4]),
    (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
    (StyleColor::FrameBg, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::FrameBgHovered, [0.18, 0.19, 0.20, 1.0]),
    (StyleColor::FrameBgActive, [0.20, 0.50, 0.90, 1.0]),
    (StyleColor::TitleBg, [0.10, 0.105, 0.11, 1.0]),
    (StyleColor::TitleBgActive, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::TitleBgCollapsed, [0.10, 0.105, 0.11, 1.0]),
    (StyleColor::MenuBarBg, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::ScrollbarBg, [0.10, 0.105, 0.11, 1.0]),
    (StyleColor::ScrollbarGrab, [0.18, 0.19, 0.20, 1.0]),
    (StyleColor::ScrollbarGrabHovered, [0.35, 0.65, 1.0, 1.0]),
    (StyleColor::ScrollbarGrabActive, [0.20, 0.50, 0.90, 1.0]),
    (StyleColor::Button, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::ButtonHovered, [0.35, 0.65, 1.0, 1.0]),
    (StyleColor::ButtonActive, [0.20, 0.50, 0.90, 1.0]),
    (StyleColor::Tab, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::TabHovered, [0.35, 0.65, 1.0, 1.0]),
    (StyleColor::TabActive, [0.20, 0.50, 0.90, 1.0]),
    (StyleColor::TabUnfocused, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::TabUnfocusedActive, [0.18, 0.19, 0.20, 1.0]),
    (StyleColor::Header, [0.14, 0.15, 0.16, 1.0]),
    (StyleColor::HeaderHovered, [0.35, 0.65, 1.0, 1.0]),
    (StyleColor::HeaderActive, [0.20, 0.50, 0.90, 1.0]),
    (StyleColor::CheckMark, [0.26, 0.59, 0.98, 1.0]),
    (StyleColor::SliderGrab, [0.26, 0.59, 0.98, 1.0]),
    (StyleColor::SliderGrabActive, [0.20, 0.50, 0.90, 1.0]),
];
