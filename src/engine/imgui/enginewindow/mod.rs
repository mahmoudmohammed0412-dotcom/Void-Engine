mod scene_hierarchy_panel;

pub use scene_hierarchy_panel::SceneHierarchyPanel;

use crate::ecs::Scene;

/// A panel of the editor.
pub trait EngineWindow {
    fn render(&mut self, ui: &imgui::Ui, scene: &mut Scene);
}
