use std::any::Any;

use imgui::{Condition, Ui};

use super::ImGuiElement;
use crate::ecs::Scene;
use crate::imgui::enginewindow::EngineWindow;

/// A window made of elements, which are found again by name.
pub struct ImGuiWindow {
    title: String,
    position: [f32; 2],
    size: [f32; 2],
    open: bool,
    movable: bool,
    resizable: bool,
    collapsible: bool,
    elements: Vec<Box<dyn ImGuiElement>>,
}

impl ImGuiWindow {
    /// The position and size are used the first time only, then the user decides.
    pub fn new(title: &str, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            title: title.to_string(),
            position: [x, y],
            size: [width, height],
            open: true,
            movable: true,
            resizable: true,
            collapsible: true,
            elements: Vec::new(),
        }
    }

    // setters

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn set_movable(&mut self, movable: bool) {
        self.movable = movable;
    }

    pub fn set_resizable(&mut self, resizable: bool) {
        self.resizable = resizable;
    }

    pub fn set_collapsible(&mut self, collapsible: bool) {
        self.collapsible = collapsible;
    }

    // elements

    pub fn add_element(&mut self, element: impl ImGuiElement) {
        self.add_boxed_element(Box::new(element));
    }

    pub fn add_boxed_element(&mut self, element: Box<dyn ImGuiElement>) {
        self.elements.push(element);
    }

    /// Panics when no element has this name and type.
    pub fn element<T: ImGuiElement>(&mut self, name: &str) -> &mut T {
        self.elements
            .iter_mut()
            .filter(|element| element.name() == name)
            .find_map(|element| {
                let element: &mut dyn Any = element.as_mut();
                element.downcast_mut()
            })
            .unwrap_or_else(|| panic!("Element with name {name} not found"))
    }

    pub fn remove_element(&mut self, name: &str) {
        self.elements.retain(|element| element.name() != name);
    }

    pub fn render(&mut self, ui: &Ui) {
        if !self.open {
            return;
        }
        ui.window(&self.title)
            .position(self.position, Condition::FirstUseEver)
            .size(self.size, Condition::FirstUseEver)
            .opened(&mut self.open)
            .movable(self.movable)
            .resizable(self.resizable)
            .collapsible(self.collapsible)
            .build(|| {
                for element in &mut self.elements {
                    element.render(ui);
                }
            });
    }
}

impl EngineWindow for ImGuiWindow {
    fn render(&mut self, ui: &Ui, _scene: &mut Scene) {
        self.render(ui);
    }
}
