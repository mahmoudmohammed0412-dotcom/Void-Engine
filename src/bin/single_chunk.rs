//! One chunk of 16 x 16 x 16 blocks (Java: org.example.Main).
use VOID::core::WindowProps;
use VOID::render::{App, Render, SyncMode};
use VOID::{EngineContext, EngineError};
use glam::{IVec3, Vec3};
use imgui::Ui;
use opengl::mincraft::BlockGame;
use opengl::mincraft::block::{Chunk, WorldGenerator};

struct SingleChunk {
    game: BlockGame,
    chunk: Chunk,
}

impl App for SingleChunk {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let game = BlockGame::new(ctx, Vec3::new(0.0, 0.0, 3.0), 100.0)?;
        let mut chunk = Chunk::new(IVec3::ZERO);
        chunk.init_chunk(&WorldGenerator);
        chunk.generate_chunk();
        chunk.upload_data();
        Ok(Self { game, chunk })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, _ui: &Ui) {
        self.game.update(ctx, &mut self.chunk);
        self.game.render(&self.chunk);
    }
}

fn main() -> Result<(), EngineError> {
    Render::new(WindowProps::new("Minecraft", 800, 600), SyncMode::VsyncOn)?.run::<SingleChunk>()
}
