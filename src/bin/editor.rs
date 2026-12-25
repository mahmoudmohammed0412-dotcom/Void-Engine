//! Without a project it shows the start window. With the folder of one it is the scene
//! editor. Right click in the Hierarchy to create an object, then
//! change it in the Inspector. Hold the right mouse button in the Scene to fly.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use VOID::component::{Material, Mesh, MeshRender};
use VOID::core::WindowProps;
use VOID::ecs::Scene;
use VOID::game::show_error;
use VOID::geometry::Primitive;
use VOID::log::{self, Level};
use VOID::physics::Collider;
use VOID::render::{App, Render, SyncMode};
use VOID::{EngineContext, EngineError};
use VOID_editor::{Editor, ProjectHub, Splash, layout_file, open_project};
use glam::Vec3;
use imgui::Ui;

const NAME: &str = "Void Engine";

struct EditorApp {
    editor: Editor,
}

fn add_object(scene: &mut Scene, material: Material, name: &str, shape: Primitive, position: Vec3) {
    let object = scene.create_engine_object(name);
    let mesh = Mesh::from_primitive(shape);
    scene.add_component(object, Collider::fit_mesh(&mesh));
    scene.add_component(object, mesh);
    scene.add_component(object, material);
    scene.add_component(object, MeshRender::default());
    scene.transform_mut(object).position = position;
}

impl App for EditorApp {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let mut scene = Scene::new(ctx);
        scene.camera.transform.position = Vec3::new(0.0, 2.0, 7.0);
        scene.camera.transform.rotation.x = 12.0;
        let [cube, _, _, plane] = Primitive::ALL;
        let mut material = Material::stander(ctx);
        material.set_uniform("hasColor", false);
        material.set_uniform("color", Vec3::new(0.85, 0.35, 0.2));
        add_object(&mut scene, material.clone(), "Cube", cube, Vec3::ZERO);
        material.set_uniform("color", Vec3::splat(0.45));
        add_object(&mut scene, material, "Ground", plane, Vec3::new(0.0, -1.0, 0.0));

        Ok(Self { editor: Editor::new(scene) })
    }

    fn on_close(&mut self) -> bool {
        self.editor.close()
    }

    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        self.editor.render(ctx, ui);
    }
}

/// The start window: the user chooses a project, and the editor opens it as a new process.
struct HubApp {
    hub: ProjectHub,
}

impl App for HubApp {
    fn init(_ctx: &mut EngineContext) -> Result<Self, EngineError> {
        Ok(Self { hub: ProjectHub::new(PROBLEM.get().cloned())? })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        if self.hub.render(ctx, ui) {
            ctx.exit();
        }
    }
}

/// Why the project of the command line did not open.
static PROBLEM: OnceLock<String> = OnceLock::new();

fn run_hub() -> Result<(), EngineError> {
    let window = WindowProps { layout: None, ..WindowProps::new(NAME, 900, 520) };
    Render::new(window, SyncMode::VsyncOn)?.run::<HubApp>()
}

fn run_editor() -> Result<(), EngineError> {
    let splash = Splash::show();
    // the project is the current folder now
    let project = std::env::current_dir().unwrap_or_default();
    let name = project.file_name().unwrap_or_default().to_string_lossy();
    let title = format!("{name} - {NAME}");
    let window = WindowProps { layout: layout_file(), ..WindowProps::new(&title, 1600, 900) };
    Render::new(window, SyncMode::VsyncOn)?.run_after::<EditorApp, _>(splash)
}

fn stop(reason: &str) {
    log::write(Level::Error, format!("The editor stopped: {reason}"), None);
    show_error(reason);
}

fn main() -> Result<(), EngineError> {
    // without a console, errors show in a window
    let in_window = !cfg!(debug_assertions);
    if in_window {
        std::panic::set_hook(Box::new(|info| stop(&info.to_string())));
    }
    let project = std::env::args_os().nth(1).map(PathBuf::from);
    let result = match project.as_deref().map(open_project) {
        Some(Ok(())) => {
            if in_window {
                log::write_to_file(Path::new(log::FILE));
            }
            run_editor()
        }
        Some(Err(reason)) => {
            PROBLEM.set(reason).ok();
            run_hub()
        }
        None => run_hub(),
    };
    result.inspect_err(|e| {
        if in_window {
            stop(&e.to_string());
        }
    })
}
