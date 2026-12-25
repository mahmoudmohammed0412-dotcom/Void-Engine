//! Plays a finished game: what the editor makes with "Build Game".

#[allow(clippy::module_inception)]
mod game;
mod game_config;
mod message_box;

pub use game::Game;
pub use game_config::GameConfig;
pub use message_box::show_error;
