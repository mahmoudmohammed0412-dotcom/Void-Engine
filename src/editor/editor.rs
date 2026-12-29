use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::time::Instant;

use glam::Vec2;
use imgui::{Condition, MouseButton, StyleColor, StyleVar, Ui, WindowFlags, sys};

use super::actions::focus;
use super::asset_files::{create_file, folder_of, is_sky, name_in, recycle, rename_word, users_of};
use super::build_job::{self, BuildJob};
use super::code_editor::{CodePlace, open_code};
use super::console_panel::{Console, ConsolePanel};
use super::csharp_compiler::{CSharpCompiler, CSharpEvent};
use super::csharp_files::create_csharp;
use super::dialog::{Answer, Dialog, Language, Next};
use super::game_panel::{GamePanel, GameState, Tab};
use super::gizmo::Tool;
use super::graphics_window;
use super::hierarchy_panel::HierarchyPanel;
use super::history::History;
use super::inspector_panel::InspectorPanel;
use super::lua_files::create_lua;
use super::physics_2d::convert_sprites;
use super::prefabs::{self, is_prefab};
use super::profiler_panel::ProfilerPanel;
use super::project::{project_folder, source_folder};
use super::project_panel::{Files, ProjectPanel};
use super::projects::{self, name_of};
use super::scene_camera::SceneCamera;
use super::scene_panel::ScenePanel;
use super::script_compiler::{ScriptCompiler, ScriptEvent};
use super::script_files::create_script;
use super::script_library::ScriptLibraries;
use super::style::{self, px};
use super::{EditorContext, EditorPanel, Request, Selection, motion, widgets};
use VOID::EngineContext;
use VOID::assets::{AssetKind, AssetLibrary, CSHARP_EXTENSION, moved_key};
use VOID::component::ComponentRegistry;
use VOID::component::Material;
use VOID::context::GameRequest;
use VOID::core::KeyCode;
use VOID::ecs::{EngineObject, Scene};
use VOID::game::GameConfig;
use VOID::graphics::Graphics;
use VOID::imgui::{symbols, visual};
use VOID::log::{self, Level, Place};
use VOID::profiler::Section;
use VOID::render::enable_depth_test;
use VOID::scene_file::{ObjectData, PrefabData, PrefabLink, SceneData, capture_object};
use VOID::scripting::{extension_of, run_scene, script_name};
use VOID::shader;
use VOID::view::TextureViews;

const DOCK_SPACE: &CStr = c"EditorDockSpaceV4";

/// How long a message stays in the menu bar, in seconds.
const MESSAGE_TIME: f32 = 8.0;

/// How often the asset files are checked, in seconds.
const FILE_TIME: f32 = 0.5;

/// How long the popup says that it loads the scripts.
const LOADING_FRAMES: u32 = 10;

const PLAY_WIDTH: f32 = 88.0;

enum Scripts {
    Idle,
    Compiling(Instant),
    /// The library with the new scripts, and how many frames the popup has said so.
    Ready(PathBuf, u32),
}

/// Owns the scene, the panels and the selection.
pub struct Editor {
    pub scene: Scene,
    /// The Rust scripts of the project. Empty until they are compiled.
    pub registry: ComponentRegistry,
    camera: SceneCamera,
    game: GameState,
    tool: Tool,
    selection: Selection,
    assets: AssetLibrary,
    files: Files,
    panels: Vec<Box<dyn EditorPanel>>,
    textures: TextureViews,
    /// Starts in the first frame, when the scripts are registered.
    history: Option<History>,
    /// The user did something that can have changed the scene.
    touched: bool,
    /// The scene before Play, put back by Stop.
    before_play: Option<SceneData>,
    /// The saved graphics settings. While playing, scripts can change the ones in use.
    graphics: Graphics,
    /// The game ran in the last frame, so its graphics settings may still be in use.
    was_playing: bool,
    show_graphics: bool,
    /// The key of the open scene file, or of the prefab that is changed alone.
    file: Option<String>,
    /// The scene that was open before the prefab.
    scene_before: Option<String>,
    /// The scene of the last time. It opens when the scripts are ready.
    last_scene: Option<String>,
    dialog: Option<Dialog>,
    message: Option<(String, f32)>,
    console: Console,
    /// None when there is no folder with scripts.
    compiler: Option<ScriptCompiler>,
    csharp_compiler: Option<CSharpCompiler>,
    /// Since when the scripts in C# compile.
    csharp_started: Option<Instant>,
    scripts: Scripts,
    libraries: ScriptLibraries,
    /// The game that is being built.
    build: Option<BuildJob>,
    /// Until the asset files are checked again, in seconds.
    file_time: f32,
    closing: bool,
}

