use std::collections::HashMap;
use std::io::BufReader;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::Packet;
use VOID::EngineError;

const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

type Clients = Arc<Mutex<HashMap<i32, TcpStream>>>;

/// Sends every packet of a player to all the others.
pub struct GameServer {
    listener: TcpListener,
}

impl GameServer {
    /// Port 0 picks a free port.
    pub fn bind(port: u16) -> Result<Self, EngineError> {
        Ok(Self { listener: TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))? })
    }

    pub fn port(&self) -> Result<u16, EngineError> {
        Ok(self.listener.local_addr()?.port())
    }

    /// Runs until the program is closed.
    pub fn run(self) {
        let clients = Clients::default();
        for (id, stream) in (1..).zip(self.listener.incoming()) {
            let clients = clients.clone();
            match stream {
                Ok(stream) => {
                    std::thread::spawn(move || {
                        if let Err(e) = serve(id, stream, &clients) {
                            eprintln!("[Network] player {id}: {e}");
                        }
                        lock(&clients).remove(&id);
                        println!("Player {id} left");
                    });
                }
                Err(e) => eprintln!("[Network] {e}"),
            }
        }
    }
}

fn lock(clients: &Clients) -> std::sync::MutexGuard<'_, HashMap<i32, TcpStream>> {
    clients.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(id: i32, stream: TcpStream, clients: &Clients) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    lock(clients).insert(id, stream);
    println!("Player {id} joined");

    loop {
        let mut packet = match Packet::read(&mut reader) {
            Ok(packet) => packet,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => return Err(e),
            Err(_) => return Ok(()), // the player closed the connection
        };
        // the server knows who is talking
        if let Packet::PlayerPosition { player_id, .. } = &mut packet {
            *player_id = id;
        }
        // a player that can not be reached is removed
        lock(clients).retain(|&other, stream| other == id || packet.write(stream).is_ok());
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use glam::{IVec3, Vec3};

    use super::*;
    use crate::mincraft::block::{BlockType, BlockWorld};
    use crate::mincraft::network::GameClient;

    #[derive(Default)]
    struct Blocks(HashMap<IVec3, BlockType>);

    impl BlockWorld for Blocks {
        fn block_at(&self, world: IVec3) -> Option<BlockType> {
            self.0.get(&world).copied()
        }

        fn change_block(&mut self, world: IVec3, block: BlockType) {
            self.0.insert(world, block);
        }

        fn render(&self) {}
    }

    #[test]
    fn changes_reach_the_other_player_only() {
        let server = GameServer::bind(0).unwrap();
        let port = server.port().unwrap();
        std::thread::spawn(move || server.run());

        let mut a = GameClient::connect("127.0.0.1", port).unwrap();
        let mut b = GameClient::connect("127.0.0.1", port).unwrap();
        let (mut world_a, mut world_b) = (Blocks::default(), Blocks::default());
        let position = IVec3::new(1, -2, 3);

        // `b` may not be registered yet, so repeat until it answers
        let start = Instant::now();
        while world_b.0.is_empty() || b.players().is_empty() {
            assert!(start.elapsed() < Duration::from_secs(10), "nothing arrived");
            a.send(Packet::AddBlock { position, block_id: BlockType::Wood as i32 });
            a.send(Packet::AddBlock { position, block_id: 99 });
            a.send(Packet::PlayerPosition { player_id: 0, position: Vec3::ONE });
            std::thread::sleep(Duration::from_millis(10));
            b.poll_updates(&mut world_b);
        }
        a.poll_updates(&mut world_a);
        assert_eq!(world_b.block_at(position), Some(BlockType::Wood));
        assert!(!b.players().contains_key(&0));
        assert!(world_a.0.is_empty());
    }
}
