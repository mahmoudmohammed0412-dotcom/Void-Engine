//! A scene editor in the style of Unity: Hierarchy, Inspector, Scene and Project panels.
#![allow(non_snake_case)]

#[macro_use(report)]
extern crate VOID;

mod actions;
mod asset_files;
mod build_job;
mod code_editor;
mod component_header;
mod component_list;
mod console_panel;
mod csharp_compiler;
mod csharp_files;
mod dialog;
#[allow(clippy::module_inception)]
mod editor;
mod effects;
mod engine_app;
mod folder_dialog;
mod game_files;
mod game_panel;
mod gizmo;
mod graphics_window;
mod hierarchy_panel;
mod history;
mod icons;
mod inspector_panel;
mod lua_files;
mod motion;
mod particles;
mod physics_2d;
mod prefabs;
mod profiler_panel;
mod project;
mod project_hub;
mod project_panel;
mod projects;
mod rust_tools;
mod scene_camera;
mod scene_panel;
mod script_compiler;
mod script_files;
mod script_library;
mod sounds;
mod splash;
mod style;
mod thumbnails;
mod viewport;
mod widgets;
mod zed_window;

pub use editor::Editor;
pub use project_hub::ProjectHub;
pub use projects::{layout_file, open_project};
pub use splash::Splash;

use code_editor::CodePlace;
use console_panel::Console;
use dialog::Language;
use game_panel::GameState;
use gizmo::Tool;
use project_panel::Files;
use scene_camera::SceneCamera;

use VOID::EngineContext;
use VOID::assets::AssetLibrary;
use VOID::component::ComponentRegistry;
use VOID::ecs::{EngineObject, Scene};

/// What the inspector shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    None,
    Object(EngineObject),
    /// The sky, the global light and the effects of the scene.
    World,
}

impl Selection {
    pub fn object(self) -> Option<EngineObject> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }
}

/// What a panel asks the editor to do after the panels are drawn.
enum Request {
    /// The key of a scene or a prefab file.
    OpenScene(String),
    /// Of this object, or an empty one. In this folder, or in the one for prefabs when it is
    /// empty.
    NewPrefab(Option<EngineObject>, String),
    /// Give the changes of this copy to its prefab.
    ApplyPrefab(EngineObject),
    RevertPrefab(EngineObject),
    /// In this folder, which is empty or ends with a slash.
    NewShader(String),
    /// In this folder. None asks for the language too.
    NewScript(String, Option<Language>),
    NewFolder(String),
    /// Ask for a new name of this file or folder. A folder ends with a slash.
    Rename(String),
    Delete(String),
    /// Move the first one into the folder.
    Move(String, String),
    /// Open it in Zed.
    Edit(CodePlace),
    Message(String),
}

/// Everything a panel can use. The panels share the selection.
struct EditorContext<'a> {
    scene: &'a mut Scene,
    /// The camera of the Scene tab. The one of the game is `scene.camera`.
    camera: &'a mut SceneCamera,
    game: &'a mut GameState,
    tool: &'a mut Tool,
    engine: &'a mut EngineContext,
    selection: &'a mut Selection,
    registry: &'a ComponentRegistry,
    assets: &'a mut AssetLibrary,
    console: &'a mut Console,
    files: &'a mut Files,
    requests: &'a mut Vec<Request>,
}

trait EditorPanel {
    fn render(&mut self, ui: &imgui::Ui, ctx: &mut EditorContext);
}