impl Editor {
    pub fn new(mut scene: Scene) -> Self {
        scene.set_playing(false);
        scene.make_main_objects();
        enable_depth_test();
        let assets = AssetLibrary::new();
        let csharp_compiler = CSharpCompiler::start(&assets.path_of(""));
        Self {
            camera: SceneCamera::behind(&scene.camera),
            game: GameState::default(),
            tool: Tool::default(),
            scene,
            registry: ComponentRegistry::default(),
            selection: Selection::None,
            assets,
            files: Files::default(),
            panels: vec![
                Box::new(InspectorPanel::default()),
                Box::new(HierarchyPanel::default()),
                Box::new(ProjectPanel::default()),
                Box::new(ConsolePanel),
                Box::new(ProfilerPanel::default()),
                Box::new(ScenePanel::default()),
                Box::new(GamePanel::default()),
            ],
            textures: TextureViews::default(),
            history: None,
            touched: false,
            before_play: None,
            graphics: build_job::load_settings().graphics,
            was_playing: false,
            show_graphics: false,
            file: None,
            scene_before: None,
            last_scene: projects::last_scene(),
            dialog: None,
            message: None,
            console: Console::default(),
            compiler: ScriptCompiler::start(),
            csharp_compiler,
            csharp_started: None,
            libraries: ScriptLibraries::new(),
            scripts: Scripts::Idle,
            build: None,
            file_time: 0.0,
            closing: false,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.before_play.is_some()
    }

    /// Play opens the Game tab. Stop puts the scene back as it was before Play.
    pub fn toggle_play(&mut self, ctx: &mut EngineContext) {
        match self.before_play.take() {
            Some(data) => {
                self.scene.set_playing(false);
                ctx.gamepads.stop_all_vibrations();
                ctx.network.stop();
                self.apply(&data, ctx);
                self.game.open = Some(Tab::Scene);
                ctx.mouse.show_cursor();
            }
            None => {
                ctx.audio.stop_preview();
                self.commit();
                self.before_play = Some(self.capture());
                self.scene.set_playing(true);
                self.game.open = Some(Tab::Game);
                if self.game.lock_mouse {
                    ctx.mouse.hide_cursor();
                }
            }
        }
    }

    /// The user wants to close the window. False when unsaved work needs an answer first.
    pub fn close(&mut self) -> bool {
        if self.closing || !self.has_changes() {
            return true;
        }
        self.dialog = Some(Dialog::Unsaved(Next::Exit));
        false
    }

    pub fn render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        style::update(ctx);
        self.update_files(ctx, ui);
        if self.history.is_none() {
            self.assets.share_camera_pictures(&ctx.camera_pictures);
            self.history = Some(History::new(self.capture()));
            ctx.graphics = self.graphics.clone();
        }
        self.update_scripts();
        self.update_csharp(ctx);
        self.open_last_scene(ctx);
        self.read_log();
        self.update_scene(ctx);
        // a script may have destroyed it
        if self.selection.object().is_some_and(|object| !self.scene.contains(object)) {
            self.selection = Selection::None;
        }
        if let Some((_, time)) = &mut self.message {
            *time -= ctx.time.real_delta();
            self.message.take_if(|(_, time)| *time <= 0.0);
        }

        if let Some(result) = self.build.as_mut().and_then(BuildJob::update) {
            self.build = None;
            self.show_message(match result {
                Ok(file) => format!("Ready to send: {}", file.display()),
                Err(reason) => format!("The build failed: {reason}"),
            });
        }

        let mut requests = Vec::new();
        self.import_dropped_files(ctx, &mut requests);
        self.handle_shortcuts(ctx, ui);
        self.draw_dock_space(ctx, ui, &mut requests);
        // draw what was edited without waiting for the next frame
        self.update_transforms(ctx);
        self.textures.update(&mut self.scene, ctx);
        let mut panels = std::mem::take(&mut self.panels);
        let mut editor = self.context(ctx, &mut requests);
        for panel in &mut panels {
            panel.render(ui, &mut editor);
            let started = Instant::now();
            editor.scene.update_transforms();
            editor.engine.profiler.add(Section::Transforms, started);
        }
        self.panels = panels;

        if self.show_graphics {
            let playing = self.is_playing();
            graphics_window::draw(ui, ctx, &mut self.show_graphics, playing);
        }
        self.save_graphics(ctx, ui);
        self.commit_when_idle(ctx, ui);
        for request in requests {
            match request {
                Request::OpenScene(key) => self.ask_then(Next::OpenScene(key), ctx),
                Request::NewShader(folder) => {
                    self.dialog = Some(Dialog::NewShader { name: "NewShader".into(), folder });
                }
                Request::NewScript(folder, language) => {
                    self.dialog = Some(Dialog::NewScript {
                        name: "NewScript".into(),
                        language: language.unwrap_or_default(),
                        folder,
                    });
                }
                Request::NewFolder(folder) => {
                    self.dialog = Some(Dialog::NewFolder { name: "New Folder".into(), folder });
                }
                Request::NewPrefab(object, folder) => self.create_prefab(object, &folder),
                Request::ApplyPrefab(object) => self.apply_prefab(object, ctx),
                Request::RevertPrefab(object) => self.revert_prefab(object, ctx),
                Request::Rename(key) => {
                    let name = name_in(&key);
                    let name = if key.ends_with('/') { name } else { script_name(name) };
                    self.dialog = Some(Dialog::Rename { name: name.to_string(), key });
                }
                Request::Delete(key) => {
                    let users = users_of(&self.assets, &key);
                    self.dialog = Some(Dialog::Delete { key, users });
                }
                Request::Move(key, folder) => {
                    let slash = if key.ends_with('/') { "/" } else { "" };
                    let target = format!("{folder}{}{slash}", name_in(&key));
                    self.move_asset(&key, &target, ctx);
                }
                Request::Edit(place) => self.show_message(open_code(&place)),
                Request::Message(text) => self.show_message(text),
            }
        }
        self.answer_game(ctx);
        if self.closing {
            ctx.exit();
        }
    }

    /// Not in the middle of a drag, and not what a script changed.
    fn save_graphics(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        let playing = self.is_playing();
        let was_playing = std::mem::replace(&mut self.was_playing, playing);
        if playing {
            return;
        }
        if was_playing {
            ctx.graphics = self.graphics.clone();
            ctx.time.scale = 1.0;
        }
        if ctx.graphics != self.graphics && !ui.is_any_item_active() {
            self.graphics = ctx.graphics.clone();
            build_job::save_graphics(&self.graphics);
        }
    }

    fn update_transforms(&mut self, ctx: &mut EngineContext) {
        let started = Instant::now();
        self.scene.update_transforms();
        ctx.profiler.add(Section::Transforms, started);
    }

    /// The game can open another scene or quit, but only while it plays.
    fn answer_game(&mut self, ctx: &mut EngineContext) {
        let request = ctx.take_game_request();
        if !self.is_playing() {
            return;
        }
        match request {
            Some(GameRequest::LoadScene(key)) => {
                match SceneData::load(&self.assets.path_of(&key)) {
                    Ok((data, _)) => {
                        self.selection = Selection::None;
                        data.apply(&mut self.scene, ctx, &self.registry, &mut self.assets);
                    }
                    Err(e) => self.show_message(e.to_string()),
                }
            }
            Some(GameRequest::Quit) => self.toggle_play(ctx),
            None => {}
        }
    }

    /// Finds new files, and reads the shader files again when they were saved.
    fn update_files(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        self.file_time -= ctx.time.real_delta();
        // a dragged file is known by its place in the list
        if self.file_time > 0.0 || ui.is_mouse_down(MouseButton::Left) {
            return;
        }
        self.read_files(ctx);
    }

    fn read_files(&mut self, ctx: &mut EngineContext) {
        self.file_time = FILE_TIME;
        self.assets.refresh();
        let scripts = self.assets.update_scripts(ctx.scripts.as_ref());
        // not for all files when the editor starts
        if self.history.is_some() && !scripts.is_empty() {
            self.show_message(format!("Read {}", scripts.join(", ")));
        }
        for shader in self.assets.update_shaders(&mut ctx.shaders) {
            for object in self.scene.objects() {
                let material = self.scene.get_component_mut::<Material>(object);
                if let Some(material) = material.filter(|m| m.shader().name() == shader.name()) {
                    material.set_shader(shader.clone());
                }
            }
            match shader.error() {
                Some(error) => {
                    let place = Place {
                        file: self.assets.path_of(shader.name()).display().to_string(),
                        line: line_of_error(error) as u32,
                        column: 1,
                    };
                    log::write(Level::Error, error.to_string(), Some(place));
                }
                // not for all files when the editor starts
                None if self.history.is_some() => {
                    self.show_message(format!("Read {}", shader.name()));
                }
                None => {}
            }
        }
    }

    fn create_shader(&mut self, key: &str) {
        let path = match create_file(&self.assets.path_of(key), shader::TEMPLATE) {
            Ok(path) => path,
            Err(reason) => {
                self.show_message(reason);
                return;
            }
        };
        self.assets.refresh();
        // read it in the next frame
        self.file_time = 0.0;
        self.show_message(open_code(&CodePlace::start_of(path)));
    }

    fn create_folder(&mut self, key: &str) {
        match std::fs::create_dir_all(self.assets.path_of(key)) {
            Ok(()) => self.assets.refresh(),
            Err(e) => self.show_message(format!("No new folder: {e}")),
        }
    }

