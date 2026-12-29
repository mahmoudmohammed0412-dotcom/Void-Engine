use std::path::PathBuf;
use std::rc::Rc;

use crate::EngineError;
use crate::audio::Audio;
use crate::camera::CameraPictures;
use crate::graphics::{Graphics, GraphicsLimits};
use crate::imgui::TextSizes;
use crate::input::{Gamepads, Input, Mouse};
use crate::network::Network;
use crate::profiler::Profiler;
use crate::scripting::{Prefabs, ScriptHost, ScriptHosts};
use crate::shader::{ShaderGlobalOverride, ShaderManager};
use crate::time::Time;

/// What the game asks the program that runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameRequest {
    /// The key of a scene file.
    LoadScene(String),
    Quit,
}

/// The shared engine state, handed to the app, the systems and the scripts.
/// It replaces the Java singletons (Input, Mouse, TimeFix, ShaderManager...).
pub struct EngineContext {
    pub time: Time,
    pub input: Input,
    pub mouse: Mouse,
    pub gamepads: Gamepads,
    /// Plays sounds that belong to no object. For the others there is `AudioSource`.
    pub audio: Audio,
    /// The other players. It stays connected when another scene opens.
    pub network: Network,
    pub shaders: ShaderManager,
    pub globals: ShaderGlobalOverride,
    pub profiler: Profiler,
    /// The quality of the picture. The game and its scripts can change it.
    pub graphics: Graphics,
    pub graphics_limits: GraphicsLimits,
    /// Runs the scripts in Lua and C#.
    pub scripts: Rc<dyn ScriptHost>,
    /// For the scripts, see `ScriptContext::spawn`.
    pub(crate) prefabs: Prefabs,
    /// What the cameras draw that do not show on the screen.
    pub camera_pictures: CameraPictures,
    /// The files that were dropped on the window in this frame.
    pub dropped_files: Vec<PathBuf>,
    /// How big the letters of ImGui are, in pixels of the screen.
    pub ui_text: TextSizes,
    /// 1.5 on a screen that Windows shows at 150%.
    pub screen_scale: f32,
    game_request: Option<GameRequest>,
    exit: bool,
    width: u32,
    height: u32,
}

impl EngineContext {
    pub(crate) fn new(width: u32, height: u32) -> Result<Self, EngineError> {
        Ok(Self::with_shaders(ShaderManager::new()?, GraphicsLimits::read(), width, height))
    }

    /// Without a window, so it has no shaders.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        let limits = GraphicsLimits::for_tests();
        let mut ctx = Self::with_shaders(ShaderManager::empty(), limits, 100, 100);
        ctx.audio = Audio::for_tests();
        ctx
    }

    fn with_shaders(
        shaders: ShaderManager,
        graphics_limits: GraphicsLimits,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            time: Time::default(),
            input: Input::default(),
            mouse: Mouse::default(),
            gamepads: Gamepads::default(),
            audio: Audio::default(),
            network: Network::default(),
            shaders,
            globals: ShaderGlobalOverride::default(),
            profiler: Profiler::default(),
            graphics: Graphics::default(),
            graphics_limits,
            scripts: Rc::new(ScriptHosts::new().expect("Lua always starts")),
            prefabs: Prefabs::default(),
            camera_pictures: CameraPictures::default(),
            dropped_files: Vec::new(),
            ui_text: TextSizes::default(),
            screen_scale: 1.0,
            game_request: None,
            exit: false,
            width,
            height,
        }
    }

    /// Opens another scene after this frame. `menu` is the same as `Scenes/menu.scene`.
    pub fn load_scene(&mut self, name: &str) {
        let key = if name.ends_with(".scene") {
            name.to_string()
        } else {
            format!("Scenes/{name}.scene")
        };
        self.game_request = Some(GameRequest::LoadScene(key));
    }

    /// Closes a built game. In the editor it is the same as Stop.
    pub fn quit_game(&mut self) {
        self.game_request = Some(GameRequest::Quit);
    }

    pub fn take_game_request(&mut self) -> Option<GameRequest> {
        self.game_request.take()
    }

    /// Ends the program after this frame.
    pub fn exit(&mut self) {
        self.exit = true;
    }

    pub(crate) fn is_exiting(&self) -> bool {
        self.exit
    }

    /// Framebuffer size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }

    pub(crate) fn set_size(&mut self, width: u32, height: u32) {
        // a minimized window reports 0x0
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
    }
}
