use VOID::camera::CameraOutput;
use VOID::imgui::visual;
use glam::{Vec2, Vec3, Vec4};
use imgui::{
    ColorEditFlags, ColorStackToken, ComboBoxFlags, ComboBoxToken, Direction, Drag,
    SelectableFlags, SliderFlags, StyleColor, StyleStackToken, StyleVar, Ui,
};

use super::component_header::draw_arrow;
use super::icons::{self, Icon};
use super::motion;
use super::style::{self, px};

/// `ambientColor` and `rotation_speed` become `Ambient Color` and `Rotation Speed`.
pub(super) fn display_name(name: &str) -> String {
    match name {
        // the names in the shader say something else
        "hasColor" => return "Mesh Colors".to_string(),
        "texture_diffuse1" => return "Texture".to_string(),
        "UiText" | "UiImage" | "UiButton" | "UiLayout" => return name.replace("Ui", "UI "),
        "Rigidbody2D" | "Collider2D" => return name.replace("2D", " 2D"),
        _ => {}
    }
    let mut result = String::new();
    let mut last = ' ';
    for character in name.trim_start_matches('_').chars() {
        let character = if character == '_' { ' ' } else { character };
        if character.is_uppercase() && last.is_lowercase() {
            result.push(' ');
        }
        if last == ' ' || result.is_empty() {
            result.extend(character.to_uppercase());
        } else {
            result.push(character);
        }
        last = character;
    }
    result
}

/// The part of a text that fits in the width, with dots when it is not all.
pub(super) fn fitted(ui: &Ui, text: &str, width: f32) -> String {
    let fits = |text: &str| ui.calc_text_size(visual(text))[0] <= width;
    if fits(text) {
        return text.to_string();
    }
    let ends: Vec<_> = text.char_indices().map(|(place, _)| place).collect();
    let shorter = |end: usize| format!("{}...", text[..end].trim_end());
    let count = ends.partition_point(|end| fits(&shorter(*end)));
    shorter(ends[count.saturating_sub(1)])
}

/// Where the fields start, after the names.
fn names_width(ui: &Ui) -> f32 {
    let sizes = style::get().panels;
    let width = ui.window_content_region_max()[0] - ui.window_content_region_min()[0];
    (width * sizes.names).max(px(sizes.names_min)).floor()
}

/// Writes the name of a property. The next widget fills the rest of the line.
pub(super) fn label(ui: &Ui, name: &str) {
    let start = ui.window_content_region_min()[0];
    let width = names_width(ui);
    let name = &display_name(name);
    let shown = fitted(ui, name, start + width - ui.cursor_pos()[0] - px(6.0));
    ui.align_text_to_frame_padding();
    ui.text(&shown);
    if shown != *name && ui.is_item_hovered() {
        ui.tooltip_text(name);
    }
    ui.same_line_with_pos(start + width);
    ui.set_next_item_width(-1.0);
}

/// As short as the number allows: `1`, `0.5` and `0.025`.
fn number_format(value: f32) -> &'static str {
    let fits = |factor: f32| ((value * factor).round() / factor - value).abs() < 0.000_5;
    match () {
        _ if fits(1.0) => "%.0f",
        _ if fits(10.0) => "%.1f",
        _ if fits(100.0) => "%.2f",
        _ => "%.3f",
    }
}

/// A number that changes when it is dragged. Ctrl+click to type.
pub(super) fn drag(ui: &Ui, id: &str, value: &mut f32, min: f32, max: f32, speed: f32) -> bool {
    let before = *value;
    let changed = Drag::new(id)
        .range(min, max)
        .speed(speed)
        .display_format(number_format(*value))
        // the short text must not make the number less exact
        .flags(SliderFlags::NO_ROUND_TO_FORMAT)
        .build(ui, value);
    if changed && min < max {
        *value = value.clamp(min, max);
    }
    changed && *value != before
}

/// X, Y and Z boxes. A click on a letter puts its value back to `reset`.
pub(super) fn vec3(ui: &Ui, name: &str, value: &mut Vec3, reset: f32, speed: f32) -> bool {
    label(ui, name);
    vector(ui, name, value.as_mut(), reset, speed)
}