    /// Moves or renames a file or a folder. All scenes that use it get the new name.
    fn move_asset(&mut self, old_key: &str, new_key: &str, ctx: &mut EngineContext) {
        let (from, to) = (old_key.trim_end_matches('/'), new_key.trim_end_matches('/'));
        if from == to {
            return;
        }
        let problem = if self.is_playing() {
            Some("Stop playing to move files")
        } else if is_sky(from) {
            Some("All scenes need this folder for the sky, so it stays here")
        } else if moved_key(to, from, to).is_some() {
            Some("A folder can not move into itself")
        } else {
            None
        };
        if let Some(problem) = problem {
            self.show_message(problem.into());
            return;
        }
        self.commit();
        // only a scene can be changed safely, code is for the user
        let is_script =
            |file: &String| self.assets.files().any(|(key, kind)| key == file && kind.is_script());
        let mut scripts = users_of(&self.assets, old_key);
        scripts.retain(is_script);
        if let Err(e) = self.assets.rename(from, to) {
            self.show_message(e.to_string());
            return;
        }
        if extension_of(to) == CSHARP_EXTENSION {
            self.rename_class(to, script_name(from), script_name(to));
        }
        self.move_in_scenes(from, to);
        build_job::move_first_scene(from, to);
        let open = [&mut self.file, &mut self.last_scene, &mut self.scene_before];
        for open in open.into_iter().flatten() {
            if let Some(moved) = moved_key(open, from, to) {
                if !is_prefab(&moved) {
                    projects::remember_scene(&moved);
                }
                *open = moved;
            }
        }
        if let Some(folder) = moved_key(&self.files.folder, from, to) {
            self.files.folder = folder;
        }
        self.remove_shaders(from, ctx);
        self.read_files(ctx);
        self.move_in_open_scene(from, to, ctx);
        self.show_message(format!("{from} is {to} now"));
        if !scripts.is_empty() {
            report!(
                Warning,
                "{} still has the old name {from}: change it there",
                scripts.join(", ")
            );
        }
    }

    fn rename_class(&mut self, key: &str, old: &str, new: &str) {
        let path = self.assets.path_of(key);
        let result = std::fs::read_to_string(&path).and_then(|code| {
            let changed = rename_word(&code, old, new);
            if changed == code { Ok(()) } else { std::fs::write(&path, changed) }
        });
        if let Err(e) = result {
            report!(Error, "{key}: {e}");
        }
    }

    fn move_in_scenes(&self, from: &str, to: &str) {
        for key in self.assets.files_of(AssetKind::Scene) {
            let path = self.assets.path_of(&key);
            let result = SceneData::load(&path).and_then(|(data, view)| {
                data.after_move(from, to).map_or(Ok(()), |data| data.save(view, &path))
            });
            if let Err(e) = result {
                report!(Error, "{e}");
            }
        }
        for key in self.assets.files_of(AssetKind::Prefab) {
            let path = self.assets.path_of(&key);
            let result = PrefabData::load(&path)
                .and_then(|data| data.after_move(from, to).map_or(Ok(()), |data| data.save(&path)));
            if let Err(e) = result {
                report!(Error, "{e}");
            }
        }
    }

    fn move_in_open_scene(&mut self, from: &str, to: &str, ctx: &EngineContext) {
        let Some(history) = &mut self.history else { return };
        let uses_it = history.current().after_move(from, to).is_some();
        history.update(|data| data.after_move(from, to));
        if uses_it {
            let data = history.current().clone();
            self.apply(&data, ctx);
        }
    }

    /// `key` is a file, or a folder without the slash.
    fn remove_shaders(&self, key: &str, ctx: &mut EngineContext) {
        let names: Vec<_> = ctx.shaders.iter().map(|shader| shader.name().to_string()).collect();
        for name in names.iter().filter(|name| moved_key(name, key, key).is_some()) {
            ctx.shaders.remove_shader(name);
        }
    }

    fn delete_asset(&mut self, key: &str, ctx: &mut EngineContext) {
        if is_sky(key) {
            self.show_message("All scenes need this folder for the sky, so it stays here".into());
            return;
        }
        if let Err(reason) = recycle(&self.assets.path_of(key)) {
            self.show_message(reason);
            return;
        }
        let name = key.trim_end_matches('/');
        self.assets.forget(name);
        self.remove_shaders(name, ctx);
        if moved_key(&self.files.folder, name, name).is_some() {
            self.files.folder = folder_of(key).to_string();
        }
        self.show_message(format!("{name} is in the Recycle Bin"));
    }

    // scripts

    fn create_script(&mut self, name: &str, language: Language, key: &str) {
        let path = self.assets.path_of(key);
        let created = match language {
            Language::Lua => create_lua(&path),
            Language::CSharp => create_csharp(&path, name, project_folder().as_deref()),
            Language::Rust => create_script(&path, name),
        };
        match created {
            Ok(path) => {
                self.assets.refresh();
                self.show_message(open_code(&CodePlace::start_of(path)));
            }
            Err(reason) => self.show_message(format!("No new script: {reason}")),
        }
    }

    fn open_last_scene(&mut self, ctx: &EngineContext) {
        if self.last_scene.is_none() || self.is_loading_scripts() || self.has_changes() {
            return;
        }
        // it can be deleted since then
        if let Some(key) = self.last_scene.take().filter(|key| self.assets.path_of(key).is_file()) {
            self.run(Next::OpenScene(key), ctx);
        }
    }

    /// The compiler works all the time, this reads what it did.
    fn update_scripts(&mut self) {
        let Some(compiler) = &self.compiler else { return };
        for event in compiler.events().collect::<Vec<_>>() {
            match event {
                ScriptEvent::Compiling => self.scripts = Scripts::Compiling(Instant::now()),
                ScriptEvent::Ready(library) => {
                    self.console.set_rust_errors(Vec::new());
                    self.scripts = Scripts::Ready(library, 0);
                }
                ScriptEvent::Failed(errors) => {
                    self.console.set_rust_errors(errors);
                    self.scripts = Scripts::Idle;
                }
                ScriptEvent::EngineChanged => self.show_message(
                    "The code of the engine changed. Close the editor and run it again to use it"
                        .into(),
                ),
            }
        }
    }

    /// The new code is used at once, also while the game plays.
    fn update_csharp(&mut self, ctx: &EngineContext) {
        let Some(compiler) = &self.csharp_compiler else { return };
        for event in compiler.events().collect::<Vec<_>>() {
            match event {
                CSharpEvent::Compiling => self.csharp_started = Some(Instant::now()),
                CSharpEvent::Ready(library) => {
                    self.csharp_started = None;
                    self.console.set_csharp_errors(Vec::new());
                    match ctx.scripts.load_library(&library) {
                        Ok(()) => self.show_message("The new C# scripts are ready".into()),
                        Err(reason) => report!(Error, "The C# scripts can not run: {reason}"),
                    }
                }
                CSharpEvent::Failed(errors) => {
                    self.csharp_started = None;
                    self.console.set_csharp_errors(errors);
                }
            }
        }
    }

    fn is_loading_scripts(&self) -> bool {
        !matches!(self.scripts, Scripts::Idle) || self.csharp_started.is_some()
    }

