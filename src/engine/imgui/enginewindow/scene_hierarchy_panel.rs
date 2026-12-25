use imgui::{DragDropFlags, TreeNodeFlags, Ui};

use super::EngineWindow;
use crate::ecs::{EngineObject, Scene};

const PAYLOAD: &str = "ENGINE_OBJECT";

/// Shows the objects as a tree. Drag an object on another one to change its parent.
#[derive(Default)]
pub struct SceneHierarchyPanel {
    selected_object: Option<EngineObject>,
}

/// Applied after the tree is drawn, so the tree does not change while it is read.
enum Action {
    Delete(EngineObject),
    SetParent(EngineObject, Option<EngineObject>),
}

impl SceneHierarchyPanel {
    pub fn selected_object(&self) -> Option<EngineObject> {
        self.selected_object
    }

    fn draw_object_node(
        &mut self,
        ui: &Ui,
        scene: &Scene,
        object: EngineObject,
        actions: &mut Vec<Action>,
    ) {
        let children = scene.children(object);
        let name = scene.name(object);
        let mut flags = TreeNodeFlags::OPEN_ON_ARROW | TreeNodeFlags::SPAN_AVAIL_WIDTH;
        flags.set(TreeNodeFlags::SELECTED, self.selected_object == Some(object));
        flags.set(TreeNodeFlags::LEAF, children.is_empty());

        let id = format!("{name}##{}", object.id());
        let node = ui.tree_node_config(id.as_str()).label::<&str, &str>(name).flags(flags).push();
        if ui.is_item_clicked() {
            self.selected_object = Some(object);
        }
        if let Some(tooltip) = ui.drag_drop_source_config(PAYLOAD).begin_payload(object) {
            ui.text(format!("Move: {name}"));
            tooltip.end();
        }
        if let Some(dragged) = accept_object(ui)
            && dragged != object
        {
            actions.push(Action::SetParent(dragged, Some(object)));
        }
        if let Some(_popup) = ui.begin_popup_context_item()
            && ui.menu_item("Delete")
        {
            actions.push(Action::Delete(object));
        }

        if let Some(node) = node {
            for child in children {
                self.draw_object_node(ui, scene, child, actions);
            }
            node.pop();
        }
    }
}

fn accept_object(ui: &Ui) -> Option<EngineObject> {
    let target = ui.drag_drop_target()?;
    let payload = target.accept_payload::<EngineObject, _>(PAYLOAD, DragDropFlags::empty())?;
    payload.ok().map(|payload| payload.data)
}

impl EngineWindow for SceneHierarchyPanel {
    fn render(&mut self, ui: &Ui, scene: &mut Scene) {
        let mut actions = Vec::new();
        ui.window("Scene Hierarchy").build(|| {
            ui.text("Scene Hierarchy (Drag here to un-parent)");
            if let Some(dragged) = accept_object(ui) {
                actions.push(Action::SetParent(dragged, None));
            }
            ui.separator();
            for object in scene.root_objects() {
                self.draw_object_node(ui, scene, object, &mut actions);
            }
        });

        for action in actions {
            match action {
                Action::Delete(object) => scene.destroy_engine_object(object),
                Action::SetParent(object, parent) => scene.set_parent(object, parent),
            }
        }
        self.selected_object = self.selected_object.filter(|&object| scene.contains(object));
    }
}
