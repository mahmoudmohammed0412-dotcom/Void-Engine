use glam::{Vec3, Vec4};

use super::value_element;

value_element!(ImGuiColorEdit3, Vec3, |ui, label, value| {
    let mut color = value.to_array();
    if ui.color_edit3(label, &mut color) {
        *value = color.into();
    }
});

value_element!(ImGuiColorPicker3, Vec3, |ui, label, value| {
    let mut color = value.to_array();
    if ui.color_picker3(label, &mut color) {
        *value = color.into();
    }
});

// also takes a Color
value_element!(ImGuiColorPicker4, Vec4, |ui, label, value| {
    let mut color = value.to_array();
    if ui.color_picker4(label, &mut color) {
        *value = color.into();
    }
});