    /// The popup covers the editor while the scripts change, as in Unity.
    fn draw_compiling(&mut self, ctx: &EngineContext, ui: &Ui) {
        const TITLE: &str = "Scripts";
        let width = px(340.0);
        let is_open = unsafe { sys::igIsPopupOpen_Str(c"Scripts".as_ptr(), 0) };
        let wanted = self.is_loading_scripts()
            && !self.is_playing()
            && self.dialog.is_none()
            // do not stop a drag or the typing of a name
            && (is_open || !(ui.is_any_item_active() || self.camera.is_active()));
        if wanted && !is_open {
            ui.open_popup(TITLE);
        }
        if !wanted && !is_open {
            return;
        }
        let center = Vec2::from(ui.io().display_size) / 2.0;
        unsafe {
            let place = sys::ImVec2::new(center.x, center.y);
            sys::igSetNextWindowPos(
                place,
                sys::ImGuiCond_Always as i32,
                sys::ImVec2::new(0.5, 0.5),
            );
        }
        let flags = WindowFlags::ALWAYS_AUTO_RESIZE | WindowFlags::NO_MOVE;
        let _fade = motion::popup(ui, TITLE);
        let popup = ui.modal_popup_config(TITLE).flags(flags);
        let style = widgets::dialog_style(ui);
        let popup = popup.begin_popup();
        drop(style);
        let Some(popup) = popup else { return };
        if !wanted {
            ui.close_current_popup();
            return;
        }
        match &self.scripts {
            Scripts::Compiling(started) => {
                ui.text(format!("Compiling the scripts ({} s)", started.elapsed().as_secs()));
            }
            Scripts::Ready(..) => ui.text("Loading the new scripts"),
            Scripts::Idle => {
                let seconds = self.csharp_started.map_or(0, |started| started.elapsed().as_secs());
                ui.text(format!("Compiling the C# scripts ({seconds} s)"));
            }
        }
        ui.dummy([0.0, 2.0]);
        draw_busy_bar(ui, width);
        ui.dummy([0.0, 2.0]);
        popup.end();

        // the popup shows this step for a moment too
        if let Scripts::Ready(library, frames) = &mut self.scripts {
            *frames += 1;
            if *frames > LOADING_FRAMES {
                let library = std::mem::take(library);
                self.scripts = Scripts::Idle;
                self.load_scripts(&library, ctx);
            }
        }
    }

    /// Changes the scripts of all objects while the editor stays open.
    fn load_scripts(&mut self, library: &Path, ctx: &EngineContext) {
        let registry = match self.libraries.load(library) {
            Ok(registry) => registry,
            Err(reason) => {
                report!(Error, "The scripts are still the old ones: {reason}");
                return;
            }
        };
        self.commit();
        let Some(data) = self.history.as_ref().map(|history| history.current().clone()) else {
            return;
        };
        self.registry = registry;
        self.apply(&data, ctx);
        // a script can have new fields now
        let data = self.capture();
        if let Some(history) = &mut self.history {
            history.replace_current(data);
        }
        self.show_message("The new scripts are ready".into());
    }

    /// Moves the new messages to the Console. An error shows in the status bar too.
    fn read_log(&mut self) {
        for message in log::take() {
            if message.level == Level::Error {
                self.message = Some((message.text.clone(), MESSAGE_TIME));
            }
            self.console.add(message);
        }
    }

    fn ask_build(&mut self) {
        let scenes = self.assets.files_of(AssetKind::Scene);
        if scenes.is_empty() {
            self.show_message("Save a scene first, the game starts with it".into());
            return;
        }
        let mut config = build_job::load_settings();
        if !scenes.contains(&config.scene) {
            let open = self.file.clone().filter(|file| scenes.contains(file));
            config.scene = open.unwrap_or_else(|| scenes[0].clone());
        }
        config.lock_mouse = self.game.lock_mouse;
        self.dialog = Some(Dialog::Build { config, scenes });
    }

    fn start_build(&mut self, config: GameConfig) {
        match BuildJob::start(config, &self.assets.path_of("")) {
            Ok(job) => self.build = Some(job),
            Err(reason) => self.show_message(format!("The build failed: {reason}")),
        }
    }

    /// The scripts get the mouse and the keys only while the user is in the Game tab.
    fn update_scene(&mut self, ctx: &mut EngineContext) {
        self.scene.preview = self.selection.object();
        if self.is_playing() && self.game.focused && !self.camera.is_active() {
            run_scene(&mut self.scene, ctx, &mut self.registry, &mut self.assets);
            return;
        }
        let input = std::mem::take(&mut ctx.input);
        let mouse = std::mem::take(&mut ctx.mouse);
        run_scene(&mut self.scene, ctx, &mut self.registry, &mut self.assets);
        ctx.input = input;
        ctx.mouse = mouse;
    }

