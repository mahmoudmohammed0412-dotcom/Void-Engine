use glam::Vec3;
use imgui::Drag;

use super::range_element;

range_element!(ImGuiSliderFloat, f32, f32, |ui, label, value, min, max| {
    ui.slider(label, min, max, value)
});

range_element!(ImGuiSliderInt, i32, i32, |ui, label, value, min, max| {
    ui.slider(label, min, max, value)
});

range_element!(DragInt, i32, i32, |ui, label, value, min, max| {
    Drag::new(label).range(min, max).build(ui, value)
});

range_element!(DragFloat, f32, f32, |ui, label, value, min, max| {
    Drag::new(label).range(min, max).speed(0.1).build(ui, value)
});

range_element!(DragFloat3, Vec3, f32, |ui, label, value, min, max| {
    Drag::new(label).range(min, max).speed(0.1).build_array(ui, value.as_mut())
});
