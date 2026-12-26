//! The program of a finished game. "Build Game" in the editor makes it and adds the files
//! it needs, so it does nothing when it is started from here.
#![windows_subsystem = "windows"]

use std::path::Path;

use VOID::component::ComponentRegistry;
use VOID::game::{Game, GameConfig, show_error};
use VOID::live_scripts;
use VOID::log::{self, Level};
use VOID::render::{App, Render, SyncMode};
use VOID::{EngineContext, EngineError};
use imgui::Ui;

struct GameApp {
    game: Game,
}

impl App for GameApp {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let registry = match live_scripts::game_library() {
            Some(library) => live_scripts::load(&library).map_err(EngineError::Scripts)?,
            None => ComponentRegistry::default(),
        };
        Ok(Self { game: Game::new(ctx, GameConfig::of_this_program()?, registry)? })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        self.game.render(ctx, ui);
    }

    fn on_end(&mut self, ctx: &mut EngineContext) {
        self.game.save_settings(ctx);
    }
}

fn run() -> Result<(), EngineError> {
    let config = GameConfig::of_this_program()?;
    // the folder of the program is the current one now
    log::write_to_file(Path::new(log::FILE));
    if let Err(e) = config.graphics.card.suggest() {
        log::write(Level::Warning, format!("The graphics card can not be chosen: {e}"), None);
    }
    Render::new(config.window(), SyncMode::VsyncOn)?.run::<GameApp>()
}

fn stop(reason: &str) {
    log::write(Level::Error, format!("The game stopped: {reason}"), None);
    show_error(reason);
}

fn main() {
    std::panic::set_hook(Box::new(|info| stop(&info.to_string())));
    if let Err(e) = run() {
        stop(&e.to_string());
    }
}