    fn context<'a>(
        &'a mut self,
        engine: &'a mut EngineContext,
        requests: &'a mut Vec<Request>,
    ) -> EditorContext<'a> {
        EditorContext {
            scene: &mut self.scene,
            camera: &mut self.camera,
            game: &mut self.game,
            tool: &mut self.tool,
            engine,
            selection: &mut self.selection,
            registry: &self.registry,
            assets: &mut self.assets,
            console: &mut self.console,
            files: &mut self.files,
            requests,
        }
    }

    fn show_message(&mut self, text: String) {
        report!(Info, "{text}");
        self.message = Some((text, MESSAGE_TIME));
    }

    // history

    fn capture(&mut self) -> SceneData {
        SceneData::capture(&mut self.scene, &self.registry, &mut self.assets)
    }

    /// Keeps the selection when its object is still there, also with another name.
    fn apply(&mut self, data: &SceneData, ctx: &EngineContext) {
        let selected = self.selection.object().map(|object| {
            let name = self.scene.name(object).to_string();
            let before = self.capture();
            let index =
                before.index_of(&name).filter(|_| before.object_count() == data.object_count());
            let same_place = index.and_then(|index| data.name_at(index)).map(str::to_string);
            (name, same_place)
        });
        data.apply(&mut self.scene, ctx, &self.registry, &mut self.assets);
        if let Some((name, same_place)) = selected {
            let find = |name: &str| self.scene.find_engine_object(name);
            let object = find(&name).or_else(|| find(&same_place?));
            self.selection = object.map_or(Selection::None, Selection::Object);
        }
    }

    fn commit(&mut self) {
        self.touched = false;
        if self.is_playing() {
            return;
        }
        let data = self.capture();
        if let Some(history) = &mut self.history {
            history.commit(data);
        }
    }

    /// One drag is one step: wait until the mouse and the text boxes are released.
    fn commit_when_idle(&mut self, ctx: &EngineContext, ui: &Ui) {
        let busy = ui.is_any_item_active() || ui.is_mouse_down(MouseButton::Left);
        self.touched |= busy || ctx.input.is_any_key_pressed();
        if self.touched && !busy {
            self.commit();
        }
    }

    fn undo(&mut self, ctx: &EngineContext) {
        self.step(ctx, History::undo);
    }

    fn redo(&mut self, ctx: &EngineContext) {
        self.step(ctx, History::redo);
    }

    fn step(&mut self, ctx: &EngineContext, step: fn(&mut History) -> Option<&SceneData>) {
        if self.is_playing() {
            return;
        }
        self.commit();
        if let Some(data) = self.history.as_mut().and_then(step).cloned() {
            self.apply(&data, ctx);
        }
    }

    fn has_changes(&self) -> bool {
        self.history.as_ref().is_some_and(History::has_changes)
    }

    fn handle_shortcuts(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        let input = &ctx.input;
        let control =
            input.is_key_down(KeyCode::LeftControl) || input.is_key_down(KeyCode::RightControl);
        let shift = input.is_key_down(KeyCode::LeftShift) || input.is_key_down(KeyCode::RightShift);
        let is_loading = self.is_loading_scripts() && !self.is_playing();
        if !control || is_loading || self.dialog.is_some() {
            return;
        }
        if input.is_key_pressed(KeyCode::P) {
            self.toggle_play(ctx);
            return;
        }
        if self.is_playing() || ui.is_any_item_active() || self.camera.is_active() {
            return;
        }
        if input.is_key_pressed(KeyCode::S) {
            if shift { self.ask_name(None) } else { self.save(None, ctx) }
        } else if input.is_key_pressed(KeyCode::Y) || (shift && input.is_key_pressed(KeyCode::Z)) {
            self.redo(ctx);
        } else if input.is_key_pressed(KeyCode::Z) {
            self.undo(ctx);
        } else if input.is_key_pressed(KeyCode::B) && self.build.is_none() {
            self.ask_then(Next::Build, ctx);
        } else if shift && input.is_key_pressed(KeyCode::F) {
            self.context(ctx, &mut Vec::new()).align_camera_with_view();
        }
    }

    // files

    fn import_dropped_files(&mut self, ctx: &mut EngineContext, requests: &mut Vec<Request>) {
        for path in std::mem::take(&mut ctx.dropped_files) {
            if self.is_playing() {
                self.show_message("Stop playing to import files".into());
                return;
            }
            match self.assets.import(&path, &self.files.folder) {
                Ok((key, AssetKind::Model)) => {
                    self.context(ctx, requests).add_model(&key, None);
                    self.touched = true;
                }
                Ok((key, _)) => self.show_message(format!("Imported {key}")),
                Err(e) => self.show_message(e.to_string()),
            }
        }
    }

    fn is_prefab_open(&self) -> bool {
        self.file.as_deref().is_some_and(is_prefab)
    }

    fn scene_name(&self) -> &str {
        let file = self.file.as_deref().unwrap_or("Untitled");
        let file = file.rsplit('/').next().unwrap_or(file);
        file.rsplit_once('.').map_or(file, |(name, _)| name)
    }

    fn ask_name(&mut self, next: Option<Next>) {
        let name = self.scene_name().to_string();
        self.dialog = Some(Dialog::SaveAs { name, next });
    }

    /// Asks for a name the first time.
    fn save(&mut self, next: Option<Next>, ctx: &EngineContext) {
        match self.file.clone() {
            Some(file) => self.save_as(file, next, ctx),
            None => self.ask_name(next),
        }
    }

    fn save_as(&mut self, key: String, next: Option<Next>, ctx: &EngineContext) {
        self.commit();
        if is_prefab(&key) {
            self.save_prefab(&key, next, ctx);
            return;
        }
        let Some(history) = &mut self.history else { return };
        // while playing this is the scene before Play
        if let Err(e) =
            history.current().save(Some(self.camera.scene_view()), &self.assets.path_of(&key))
        {
            self.show_message(e.to_string());
            return;
        }
        history.mark_saved();
        self.assets.refresh();
        self.show_message(format!("Saved {key}"));
        projects::remember_scene(&key);
        self.scene_before = None;
        self.file = Some(key);
        if let Some(next) = next {
            self.run(next, ctx);
        }
    }

    // prefabs

    /// Of the object, or an empty one. The object is the first copy.
    fn create_prefab(&mut self, object: Option<EngineObject>, folder: &str) {
        if self.is_playing() {
            self.show_message("Stop playing to make a prefab".into());
            return;
        }
        let Some(object) = object.filter(|object| self.scene.contains(*object)) else {
            let key = prefabs::free_key(&self.assets, folder, "NewPrefab");
            if self.write_prefab(&key, vec![ObjectData::new("NewPrefab")]) {
                let name = script_name(name_in(&key)).to_string();
                self.dialog = Some(Dialog::Rename { key, name });
            }
            return;
        };
        let objects = capture_object(&mut self.scene, &self.registry, &mut self.assets, object);
        let key = prefabs::free_key(&self.assets, folder, self.scene.name(object));
        if self.write_prefab(&key, objects) {
            self.scene.add_component(object, PrefabLink { key: key.clone() });
            self.selection = Selection::Object(object);
            self.touched = true;
            self.show_message(format!("{key} is ready: drag it into a scene to use it again"));
        }
    }

    fn write_prefab(&mut self, key: &str, objects: Vec<ObjectData>) -> bool {
        let Some(prefab) = PrefabData::new(objects) else { return false };
        if let Err(e) = prefab.save(&self.assets.path_of(key)) {
            self.show_message(e.to_string());
            return false;
        }
        self.assets.refresh();
        // the user wants to see it
        self.files.folder = folder_of(key).to_string();
        true
    }

    /// Writes the prefab and changes all copies of it. False when it did not work.
    fn change_prefab(&mut self, key: &str, mut new: PrefabData, ctx: &EngineContext) -> bool {
        let path = self.assets.path_of(key);
        let result = PrefabData::load(&path).and_then(|old| {
            new.keep_names_of(&old);
            new.save(&path).map(|()| old)
        });
        let old = match result {
            Ok(old) => old,
            Err(e) => {
                self.show_message(e.to_string());
                return false;
            }
        };
        let count = prefabs::update_files(&self.assets, key, &old, &new);
        if let Some(history) = &mut self.history {
            let before = history.current().clone();
            // an undo must not bring the old prefab back
            history.update(|data| {
                let mut data = data.clone();
                (data.update_copies(key, &old, &new) > 0).then_some(data)
            });
            if *history.current() != before {
                let data = history.current().clone();
                self.apply(&data, ctx);
                // new parts can have other names in this scene
                let data = self.capture();
                if let Some(history) = &mut self.history {
                    history.replace_current(data);
                }
            }
        }
        let others = match count {
            0 => String::new(),
            1 => ", also in 1 other file".to_string(),
            _ => format!(", also in {count} other files"),
        };
        self.show_message(format!("Saved {key} and its copies{others}"));
        true
    }

    /// The prefab is open alone: its copy in this scene is the new version.
    fn save_prefab(&mut self, key: &str, next: Option<Next>, ctx: &EngineContext) {
        let new = self.history.as_ref().and_then(|history| {
            let data = history.current();
            data.prefab_of(data.copy_of(key)?)
        });
        let Some(new) = new else {
            self.show_message(
                "The prefab is not in the scene any more. Undo brings it back".into(),
            );
            return;
        };
        if !self.can_use(key, &new) || !self.change_prefab(key, new, ctx) {
            return;
        }
        if let Some(history) = &mut self.history {
            history.mark_saved();
        }
        if let Some(next) = next {
            self.run(next, ctx);
        }
    }

    fn can_use(&mut self, key: &str, new: &PrefabData) -> bool {
        if new.contains(key) {
            self.show_message(format!("Not saved: {key} has a copy of itself inside"));
            return false;
        }
        true
    }

    fn apply_prefab(&mut self, object: EngineObject, ctx: &EngineContext) {
        self.commit();
        let Some(link) = self.scene.get_component::<PrefabLink>(object) else { return };
        let (key, name) = (link.key.clone(), self.scene.name(object).to_string());
        let current = self.history.as_ref().map(History::current);
        let Some(new) = current.and_then(|data| data.prefab_of(&name)) else { return };
        if self.can_use(&key, &new) {
            self.change_prefab(&key, new, ctx);
        }
    }

    fn revert_prefab(&mut self, object: EngineObject, ctx: &EngineContext) {
        self.commit();
        let Some(link) = self.scene.get_component::<PrefabLink>(object) else { return };
        let name = self.scene.name(object).to_string();
        let prefab = match PrefabData::load(&self.assets.path_of(&link.key)) {
            Ok(prefab) => prefab,
            Err(e) => {
                self.show_message(e.to_string());
                return;
            }
        };
        let Some(mut data) = self.history.as_ref().map(|history| history.current().clone()) else {
            return;
        };
        data.revert_copy(&name, &prefab);
        self.apply(&data, ctx);
        self.commit();
    }

    /// Unsaved work needs an answer first.
    fn ask_then(&mut self, next: Next, ctx: &EngineContext) {
        self.commit();
        if self.has_changes() {
            self.dialog = Some(Dialog::Unsaved(next));
        } else {
            self.run(next, ctx);
        }
    }

    fn run(&mut self, next: Next, ctx: &EngineContext) {
        if next == Next::Exit {
            self.closing = true;
            return;
        }
        if next == Next::Build {
            self.ask_build();
            return;
        }
        if next == Next::Projects {
            match projects::start_editor(None) {
                Ok(()) => self.closing = true,
                Err(reason) => self.show_message(reason),
            }
            return;
        }
        let (data, view, file) = match next {
            Next::OpenScene(key) if is_prefab(&key) => {
                match PrefabData::load(&self.assets.path_of(&key)) {
                    Ok(prefab) => {
                        let open = self.file.clone().filter(|file| !is_prefab(file));
                        self.scene_before = open.or(self.scene_before.take());
                        (SceneData::for_prefab(&prefab, &key), None, Some(key))
                    }
                    Err(e) => {
                        self.show_message(e.to_string());
                        return;
                    }
                }
            }
            Next::OpenScene(key) => match SceneData::load(&self.assets.path_of(&key)) {
                Ok((data, view)) => {
                    projects::remember_scene(&key);
                    (data, view, Some(key))
                }
                Err(e) => {
                    self.show_message(e.to_string());
                    return;
                }
            },
            Next::NewScene2d => (SceneData::new_2d(), None, None),
            _ => (SceneData::new_3d(), None, None),
        };
        if !file.as_deref().is_some_and(is_prefab) {
            self.scene_before = None;
        }
        self.before_play = None;
        self.scene.set_playing(false);
        self.selection = Selection::None;
        data.apply(&mut self.scene, ctx, &self.registry, &mut self.assets);
        match view {
            Some(view) => self.camera.set_scene_view(view),
            None => self.camera = SceneCamera::behind(&self.scene.camera),
        }
        self.history = Some(History::new(self.capture()));
        self.touched = false;
        self.file = file;
        // the prefab is what the user wants to see
        let prefab = self.file.as_deref().filter(|key| is_prefab(key));
        let copy = prefab.and_then(|key| self.history.as_ref()?.current().copy_of(key));
        if let Some(object) = copy.and_then(|name| self.scene.find_engine_object(name)) {
            self.selection = Selection::Object(object);
            self.scene.update_transforms();
            focus(&self.scene, &mut self.camera, &mut self.game, object);
        }
    }

    fn draw_dialog(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        let Some(mut dialog) = self.dialog.take() else { return };
        match dialog.draw(ui, &self.assets) {
            Answer::Waiting => self.dialog = Some(dialog),
            Answer::Cancel => {}
            Answer::SaveAs(key, next) => self.save_as(key, next, ctx),
            Answer::NewShader(key) => self.create_shader(&key),
            Answer::NewScript(name, language, key) => self.create_script(&name, language, &key),
            Answer::NewFolder(key) => self.create_folder(&key),
            Answer::Rename(from, to) => self.move_asset(&from, &to, ctx),
            Answer::Delete(key) => self.delete_asset(&key, ctx),
            Answer::Build(config) => self.start_build(config),
            Answer::SaveThen(next) => self.save(Some(next), ctx),
            Answer::Discard(next) => self.run(next, ctx),
        }
    }

    // menus

    fn draw_file_menu(&mut self, ctx: &EngineContext, ui: &Ui) {
        let Some(_menu) = ui.begin_menu("File") else { return };
        let stopped = !self.is_playing();
        let item = |name: &str, shortcut: &str| {
            ui.menu_item_config(name).shortcut(shortcut).enabled(stopped).build()
        };
        if item("New or Open Project...", "") {
            self.ask_then(Next::Projects, ctx);
        }
        ui.separator();
        if item("New Scene", "") {
            self.ask_then(Next::NewScene, ctx);
        }
        if item("New 2D Scene", "") {
            self.ask_then(Next::NewScene2d, ctx);
        }
        if let Some(_menu) = ui.begin_menu_with_enabled("Open Scene", stopped) {
            let files = self.assets.files_of(AssetKind::Scene);
            if files.is_empty() {
                ui.text_disabled("no saved scenes");
            }
            for file in files {
                if ui.menu_item(&file) {
                    self.ask_then(Next::OpenScene(file), ctx);
                }
            }
        }
        ui.separator();
        if item("Save", "Ctrl+S") {
            self.save(None, ctx);
        }
        if item("Save As...", "Ctrl+Shift+S") {
            self.ask_name(None);
        }
        ui.separator();
        let ready = stopped && self.build.is_none();
        if ui.menu_item_config("Build Game...").shortcut("Ctrl+B").enabled(ready).build() {
            self.ask_then(Next::Build, ctx);
        }
        if source_folder().is_some()
            && ui.menu_item_config("Build Engine App").enabled(ready).build()
        {
            match BuildJob::start_app() {
                Ok(job) => self.build = Some(job),
                Err(reason) => self.show_message(format!("The build failed: {reason}")),
            }
        }
        let builds = build_job::builds_folder();
        if ui.menu_item_config("Show Builds").enabled(builds.is_some()).build()
            && let Some(builds) = builds
        {
            build_job::open_with_windows(&builds);
        }
    }

    fn draw_edit_menu(&mut self, ctx: &EngineContext, ui: &Ui) {
        let Some(_menu) = ui.begin_menu("Edit") else { return };
        let stopped = !self.is_playing();
        let can_undo = stopped && self.history.as_ref().is_some_and(History::can_undo);
        let can_redo = stopped && self.history.as_ref().is_some_and(History::can_redo);
        if ui.menu_item_config("Undo").shortcut("Ctrl+Z").enabled(can_undo).build() {
            self.undo(ctx);
        }
        if ui.menu_item_config("Redo").shortcut("Ctrl+Y").enabled(can_redo).build() {
            self.redo(ctx);
        }
        ui.separator();
        if ui.menu_item("Graphics Settings...") {
            self.show_graphics = true;
        }
        if ui.menu_item("Edit Style") {
            match style::file() {
                Ok(file) => self.show_message(open_code(&CodePlace::start_of(file))),
                Err(e) => self.show_message(format!("The style file can not be made: {e}")),
            }
        }
        widgets::help(ui, "The colors and sizes of the editor. They change when you save the file");
    }

    fn draw_menu_bar(&mut self, ctx: &mut EngineContext, ui: &Ui, requests: &mut Vec<Request>) {
        self.draw_file_menu(ctx, ui);
        self.draw_edit_menu(ctx, ui);
        if let Some(_menu) = ui.begin_menu("GameObject") {
            self.context(ctx, requests).draw_create_menu(ui, None);
            ui.separator();
            if ui.menu_item_config("Align Camera With View").shortcut("Ctrl+Shift+F").build() {
                self.context(ctx, requests).align_camera_with_view();
            }
            if ui.menu_item("Convert Sprites To 2D Physics") {
                let text = match convert_sprites(&mut self.scene) {
                    0 => "No sprite has 3D physics".to_string(),
                    count => format!(
                        "{count} sprites have 2D physics now. They do not touch 3D objects any more"
                    ),
                };
                requests.push(Request::Message(text));
            }
        }
        // the name of the scene is in the middle, as in the title of a window
        let star = if self.has_changes() { " *" } else { "" };
        let project = project_folder().map(|project| name_of(&project)).unwrap_or_default();
        let kind = if self.is_prefab_open() { "Prefab " } else { "" };
        let name = format!("{project}  -  {kind}{}{star}", self.scene_name());
        let name = visual(&name).into_owned();
        let place = (ui.window_size()[0] - ui.calc_text_size(&name)[0]) / 2.0;
        ui.same_line_with_pos(place.floor());
        ui.text_disabled(name);
    }

    /// Save, undo, redo and the tools on the left, Play in the middle.
    fn draw_toolbar(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        let panels = style::get().panels;
        let (toolbar, button) = (px(panels.toolbar), panels.tool_button.map(px));
        let play_width = px(PLAY_WIDTH);
        let colors = style::get().scene;
        let [_, top] = ui.cursor_pos();
        let width = ui.window_size()[0];
        let playing = self.is_playing();
        let corner = Vec2::from(ui.cursor_screen_pos());
        let bottom = corner + Vec2::new(0.0, toolbar);
        ui.get_window_draw_list()
            .add_rect(
                corner.to_array(),
                [corner.x + width, bottom.y],
                ui.style_color(StyleColor::WindowBg),
            )
            .filled(true)
            .build();
        if playing {
            // easy to see that changes are lost now
            ui.get_window_draw_list()
                .add_rect(
                    [corner.x, bottom.y - px(2.0)],
                    [corner.x + width, bottom.y],
                    colors.playing.array(),
                )
                .filled(true)
                .build();
        }

        let y = top + (toolbar - button[1]) / 2.0;
        ui.set_cursor_pos([px(8.0), y]);
        let can_undo = !playing && self.history.as_ref().is_some_and(History::can_undo);
        let can_redo = !playing && self.history.as_ref().is_some_and(History::can_redo);
        if tool_button(ui, symbols::SAVE, "Save (Ctrl+S)", !playing, false) {
            self.save(None, ctx);
        }
        ui.same_line_with_spacing(0.0, px(4.0));
        if tool_button(ui, symbols::UNDO, "Undo (Ctrl+Z)", can_undo, false) {
            self.undo(ctx);
        }
        ui.same_line_with_spacing(0.0, px(4.0));
        if tool_button(ui, symbols::REDO, "Redo (Ctrl+Y)", can_redo, false) {
            self.redo(ctx);
        }

        for (index, (tool, symbol, help)) in [
            (Tool::Move, symbols::MOVE, "Move (W)"),
            (Tool::Rotate, symbols::ROTATE, "Rotate (E)"),
            (Tool::Scale, symbols::SCALE, "Scale (R)"),
        ]
        .into_iter()
        .enumerate()
        {
            ui.same_line_with_spacing(0.0, if index == 0 { px(20.0) } else { px(4.0) });
            let selected = self.tool == tool;
            let help = format!("{help}\nHold Ctrl while dragging to go in steps");
            if tool_button(ui, symbol, &help, true, selected) {
                self.tool = tool;
            }
        }

        ui.same_line_with_spacing(0.0, px(20.0));
        let flat = self.camera.is_flat();
        let help =
            "2D view of the Scene tab (2)\nDrag with the right button to move, zoom with the wheel";
        if tool_button(ui, "2D", help, true, flat) {
            self.camera.set_flat(!flat);
        }

        if self.is_prefab_open() {
            ui.same_line_with_spacing(0.0, px(20.0));
            if ui.button_with_size("<  Back to the scene", [0.0, button[1]]) {
                let next = self.scene_before.clone().map_or(Next::NewScene, Next::OpenScene);
                self.ask_then(next, ctx);
            }
            widgets::help(ui, "You change the prefab. Save (Ctrl+S) also changes all its copies");
        }

        ui.set_cursor_pos([((width - play_width) / 2.0).floor(), y]);
        let (label, color) = if playing {
            (format!("{}  Stop", symbols::STOP), colors.stop.array())
        } else {
            (format!("{}  Play", symbols::PLAY), colors.play.array())
        };
        let clicked = {
            let _text = ui.push_style_color(StyleColor::Text, color);
            ui.button_with_size(format!("{label}###play"), [play_width, button[1]])
        };
        if ui.is_item_hovered() {
            ui.tooltip_text("Ctrl+P");
        }
        if clicked {
            self.toggle_play(ctx);
        }
        ui.set_cursor_pos([0.0, top + toolbar]);
    }

    /// The last message on the left, numbers about the scene on the right.
    fn draw_status_bar(&self, ui: &Ui) {
        let bar = px(style::get().panels.status_bar);
        let (colors, playing) = (style::get().colors, style::get().scene.playing.array());
        let (warning, error) = (colors.warning.array(), colors.error.array());
        let [width, height] = ui.window_size();
        let y = height - bar + (bar - ui.text_line_height()) / 2.0;
        ui.set_cursor_pos([px(10.0), y.floor()]);
        if let Some((message, _)) = &self.message {
            // an error of a shader has many lines
            let line: Vec<_> = message.split_whitespace().collect();
            ui.text_colored(warning, visual(&line.join(" ")));
        } else if let Some(build) = &self.build {
            ui.text_colored(warning, build.status());
        } else if let Scripts::Compiling(started) = &self.scripts {
            let seconds = started.elapsed().as_secs();
            ui.text_colored(warning, format!("Compiling the scripts ({seconds} s)"));
        } else if self.is_playing() && matches!(self.scripts, Scripts::Ready(..)) {
            ui.text_colored(warning, "New scripts are ready: stop the game to load them");
        } else if self.console.script_errors() > 0 {
            let count = self.console.script_errors();
            let text = format!("Errors in the scripts: {count}. The Console has them");
            ui.text_colored(error, text);
        } else if self.is_playing() {
            ui.text_colored(playing, "Playing: changes are lost when you stop");
        } else {
            ui.text_disabled("Ready");
        }
        let count = self.scene.objects().len();
        let objects = if count == 1 { "object" } else { "objects" };
        let numbers = format!("{count} {objects}     {:.0} FPS", ui.io().framerate);
        ui.set_cursor_pos([width - ui.calc_text_size(&numbers)[0] - px(10.0), y.floor()]);
        ui.text_disabled(numbers);
    }

    fn draw_dock_space(&mut self, ctx: &mut EngineContext, ui: &Ui, requests: &mut Vec<Request>) {
        let flags = WindowFlags::NO_DECORATION
            | WindowFlags::NO_MOVE
            | WindowFlags::MENU_BAR
            | WindowFlags::NO_DOCKING
            | WindowFlags::NO_BRING_TO_FRONT_ON_FOCUS
            | WindowFlags::NO_SAVED_SETTINGS;
        let style = (
            ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0])),
            ui.push_style_var(StyleVar::WindowRounding(0.0)),
            ui.push_style_var(StyleVar::WindowBorderSize(0.0)),
        );
        let background =
            ui.push_style_color(StyleColor::WindowBg, ui.style_color(StyleColor::MenuBarBg));
        let window = ui
            .window("Editor")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .flags(flags)
            .begin();
        style.0.pop();
        style.1.pop();
        style.2.pop();
        background.pop();
        if window.is_none() {
            return;
        }

        ui.menu_bar(|| self.draw_menu_bar(ctx, ui, requests));
        self.draw_toolbar(ctx, ui);
        self.draw_dialog(ctx, ui);
        self.draw_compiling(ctx, ui);
        ui.set_cursor_pos([0.0, ui.frame_height() + px(style::get().panels.toolbar)]);

        let status_bar = px(style::get().panels.status_bar);
        // imgui-rs has no safe wrapper for a dock space inside a window
        unsafe {
            // a drag in the scene must not move a floating panel
            (*sys::igGetIO()).ConfigWindowsMoveFromTitleBarOnly = true;
            let id = sys::igGetID_Str(DOCK_SPACE.as_ptr());
            if sys::igDockBuilderGetNode(id).is_null() {
                let [width, height] = ui.content_region_avail();
                build_default_layout(id, [width, height - status_bar]);
            }
            sys::igDockSpace(id, sys::ImVec2::new(0.0, -status_bar), 0, std::ptr::null());
        }
        self.draw_status_bar(ui);
    }
}