pub(super) fn vec2(ui: &Ui, name: &str, value: &mut Vec2, speed: f32) -> bool {
    label(ui, name);
    vector(ui, name, value.as_mut(), 0.0, speed)
}

/// One box for each number, with a colored letter in front.
fn vector(ui: &Ui, name: &str, values: &mut [f32], reset: f32, speed: f32) -> bool {
    let colors = style::get().scene;
    let axes = [("X", colors.x), ("Y", colors.y), ("Z", colors.z)];
    let _id = ui.push_id(name);
    let space = px(4.0);
    let letter = px(16.0);
    let count = values.len() as f32;
    let width = ui.content_region_avail()[0] - space * (count - 1.0);
    let width = (width / count).floor().max(letter * 2.0);

    let mut changed = false;
    for (index, ((axis, color), value)) in axes.into_iter().zip(values).enumerate() {
        if index > 0 {
            ui.same_line_with_spacing(0.0, space);
        }
        let start = ui.cursor_screen_pos();
        let height = ui.frame_height();
        if ui.invisible_button(axis, [letter, height]) {
            *value = reset;
            changed = true;
        }
        let part = motion::track(ui, motion::id(axis), ui.is_item_hovered());
        if ui.is_item_hovered() {
            ui.tooltip_text(format!("Click to set it to {reset}"));
        }
        // the field covers its right side, so both are one box
        let end = [start[0] + letter + px(4.0), start[1] + height];
        let list = ui.get_window_draw_list();
        let rounding = unsafe { ui.style() }.frame_rounding;
        let back = color.alpha(0.22 + 0.25 * part);
        list.add_rect(start, end, back.array()).filled(true).rounding(rounding).build();
        let size = ui.calc_text_size(axis);
        let place = [
            (start[0] + (letter - size[0]) / 2.0).round(),
            (start[1] + (height - size[1]) / 2.0).round(),
        ];
        list.add_text(place, color.array(), axis);

        ui.same_line_with_spacing(0.0, 0.0);
        ui.set_next_item_width(width - letter);
        changed |= drag(ui, &format!("##{axis}"), value, 0.0, 0.0, speed);
    }
    changed
}

pub(super) fn float(ui: &Ui, name: &str, value: &mut f32, min: f32, max: f32, speed: f32) -> bool {
    label(ui, name);
    drag(ui, &format!("##{name}"), value, min, max, speed)
}

/// Without limits.
pub(super) fn number(ui: &Ui, name: &str, value: &mut f32, speed: f32) -> bool {
    float(ui, name, value, 0.0, 0.0, speed)
}

/// A bar that is full at 1.
pub(super) fn slider(ui: &Ui, name: &str, value: &mut f32) -> bool {
    label(ui, name);
    ui.slider_config(format!("##{name}"), 0.0, 1.0)
        .display_format(number_format(*value))
        .flags(SliderFlags::NO_ROUND_TO_FORMAT)
        .build(value)
}

pub(super) fn int(ui: &Ui, name: &str, value: &mut i32) -> bool {
    label(ui, name);
    Drag::new(format!("##{name}")).speed(0.1).build(ui, value)
}

pub(super) fn count(ui: &Ui, name: &str, value: &mut u32, min: u32, max: u32) -> bool {
    label(ui, name);
    Drag::new(format!("##{name}")).range(min, max).speed(0.2).build(ui, value)
}

pub(super) fn checkbox(ui: &Ui, name: &str, value: &mut bool) -> bool {
    label(ui, name);
    ui.checkbox(format!("##{name}"), value)
}

/// Three switches for x, y and z.
pub(super) fn axes(ui: &Ui, name: &str, value: &mut [bool; 3]) {
    let _id = ui.push_id(name);
    label(ui, name);
    for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        if index > 0 {
            ui.same_line();
        }
        ui.checkbox(axis, &mut value[index]);
    }
}

const SOLID: ColorEditFlags = ColorEditFlags::ALPHA_PREVIEW_HALF.union(ColorEditFlags::ALPHA_BAR);

/// The whole field has the color. A click opens the picker.
fn color_field(ui: &Ui, name: &str, value: &mut [f32; 4], flags: ColorEditFlags) -> bool {
    let _id = ui.push_id(name);
    label(ui, name);
    color_button(ui, value, flags, ui.content_region_avail()[0])
}

