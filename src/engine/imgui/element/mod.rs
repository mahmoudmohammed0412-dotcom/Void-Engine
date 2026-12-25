mod color;
mod imgui_window;
mod input;
mod list;
mod sliders;

use std::any::Any;

use imgui::Ui;

pub use color::{ImGuiColorEdit3, ImGuiColorPicker3, ImGuiColorPicker4};
pub use imgui_window::ImGuiWindow;
pub use input::{
    ImGuiButton, ImGuiCheckbox, ImGuiInputDouble, ImGuiInputFloat, ImGuiInputFloat3, ImGuiInputInt,
    ImGuiInputText, ImGuiInputTextMultiline, ImGuiLabel, ImGuiRadioButton,
};
pub use list::ImGuiListBox;
pub use sliders::{DragFloat, DragFloat3, DragInt, ImGuiSliderFloat, ImGuiSliderInt};

use crate::reflect::{FieldInfo, FieldValue};

/// A widget that keeps its own value.
pub trait ImGuiElement: Any {
    fn render(&mut self, ui: &Ui);
    fn name(&self) -> &str;
}

/// Makes the right widget for a field of a script.
pub fn create_element(field: &FieldInfo) -> Box<dyn ImGuiElement> {
    match &field.value {
        FieldValue::Int(value) => Box::new(ImGuiInputInt::new(field.name, *value)),
        FieldValue::Float(value) => Box::new(ImGuiInputFloat::new(field.name, *value)),
        FieldValue::Bool(value) => Box::new(ImGuiCheckbox::new(field.name, *value)),
        FieldValue::Vec3(value) => Box::new(ImGuiInputFloat3::new(field.name, *value)),
        FieldValue::Text(value) => Box::new(ImGuiInputText::new(field.name, value.as_str())),
        // only the inspector knows the objects
        FieldValue::Object(_) => Box::new(ImGuiLabel::new(field.name, "Object")),
    }
}

/// A widget with a label and a value: struct, constructor and ImGuiElement.
macro_rules! value_element {
    ($element:ident, $value:ty, |$ui:ident, $label:ident, $var:ident| $render:expr) => {
        pub struct $element {
            label: String,
            pub value: $value,
        }

        impl $element {
            pub fn new(label: &str, value: impl Into<$value>) -> Self {
                Self { label: label.to_string(), value: value.into() }
            }
        }

        impl $crate::imgui::element::ImGuiElement for $element {
            fn render(&mut self, $ui: &imgui::Ui) {
                let ($label, $var) = (&self.label, &mut self.value);
                $render;
            }

            fn name(&self) -> &str {
                &self.label
            }
        }
    };
}

/// The same, with a smallest and a biggest value.
macro_rules! range_element {
    ($element:ident, $value:ty, $limit:ty,
     |$ui:ident, $label:ident, $var:ident, $min:ident, $max:ident| $render:expr) => {
        pub struct $element {
            label: String,
            pub value: $value,
            min: $limit,
            max: $limit,
        }

        impl $element {
            pub fn new(label: &str, value: $value, min: $limit, max: $limit) -> Self {
                Self { label: label.to_string(), value, min, max }
            }
        }

        impl $crate::imgui::element::ImGuiElement for $element {
            fn render(&mut self, $ui: &imgui::Ui) {
                let ($label, $var, $min, $max) = (&self.label, &mut self.value, self.min, self.max);
                $render;
            }

            fn name(&self) -> &str {
                &self.label
            }
        }
    };
}

use {range_element, value_element};