/// A light that moves from left to right: cargo does not say how much is left.
fn draw_busy_bar(ui: &Ui, width: f32) {
    let height = px(6.0);
    let [x, y] = ui.cursor_screen_pos();
    let light = width * 0.3;
    let start = (ui.time() as f32 * 0.8).fract() * (width + light) - light;
    let (from, to) = (x + start.max(0.0), x + (start + light).min(width));
    let draw_list = ui.get_window_draw_list();
    for (from, to, color) in
        [(x, x + width, StyleColor::FrameBg), (from, to, StyleColor::CheckMark)]
    {
        let bar = draw_list.add_rect([from, y], [to, y + height], ui.style_color(color));
        bar.filled(true).rounding(height / 2.0).build();
    }
    ui.dummy([width, height]);
}

/// The line in `0(12) : error` or `ERROR: 0:12:`, the two ways that drivers write it.
fn line_of_error(error: &str) -> usize {
    let numbers = error.split_once("0(").or_else(|| error.split_once("0:")).map(|(_, rest)| rest);
    let digits = numbers.map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next());
    digits.flatten().and_then(|digits| digits.parse().ok()).unwrap_or(1)
}

/// A flat button with a symbol. It has the accent color when it is `selected`.
fn tool_button(ui: &Ui, symbol: &str, help: &str, enabled: bool, selected: bool) -> bool {
    let _disabled = ui.begin_disabled(!enabled);
    let colors = style::get().colors;
    let (from, to) = if selected {
        (colors.selected.array(), colors.selected.array())
    } else {
        (colors.button.alpha(0.0).array(), colors.button_hovered.array())
    };
    let _flat = widgets::soft_button(ui, symbol, from, to);
    let _style = (
        ui.push_style_var(StyleVar::FramePadding([0.0, 0.0])),
        ui.push_style_var(StyleVar::FrameBorderSize(0.0)),
    );
    let clicked = ui.button_with_size(symbol, style::get().panels.tool_button.map(px));
    motion::track(ui, motion::id(symbol), ui.is_item_hovered());
    widgets::help(ui, help);
    clicked
}