fn color_button(ui: &Ui, value: &mut [f32; 4], flags: ColorEditFlags, width: f32) -> bool {
    let size = [width, ui.frame_height()];
    let button =
        ui.color_button_config("##color", *value).flags(flags | ColorEditFlags::NO_TOOLTIP);
    if button.size(size).build() {
        ui.open_popup("picker");
    }
    let _fade = motion::popup(ui, "picker");
    let Some(_popup) = ui.begin_popup("picker") else { return false };
    ui.set_next_item_width(px(210.0));
    ui.color_picker4_config("##picker", value)
        .flags(flags | ColorEditFlags::NO_SIDE_PREVIEW)
        .build()
}

pub(super) fn color(ui: &Ui, name: &str, value: &mut Vec3) -> bool {
    let mut color = value.extend(1.0).to_array();
    let changed = color_field(ui, name, &mut color, ColorEditFlags::NO_ALPHA);
    if changed {
        *value = Vec4::from(color).truncate();
    }
    changed
}

/// Without a name, as wide as the next item is. Also has how solid the color is.
pub(super) fn color_box(ui: &Ui, value: &mut Vec4) {
    let mut color = value.to_array();
    if color_button(ui, &mut color, SOLID, ui.calc_item_width()) {
        *value = color.into();
    }
}

/// Also has how solid the color is.
pub(super) fn color4(ui: &Ui, name: &str, value: &mut Vec4) -> bool {
    let mut color = value.to_array();
    let changed = color_field(ui, name, &mut color, SOLID);
    if changed {
        *value = color.into();
    }
    changed
}

/// Two numbers from 0 to 1.
pub(super) fn part(ui: &Ui, name: &str, value: &mut Vec2) -> bool {
    let changed = vec2(ui, name, value, 0.002);
    *value = value.clamp(Vec2::ZERO, Vec2::ONE);
    changed
}

fn shown_layers(layers: u32) -> String {
    let numbers = || (0..CameraOutput::LAYERS).filter(|layer| layers >> layer & 1 == 1);
    match numbers().count() {
        0 => "None".into(),
        count if count == usize::from(CameraOutput::LAYERS) => "All".into(),
        _ => numbers().map(|layer| layer.to_string()).collect::<Vec<_>>().join(", "),
    }
}

/// A switch for each layer.
pub(super) fn layers(ui: &Ui, name: &str, layers: &mut u32) {
    label(ui, name);
    let Some(_combo) = begin_combo(ui, name, &shown_layers(*layers)) else { return };
    for (text, all) in [("All", CameraOutput::ALL_LAYERS), ("None", 0)] {
        if ui.selectable_config(text).flags(SelectableFlags::DONT_CLOSE_POPUPS).build() {
            *layers = all;
        }
    }
    ui.separator();
    for layer in 0..CameraOutput::LAYERS {
        ui.checkbox_flags(format!("Layer {layer}"), layers, 1 << layer);
    }
}

/// A list that opens below its field.
fn begin_combo<'ui>(ui: &'ui Ui, name: &str, current: &str) -> Option<ComboBoxToken<'ui>> {
    let [x, y] = ui.cursor_screen_pos();
    let width = ui.content_region_avail()[0];
    let combo =
        ui.begin_combo_with_flags(format!("##{name}"), current, ComboBoxFlags::NO_ARROW_BUTTON);
    if combo.is_none() {
        let x = x + width - ui.current_font_size() - px(3.0);
        draw_arrow(ui, [x, y], ui.frame_height(), Direction::Down);
    }
    combo
}

/// Returns the index of the option the user picked.
pub(super) fn combo(ui: &Ui, name: &str, current: &str, options: &[&str]) -> Option<usize> {
    label(ui, name);
    let _combo = begin_combo(ui, name, &visual(current))?;
    let mut picked = None;
    for (index, option) in options.iter().enumerate() {
        if ui.selectable_config(visual(option)).selected(*option == current).build() {
            picked = Some(index);
        }
    }
    picked
}

