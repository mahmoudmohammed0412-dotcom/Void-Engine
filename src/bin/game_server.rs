//! The server of `online_demo` (Java: mincraft.network.GameServer).
use VOID::EngineError;
use opengl::mincraft::network::{GameServer, PORT};

fn main() -> Result<(), EngineError> {
    let server = GameServer::bind(PORT)?;
    println!("Server started on port {}", server.port()?);
    server.run();
    Ok(())
}