/// Inspector on the left, Hierarchy on the right, Scene and Game in the middle and Project below.
/// Used until the user moves a panel, then imgui.ini remembers the layout.
unsafe fn build_default_layout(id: sys::ImGuiID, [width, height]: [f32; 2]) {
    unsafe {
        sys::igDockBuilderAddNode(id, sys::ImGuiDockNodeFlags_DockSpace);
        sys::igDockBuilderSetNodeSize(id, sys::ImVec2::new(width, height));
        let (mut inspector, mut hierarchy, mut project, mut scene) = (0, 0, 0, id);
        sys::igDockBuilderSplitNode(scene, sys::ImGuiDir_Left, 0.25, &mut inspector, &mut scene);
        sys::igDockBuilderSplitNode(scene, sys::ImGuiDir_Right, 0.22, &mut hierarchy, &mut scene);
        sys::igDockBuilderSplitNode(scene, sys::ImGuiDir_Down, 0.25, &mut project, &mut scene);
        sys::igDockBuilderDockWindow(c"###Inspector".as_ptr(), inspector);
        sys::igDockBuilderDockWindow(c"###Hierarchy".as_ptr(), hierarchy);
        sys::igDockBuilderDockWindow(c"###Project".as_ptr(), project);
        sys::igDockBuilderDockWindow(c"###Console".as_ptr(), project);
        sys::igDockBuilderDockWindow(c"###Profiler".as_ptr(), project);
        sys::igDockBuilderDockWindow(c"###Scene".as_ptr(), scene);
        sys::igDockBuilderDockWindow(c"###Game".as_ptr(), scene);
        sys::igDockBuilderFinish(id);
    }
}

#[cfg(test)]
mod tests {
    use super::line_of_error;

    #[test]
    fn finds_the_line_of_a_shader_error() {
        assert_eq!(line_of_error("a.shader\n0(12) : error C1503: undefined"), 12);
        assert_eq!(line_of_error("ERROR: 0:7: 'x' : syntax error"), 7);
        assert_eq!(line_of_error("no #fragment part"), 1);
    }
}
