use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::EngineError;
use crate::assets::GAME_FILE;
use crate::core::WindowProps;
use crate::graphics::Graphics;

/// The settings of a built game, in a file next to its program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    pub name: String,
    /// The first scene, such as `Scenes/menu.scene`.
    pub scene: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// The game takes the mouse while no button is on the screen.
    pub lock_mouse: bool,
    pub graphics: Graphics,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            name: "My Game".to_string(),
            scene: String::new(),
            width: 1280,
            height: 720,
            fullscreen: false,
            lock_mouse: true,
            graphics: Graphics::default(),
        }
    }
}

impl GameConfig {
    pub const FILE: &'static str = GAME_FILE;

    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let text = std::fs::read_to_string(path)
            .map_err(|source| EngineError::File { path: path.to_path_buf(), source })?;
        serde_json::from_str(&text).map_err(|e| EngineError::File {
            path: path.to_path_buf(),
            source: std::io::Error::other(e),
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), EngineError> {
        let write = || std::fs::write(path, serde_json::to_string_pretty(self)?);
        write().map_err(|source| EngineError::File { path: path.to_path_buf(), source })
    }

    /// The settings next to the running program. The folder of the program becomes the
    /// current one, so the game finds its files wherever it is started from.
    pub fn of_this_program() -> Result<Self, EngineError> {
        let failed = |source| EngineError::File { path: PathBuf::from(Self::FILE), source };
        let program = std::env::current_exe().map_err(failed)?;
        let folder = program.parent().unwrap_or(Path::new("."));
        let config = Self::load(&folder.join(Self::FILE))?;
        std::env::set_current_dir(folder).map_err(failed)?;
        Ok(config)
    }

    pub fn window(&self) -> WindowProps {
        let (width, height) = (self.width.max(320), self.height.max(200));
        WindowProps { fullscreen: self.fullscreen, ..WindowProps::new(&self.name, width, height) }
    }
}
