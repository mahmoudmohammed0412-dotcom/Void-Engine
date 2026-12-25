mod game_client;
mod game_server;
mod packet;

pub use game_client::GameClient;
pub use game_server::GameServer;
pub use packet::Packet;

pub const PORT: u16 = 54555;
