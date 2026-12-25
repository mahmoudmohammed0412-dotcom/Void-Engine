use std::ffi::CStr;

use imgui::{Condition, Ui, WindowFlags, sys};

use super::enginewindow::EngineWindow;
use crate::ecs::Scene;

const DOCK_SPACE: &CStr = c"MainDockSpace";

/// Fills the whole window, the other panels are docked inside it.
#[derive(Default)]
pub struct DockingWindow {
    windows: Vec<Box<dyn EngineWindow>>,
}

impl DockingWindow {
    pub fn add_window(&mut self, window: impl EngineWindow + 'static) {
        self.windows.push(Box::new(window));
    }

    pub fn render(&mut self, ui: &Ui, scene: &mut Scene) {
        let flags = WindowFlags::NO_TITLE_BAR
            | WindowFlags::NO_RESIZE
            | WindowFlags::NO_MOVE
            | WindowFlags::NO_COLLAPSE
            | WindowFlags::MENU_BAR
            | WindowFlags::NO_BRING_TO_FRONT_ON_FOCUS;
        ui.window("DockSpace Demo")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .flags(flags)
            .build(|| {
                // imgui-rs has no safe wrapper for a dock space inside a window
                unsafe {
                    sys::igDockSpace(
                        sys::igGetID_Str(DOCK_SPACE.as_ptr()),
                        sys::ImVec2::zero(),
                        sys::ImGuiDockNodeFlags_PassthruCentralNode as i32,
                        std::ptr::null(),
                    );
                }
            });
        for window in &mut self.windows {
            window.render(ui, scene);
        }
    }
}
