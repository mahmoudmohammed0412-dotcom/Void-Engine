use std::collections::HashMap;
use std::io::BufReader;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use glam::Vec3;

use super::Packet;
use crate::mincraft::block::{BlockType, BlockWorld};
use VOID::EngineError;

const TIMEOUT: Duration = Duration::from_secs(5);

pub struct GameClient {
    stream: TcpStream,
    /// Filled by the listener thread, read by the main thread.
    pending: Receiver<Packet>,
    listener: Option<JoinHandle<()>>,
    connected: bool,
    players: HashMap<i32, Vec3>,
}

impl GameClient {
    pub fn connect(host: &str, port: u16) -> Result<Self, EngineError> {
        let mut last_error = std::io::Error::other("the host has no address");
        for address in (host, port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, TIMEOUT) {
                Ok(stream) => return Self::listen(stream),
                Err(e) => last_error = e,
            }
        }
        Err(last_error.into())
    }

    fn listen(stream: TcpStream) -> Result<Self, EngineError> {
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let (sender, pending) = channel();
        let listener = std::thread::spawn(move || {
            while let Ok(packet) = Packet::read(&mut reader) {
                if sender.send(packet).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            stream,
            pending,
            listener: Some(listener),
            connected: true,
            players: HashMap::new(),
        })
    }

    pub fn send(&mut self, packet: Packet) {
        if !self.connected {
            return;
        }
        if let Err(e) = packet.write(&mut self.stream) {
            eprintln!("[Network] disconnected: {e}");
            self.connected = false;
        }
    }

    /// Applies what the other players did.
    pub fn poll_updates(&mut self, world: &mut impl BlockWorld) {
        while let Ok(packet) = self.pending.try_recv() {
            match packet {
                Packet::PlayerPosition { player_id, position } => {
                    if self.players.insert(player_id, position).is_none() {
                        println!("Player {player_id} joined");
                    }
                }
                Packet::AddBlock { position, block_id } => match BlockType::from_id(block_id) {
                    Some(block) => world.change_block(position, block),
                    None => eprintln!("[Network] unknown block {block_id}"),
                },
                Packet::RemoveBlock { position } => world.change_block(position, BlockType::Air),
            }
        }
    }

    /// The last known position of every other player.
    pub fn players(&self) -> &HashMap<i32, Vec3> {
        &self.players
    }
}

impl Drop for GameClient {
    fn drop(&mut self) {
        // the listener stops when the connection closes
        let _ = self.stream.shutdown(Shutdown::Both);
        if let Some(listener) = self.listener.take() {
            let _ = listener.join();
        }
    }
}
