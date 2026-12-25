//! The block world for several players (Java: mincraft.OnlineDemo).
//! Start `game_server` first. The first argument is the server, localhost by default.
use VOID::camera::Camera;
use VOID::core::WindowProps;
use VOID::render::{App, Render, SyncMode};
use VOID::{EngineContext, EngineError};
use glam::Vec3;
use imgui::Ui;
use opengl::mincraft::BlockGame;
use opengl::mincraft::block::{BlockType, ChunkManager};
use opengl::mincraft::network::{GameClient, PORT, Packet};

struct OnlineDemo {
    game: BlockGame,
    chunk_manager: ChunkManager,
    /// None when the server was not found, the game then works offline.
    net_client: Option<GameClient>,
}

impl App for OnlineDemo {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let host = std::env::args().nth(1).unwrap_or_else(|| "localhost".to_string());
        let net_client = GameClient::connect(&host, PORT)
            .inspect(|_| println!("Connected to server: {host}"))
            .inspect_err(|e| eprintln!("{e}, playing offline"))
            .ok();
        let game = BlockGame::new(ctx, Vec3::new(0.0, 50.0, 0.0), 1000.0)?;
        Ok(Self { game, chunk_manager: ChunkManager::default(), net_client })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, _ui: &Ui) {
        if let Some(client) = &mut self.net_client {
            client.poll_updates(&mut self.chunk_manager);
        }
        self.chunk_manager.update(self.game.camera().position());
        self.chunk_manager.upload_ready_chunks();
        let actions = self.game.update(ctx, &mut self.chunk_manager);

        if let Some(client) = &mut self.net_client {
            // the server replaces the id with the real one
            let position = self.game.camera().position();
            client.send(Packet::PlayerPosition { player_id: 0, position });
            for action in actions {
                let position = action.position;
                client.send(match action.block {
                    BlockType::Air => Packet::RemoveBlock { position },
                    block => Packet::AddBlock { position, block_id: block as i32 },
                });
            }
        }
        self.game.render(&self.chunk_manager);
    }
}

fn main() -> Result<(), EngineError> {
    let props = WindowProps::new("Minecraft Online", 800, 600);
    Render::new(props, SyncMode::VsyncOn)?.run::<OnlineDemo>()
}
