use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use super::frame::{Frame, Kind, MOST_BYTES};

/// A computer that can not follow any more has this much waiting for it.
const MOST_WAITING: usize = 4 * 1024 * 1024;
const PING_TIME: Duration = Duration::from_secs(1);
/// Loading a big scene stops a game for some seconds.
const SILENT_TIME: Duration = Duration::from_secs(45);
/// For how long the fast way counts as open after the last packet.
const FAST_TIME: Duration = Duration::from_secs(4);

/// The connection to another computer. Nothing here waits.
pub struct Peer {
    stream: TcpStream,
    /// 0 until the other one said hello.
    pub id: u8,
    /// The secret that every fast packet of this player starts with.
    pub token: u64,
    /// Where the fast packets come from.
    pub fast_place: Option<SocketAddr>,
    pub heard_fast: Option<Instant>,
    /// The other side gets our fast packets.
    pub gets_fast: bool,
    pub since: Instant,
    heard: Instant,
    pinged: Instant,
    input: Vec<u8>,
    output: Vec<u8>,
    closed: bool,
}

impl Peer {
    pub fn new(stream: TcpStream) -> std::io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        let now = Instant::now();
        Ok(Self {
            stream,
            id: 0,
            token: 0,
            fast_place: None,
            heard_fast: None,
            gets_fast: false,
            since: now,
            heard: now,
            pinged: now,
            input: Vec::new(),
            output: Vec::new(),
            closed: false,
        })
    }

    pub fn is_closed(&self) -> bool {
        self.closed || self.heard.elapsed() > SILENT_TIME || self.output.len() > MOST_WAITING
    }

    pub fn hears_fast(&self) -> bool {
        self.heard_fast.is_some_and(|time| time.elapsed() < FAST_TIME)
    }

    pub fn send(&mut self, frame: &Frame) {
        let bytes = frame.bytes();
        self.output.extend((bytes.len() as u32).to_le_bytes());
        self.output.extend(bytes);
    }

    pub fn write(&mut self) {
        if self.pinged.elapsed() > PING_TIME {
            self.pinged = Instant::now();
            self.send(&Frame::new(Kind::Ping, 0, 0, &[]));
        }
        while !self.output.is_empty() && !self.closed {
            match self.stream.write(&self.output) {
                Ok(0) => self.closed = true,
                Ok(count) => drop(self.output.drain(..count)),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.closed = true,
            }
        }
    }

    /// Everything that is complete.
    pub fn read(&mut self) -> Vec<Frame> {
        let mut bytes = [0; 16 * 1024];
        // not more in one frame, or a fast sender stops the game
        for _ in 0..64 {
            if self.closed {
                break;
            }
            match self.stream.read(&mut bytes) {
                Ok(0) => self.closed = true,
                Ok(count) => {
                    self.heard = Instant::now();
                    self.input.extend(&bytes[..count]);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.closed = true,
            }
        }
        let mut frames = Vec::new();
        let mut used = 0;
        while let Some((length, rest)) = self.input[used..].split_first_chunk::<4>() {
            let length = u32::from_le_bytes(*length) as usize;
            if length > MOST_BYTES {
                self.closed = true;
                break;
            }
            let Some(body) = rest.get(..length) else { break };
            frames.extend(Frame::read(body));
            used += 4 + length;
        }
        self.input.drain(..used);
        frames
    }
}
