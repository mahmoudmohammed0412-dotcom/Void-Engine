//! The block world for one player (Java: mincraft.Demo2).
use VOID::camera::Camera;
use VOID::core::WindowProps;
use VOID::render::{App, Render, SyncMode};
use VOID::{EngineContext, EngineError};
use glam::Vec3;
use imgui::Ui;
use opengl::mincraft::BlockGame;
use opengl::mincraft::block::ChunkManager;

struct Demo2 {
    game: BlockGame,
    chunk_manager: ChunkManager,
}

impl App for Demo2 {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let game = BlockGame::new(ctx, Vec3::new(0.0, 50.0, 0.0), 1000.0)?;
        Ok(Self { game, chunk_manager: ChunkManager::default() })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, _ui: &Ui) {
        self.chunk_manager.update(self.game.camera().position());
        self.chunk_manager.upload_ready_chunks();
        self.game.update(ctx, &mut self.chunk_manager);
        self.game.render(&self.chunk_manager);
    }
}

fn main() -> Result<(), EngineError> {
    Render::new(WindowProps::new("Minecraft Demo2", 800, 600), SyncMode::VsyncOn)?.run::<Demo2>()
}
