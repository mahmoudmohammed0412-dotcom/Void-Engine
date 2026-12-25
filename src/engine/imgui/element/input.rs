use glam::Vec3;
use imgui::Ui;

use super::{ImGuiElement, value_element};

value_element!(ImGuiCheckbox, bool, |ui, label, value| ui.checkbox(label, value));
value_element!(ImGuiInputInt, i32, |ui, label, value| ui.input_int(label, value).build());
value_element!(ImGuiInputFloat, f32, |ui, label, value| ui.input_float(label, value).build());
value_element!(ImGuiInputDouble, f64, |ui, label, value| ui.input_scalar(label, value).build());
value_element!(ImGuiLabel, String, |ui, label, value| ui.label_text(label, value));
value_element!(ImGuiInputText, String, |ui, label, value| ui.input_text(label, value).build());
value_element!(ImGuiInputTextMultiline, String, |ui, label, value| {
    ui.input_text_multiline(label, value, [0.0, 0.0]).build()
});
value_element!(ImGuiInputFloat3, Vec3, |ui, label, value| {
    let mut values = value.to_array();
    if ui.input_float3(label, &mut values).build() {
        *value = values.into();
    }
});

pub struct ImGuiButton {
    label: String,
    on_click: Box<dyn FnMut()>,
}

impl ImGuiButton {
    pub fn new(label: &str, on_click: impl FnMut() + 'static) -> Self {
        Self { label: label.to_string(), on_click: Box::new(on_click) }
    }
}

impl ImGuiElement for ImGuiButton {
    fn render(&mut self, ui: &Ui) {
        if ui.button(&self.label) {
            (self.on_click)();
        }
    }

    fn name(&self) -> &str {
        &self.label
    }
}

pub struct ImGuiRadioButton {
    label: String,
    options: Vec<String>,
    selected: usize,
    on_change: Box<dyn FnMut(usize)>,
}

impl ImGuiRadioButton {
    /// `on_change` receives the index of the new option.
    pub fn new(label: &str, options: &[&str], on_change: impl FnMut(usize) + 'static) -> Self {
        Self {
            label: label.to_string(),
            options: options.iter().map(|option| option.to_string()).collect(),
            selected: 0,
            on_change: Box::new(on_change),
        }
    }

    pub fn add_option(&mut self, option: &str) {
        self.options.push(option.to_string());
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn selected_label(&self) -> Option<&str> {
        self.options.get(self.selected).map(String::as_str)
    }

    pub fn set_selected_index(&mut self, index: usize) {
        if index < self.options.len() {
            self.selected = index;
        }
    }
}

impl ImGuiElement for ImGuiRadioButton {
    fn render(&mut self, ui: &Ui) {
        if !self.label.is_empty() {
            ui.text(&self.label);
        }
        for (index, option) in self.options.iter().enumerate() {
            if ui.radio_button(option, &mut self.selected, index) {
                (self.on_change)(index);
            }
        }
    }

    fn name(&self) -> &str {
        &self.label
    }
}
