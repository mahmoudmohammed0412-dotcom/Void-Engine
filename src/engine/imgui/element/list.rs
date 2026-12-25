use std::borrow::Cow;

use imgui::{ListBox, Ui};

use super::ImGuiElement;

pub struct ImGuiListBox {
    label: String,
    items: Vec<String>,
    item_index: usize,
}

impl ImGuiListBox {
    pub fn new(label: &str, items: &[&str]) -> Self {
        let items = items.iter().map(|item| item.to_string()).collect();
        Self { label: label.to_string(), items, item_index: 0 }
    }

    pub fn add_item(&mut self, item: &str) {
        self.items.push(item.to_string());
    }

    pub fn item_index(&self) -> usize {
        self.item_index
    }

    /// None when the list is empty.
    pub fn selected_item(&self) -> Option<&str> {
        self.items.get(self.item_index).map(String::as_str)
    }

    pub fn items(&self) -> &[String] {
        &self.items
    }
}

impl ImGuiElement for ImGuiListBox {
    fn render(&mut self, ui: &Ui) {
        ListBox::new(&self.label)
            .build_simple(ui, &mut self.item_index, &self.items, &|item| Cow::from(item.as_str()));
    }

    fn name(&self) -> &str {
        &self.label
    }
}