/// More space around a dialog and its title. Until the dialog has begun.
pub(super) fn dialog_style(ui: &Ui) -> [StyleStackToken<'_>; 2] {
    [
        ui.push_style_var(StyleVar::WindowPadding([px(14.0), px(12.0)])),
        ui.push_style_var(StyleVar::FramePadding([px(12.0), px(5.0)])),
    ]
}

/// Explains the last widget while the mouse is on it.
pub(super) fn help(ui: &Ui, text: &str) {
    if ui.is_item_hovered() {
        ui.tooltip_text(text);
    }
}

/// A button that looks like a field, with an icon and its text on the left.
pub(super) fn field_button(ui: &Ui, id: &str, icon: Option<Icon>, text: &str, width: f32) -> bool {
    let start = ui.cursor_screen_pos();
    let clicked = {
        let _colors = [
            (StyleColor::Button, StyleColor::FrameBg),
            (StyleColor::ButtonHovered, StyleColor::FrameBgHovered),
            (StyleColor::ButtonActive, StyleColor::FrameBgActive),
        ]
        .map(|(button, field)| ui.push_style_color(button, ui.style_color(field)));
        ui.button_with_size(format!("##{id}"), [width, 0.0])
    };
    let padding = unsafe { ui.style() }.frame_padding;
    let mut x = start[0] + padding[0];
    if let Some(icon) = icon {
        icons::draw_at(ui, icon, x, 1.0);
        x += icons::space();
    }
    let text = fitted(ui, text, start[0] + width - x - padding[0]);
    let color = ui.style_color(StyleColor::Text);
    ui.get_window_draw_list().add_text([x, start[1] + padding[1]], color, visual(&text));
    clicked
}

/// The colors of a flat button that gets lighter while the mouse is on it. Draw it with the
/// name `id`, and call `motion::track` after it.
pub(super) fn soft_button<'ui>(
    ui: &'ui Ui,
    id: &str,
    from: [f32; 4],
    to: [f32; 4],
) -> [ColorStackToken<'ui>; 2] {
    let color = motion::mix(from, to, motion::value(motion::id(id)));
    [StyleColor::Button, StyleColor::ButtonHovered].map(|name| ui.push_style_color(name, color))
}

/// Behind the next row of a list, over the whole width of the panel.
pub(super) fn row_back(ui: &Ui, id: u32, selected: bool, height: f32) {
    let colors = style::get().colors;
    let part = motion::value(id);
    let color = match selected {
        true => colors.selected.array(),
        false if part > 0.0 => colors.row_hovered.alpha(part).array(),
        false => return,
    };
    let y = ui.cursor_screen_pos()[1];
    let x = ui.window_pos()[0];
    let list = ui.get_window_draw_list();
    list.add_rect([x, y], [x + ui.window_size()[0], y + height], color).filled(true).build();
}

/// ImGui draws its own box for a row, which is not needed with `row_back`.
pub(super) fn no_row_colors(ui: &Ui) -> [ColorStackToken<'_>; 3] {
    [StyleColor::Header, StyleColor::HeaderHovered, StyleColor::HeaderActive]
        .map(|name| ui.push_style_color(name, [0.0; 4]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_easy_to_read() {
        assert_eq!(display_name("ambientColor"), "Ambient Color");
        assert_eq!(display_name("rotation_speed"), "Rotation Speed");
        assert_eq!(display_name("Field of view"), "Field Of View");
        assert_eq!(display_name("abdo"), "Abdo");
        assert_eq!(display_name(""), "");
    }

    #[test]
    fn numbers_are_short() {
        for (value, format) in [
            (0.0, "%.0f"),
            (-12.0, "%.0f"),
            (0.5, "%.1f"),
            // what is left after many small steps
            (1.050_000_1, "%.2f"),
            (0.025, "%.3f"),
            (1.0 / 3.0, "%.3f"),
        ] {
            assert_eq!(number_format(value), format, "{value}");
        }
    }

    #[test]
    fn layers_are_short_to_read() {
        assert_eq!(shown_layers(CameraOutput::ALL_LAYERS), "All");
        assert_eq!(shown_layers(0), "None");
        assert_eq!(shown_layers(0b1000_0101), "0, 2, 7");
    }
}
