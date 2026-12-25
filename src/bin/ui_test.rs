//! One window with every kind of widget (Java: org.example.UiTest).
use VOID::core::WindowProps;
use VOID::imgui::element::{
    ImGuiButton, ImGuiCheckbox, ImGuiListBox, ImGuiRadioButton, ImGuiSliderFloat, ImGuiWindow,
    create_element,
};
use VOID::reflect::Reflect;
use VOID::render::{App, Render, SyncMode};
use VOID::{EngineContext, EngineError};
use imgui::Ui;
use opengl::scripts::Script;

struct UiTest {
    window: ImGuiWindow,
}

impl App for UiTest {
    fn init(_ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let mut window = ImGuiWindow::new("UiWindow", 10.0, 20.0, 350.0, 450.0);
        window.add_element(ImGuiButton::new("Button", || println!("Button Clicked")));
        window.add_element(ImGuiSliderFloat::new("Slider", 50.0, 0.0, 100.0));
        window.add_element(ImGuiCheckbox::new("box", true));
        window.add_element(ImGuiRadioButton::new("radio", &["easy", "mediam", "hard"], |_| {}));
        window.add_element(ImGuiListBox::new("list", &["item1", "item2", "item3"]));
        for field in Script::default().fields() {
            window.add_boxed_element(create_element(&field));
        }
        Ok(Self { window })
    }

    fn on_render(&mut self, _ctx: &mut EngineContext, ui: &Ui) {
        self.window.render(ui);
    }
}

fn main() -> Result<(), EngineError> {
    Render::new(WindowProps::new("UiTest", 800, 600), SyncMode::VsyncOn)?.run::<UiTest>()
}
