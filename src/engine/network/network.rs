use std::collections::{BTreeSet, HashMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use super::frame::{EVERYBODY, Frame, GREETING, Kind, MOST_BYTES};
use super::peer::Peer;

const HOST: u8 = 1;
const JOIN_TIME: Duration = Duration::from_secs(8);
/// Larger packets are cut in pieces on their way, and get lost more often.
const FAST_BYTES: usize = 1200;
const FAST_HELLO_TIME: Duration = Duration::from_millis(500);
/// Fast messages that no script takes are thrown away.
const MOST_EVENTS: usize = 4000;
/// Strangers that connect and say nothing.
const MOST_GUESTS: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetworkState {
    #[default]
    Off,
    Joining,
    Hosting,
    Joined,
}

impl NetworkState {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Joining => "joining",
            Self::Hosting => "hosting",
            Self::Joined => "joined",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetworkEvent {
    /// Another player came. For the one that joins it is also every player that is there.
    Joined(u8),
    Left(u8),
    Message {
        from: u8,
        text: String,
    },
    /// The connection to the host ended, or it never worked.
    Closed(String),
}

impl NetworkEvent {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Joined(_) => "joined",
            Self::Left(_) => "left",
            Self::Message { .. } => "message",
            Self::Closed(_) => "closed",
        }
    }

    pub fn player(&self) -> u8 {
        match self {
            Self::Joined(player) | Self::Left(player) | Self::Message { from: player, .. } => {
                *player
            }
            Self::Closed(_) => 0,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Message { text, .. } | Self::Closed(text) => text,
            _ => "",
        }
    }
}

/// Connects games on several computers. The host has the number 1, and every message goes
/// through it. It stays connected when another scene opens.
#[derive(Default)]
pub struct Network {
    state: NetworkState,
    id: u8,
    players: BTreeSet<u8>,
    events: VecDeque<NetworkEvent>,
    listener: Option<TcpListener>,
    fast: Option<UdpSocket>,
    fast_hello: Option<Instant>,
    /// For the host all the others, and for the others only the host.
    peers: Vec<Peer>,
    most_players: usize,
    connecting: Option<Receiver<Result<TcpStream, String>>>,
    number: u32,
    /// The newest fast message of every player.
    newest: HashMap<u8, u32>,
}

impl Network {
    pub fn state(&self) -> NetworkState {
        self.state
    }

    pub fn is_host(&self) -> bool {
        self.state == NetworkState::Hosting
    }

    /// The number of this player: 1 for the host, 0 without a connection.
    pub fn id(&self) -> u8 {
        self.id
    }

    /// The numbers of all players, also of this one.
    pub fn players(&self) -> Vec<u8> {
        self.players.iter().copied().collect()
    }

    /// The addresses of this computer that others can join, such as `192.168.1.5`.
    pub fn addresses() -> Vec<String> {
        let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME"));
        let Ok(found) = (name.unwrap_or_default().as_str(), 0).to_socket_addrs() else {
            return Vec::new();
        };
        let mut addresses: Vec<String> = found
            .map(|address| address.ip())
            .filter(|ip| matches!(ip, IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local()))
            .map(|ip| ip.to_string())
            .collect();
        addresses.sort();
        addresses.dedup();
        addresses
    }

    /// Opens a game for others. The port needs TCP and UDP.
    pub fn host(&mut self, port: u16, most_players: usize) -> Result<(), String> {
        self.stop();
        let open = |error| format!("the port {port} can not be opened: {error}");
        let (listener, fast) = open_both(port).map_err(open)?;
        listener.set_nonblocking(true).map_err(open)?;
        if fast.is_none() {
            report!(
                Warning,
                "[Network] the port {port} is not free for UDP, so messages are slower"
            );
        }
        self.fast = fast;
        self.listener = Some(listener);
        self.most_players = most_players.clamp(1, usize::from(u8::MAX));
        self.state = NetworkState::Hosting;
        self.id = HOST;
        self.players.insert(HOST);
        Ok(())
    }

    /// Starts to connect. Then the state is `Joined`, or there is a `Closed` event.
    pub fn join(&mut self, address: &str, port: u16) {
        self.stop();
        self.state = NetworkState::Joining;
        let (sender, receiver) = channel();
        let address = address.trim().to_string();
        // finding the computer can take seconds
        std::thread::spawn(move || drop(sender.send(connect(&address, port))));
        self.connecting = Some(receiver);
    }

    /// Leaves the game. The host ends it for everybody.
    pub fn stop(&mut self) {
        for peer in &mut self.peers {
            peer.write();
        }
        *self = Self::default();
    }

    /// Always arrives, and in the right order. Without a player it is for all the others.
    pub fn send(&mut self, text: &str, to: Option<u8>) -> Result<(), String> {
        if text.len() > MOST_BYTES - 16 {
            return Err(format!("a message can have {} bytes at most", MOST_BYTES - 16));
        }
        let to = to.unwrap_or(EVERYBODY);
        self.pass_on(&Frame::new(Kind::Message, self.id, to, text.as_bytes()));
        Ok(())
    }

    /// Faster, but some get lost. For what comes again soon, such as the place of a player.
    pub fn send_fast(&mut self, text: &str, to: Option<u8>) -> Result<(), String> {
        if text.len() > MOST_BYTES - 16 {
            return Err(format!("a message can have {} bytes at most", MOST_BYTES - 16));
        }
        self.number = self.number.wrapping_add(1);
        let mut data = self.number.to_le_bytes().to_vec();
        data.extend(text.as_bytes());
        self.pass_on(&Frame::new(Kind::Fast, self.id, to.unwrap_or(EVERYBODY), &data));
        Ok(())
    }

    /// What happened since the last call, the oldest first.
    pub fn receive(&mut self) -> Option<NetworkEvent> {
        self.events.pop_front()
    }

    /// Runs in every frame after the scripts, so what they sent does not wait.
    pub(crate) fn update(&mut self) {
        match self.state {
            NetworkState::Off => return,
            NetworkState::Joining => self.finish_connecting(),
            NetworkState::Hosting => self.accept(),
            NetworkState::Joined => self.greet_fast(),
        }
        self.read_fast();
        for index in 0..self.peers.len() {
            for frame in self.peers[index].read() {
                self.take(index, frame);
            }
        }
        self.drop_closed();
        for peer in &mut self.peers {
            peer.write();
        }
    }

    fn close(&mut self, reason: &str) {
        self.stop();
        self.events.push_back(NetworkEvent::Closed(reason.to_string()));
    }

    fn finish_connecting(&mut self) {
        let Some(receiver) = &self.connecting else {
            // connected, but the host does not answer
            if self.peers.first().is_some_and(|host| host.since.elapsed() > JOIN_TIME) {
                self.close("the host does not answer");
            }
            return;
        };
        let stream = match receiver.try_recv() {
            Ok(stream) => stream,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the connection failed".to_string()),
        };
        self.connecting = None;
        let host = stream.and_then(|stream| {
            let place = stream.peer_addr().map_err(|error| error.to_string())?;
            self.fast = open_fast(0).filter(|socket| socket.connect(place).is_ok());
            Peer::new(stream).map_err(|error| error.to_string())
        });
        match host {
            Ok(mut host) => {
                host.send(&Frame::new(Kind::Hello, 0, HOST, GREETING));
                self.peers.push(host);
            }
            Err(reason) => self.close(&reason),
        }
    }

    fn accept(&mut self) {
        while let Some(Ok((stream, _))) = self.listener.as_ref().map(TcpListener::accept) {
            let guests = self.peers.iter().filter(|peer| peer.id == 0).count();
            if guests < MOST_GUESTS {
                self.peers.extend(Peer::new(stream));
            }
        }
    }

    fn take(&mut self, index: usize, frame: Frame) {
        if self.state == NetworkState::Hosting {
            self.take_as_host(index, frame);
        } else {
            self.take_from_host(frame);
        }
    }

    fn take_as_host(&mut self, index: usize, mut frame: Frame) {
        let sender = self.peers[index].id;
        if sender == 0 {
            if frame.kind == Kind::Hello && frame.data == GREETING {
                self.welcome(index);
            }
            return;
        }
        if !matches!(frame.kind, Kind::Message | Kind::Fast) {
            return;
        }
        // nobody can send in the name of another one
        frame.from = sender;
        if frame.to != HOST {
            self.pass_on(&frame);
        }
        if frame.to == HOST || frame.to == EVERYBODY {
            self.keep(&frame);
        }
    }

    fn welcome(&mut self, index: usize) {
        let free = (HOST + 1..=u8::MAX).find(|id| !self.players.contains(id));
        let free = free.filter(|_| self.players.len() < self.most_players);
        let Some(id) = free else {
            let peer = &mut self.peers[index];
            peer.send(&Frame::new(Kind::Full, HOST, 0, &[]));
            return;
        };
        let token = RandomState::new().hash_one((id, Instant::now()));
        let peer = &mut self.peers[index];
        (peer.id, peer.token) = (id, token);
        let mut data = token.to_le_bytes().to_vec();
        data.extend(&self.players);
        peer.send(&Frame::new(Kind::Welcome, HOST, id, &data));
        for other in self.peers.iter_mut().filter(|peer| peer.id != 0 && peer.id != id) {
            other.send(&Frame::new(Kind::Joined, id, EVERYBODY, &[]));
        }
        self.players.insert(id);
        self.newest.remove(&id);
        self.events.push_back(NetworkEvent::Joined(id));
    }

    fn take_from_host(&mut self, frame: Frame) {
        match frame.kind {
            Kind::Full => self.close("the game is full"),
            Kind::Welcome if self.state == NetworkState::Joining => {
                let Some((token, players)) = frame.data.split_first_chunk::<8>() else { return };
                if let Some(host) = self.peers.first_mut() {
                    (host.id, host.token) = (HOST, u64::from_le_bytes(*token));
                }
                self.state = NetworkState::Joined;
                self.id = frame.to;
                self.players = players.iter().copied().chain([frame.to]).collect();
                self.events.extend(players.iter().copied().map(NetworkEvent::Joined));
            }
            Kind::Joined => {
                self.players.insert(frame.from);
                self.newest.remove(&frame.from);
                self.events.push_back(NetworkEvent::Joined(frame.from));
            }
            Kind::Left => {
                self.players.remove(&frame.from);
                self.events.push_back(NetworkEvent::Left(frame.from));
            }
            Kind::Message | Kind::Fast => self.keep(&frame),
            _ => {}
        }
    }

    /// Puts a message where the scripts find it.
    fn keep(&mut self, frame: &Frame) {
        let bytes = if frame.kind == Kind::Fast {
            let Some((number, text)) = frame.numbered() else { return };
            let newest = self.newest.entry(frame.from).or_insert(number.wrapping_sub(1));
            // the half of all numbers is newer, so it can start at 0 again
            let is_new = number.wrapping_sub(*newest).wrapping_sub(1) < u32::MAX / 2;
            if !is_new || self.events.len() > MOST_EVENTS {
                return;
            }
            *newest = number;
            text
        } else {
            &frame.data
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        self.events.push_back(NetworkEvent::Message { from: frame.from, text });
    }

    /// Sends a message to its receivers. The others only know the host.
    fn pass_on(&mut self, frame: &Frame) {
        let hosts = self.state == NetworkState::Hosting;
        for peer in &mut self.peers {
            let wanted = !hosts || frame.to == EVERYBODY || frame.to == peer.id;
            if peer.id == 0 || peer.id == frame.from || !wanted {
                continue;
            }
            let fits = frame.data.len() < FAST_BYTES;
            let place = if hosts { peer.fast_place } else { None };
            let is_open = peer.hears_fast() && peer.gets_fast && (!hosts || place.is_some());
            if frame.kind == Kind::Fast && fits && is_open {
                send_packet(self.fast.as_ref(), peer.token, place, frame);
            } else {
                peer.send(frame);
            }
        }
    }

    /// Opens the way for fast packets through the router, and keeps it open.
    fn greet_fast(&mut self) {
        if self.fast_hello.is_some_and(|time| time.elapsed() < FAST_HELLO_TIME) {
            return;
        }
        self.fast_hello = Some(Instant::now());
        let Some(host) = self.peers.first() else { return };
        let frame = Frame::new(Kind::Hello, self.id, HOST, &[host.hears_fast().into()]);
        send_packet(self.fast.as_ref(), host.token, None, &frame);
    }

    fn read_fast(&mut self) {
        let mut bytes = [0; 2048];
        for _ in 0..2000 {
            let Some(socket) = &self.fast else { return };
            let (count, place) = match socket.recv_from(&mut bytes) {
                Ok(packet) => packet,
                // Windows tells here that an earlier packet did not arrive
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => continue,
                Err(_) => return,
            };
            let Some((token, body)) = bytes[..count].split_first_chunk::<8>() else { continue };
            let (token, Some(frame)) = (u64::from_le_bytes(*token), Frame::read(body)) else {
                continue;
            };
            let known = |peer: &Peer| peer.id != 0 && peer.token == token;
            let Some(index) = self.peers.iter().position(known) else { continue };
            let peer = &mut self.peers[index];
            peer.heard_fast = Some(Instant::now());
            peer.fast_place = Some(place);
            match frame.kind {
                Kind::Hello => {
                    peer.gets_fast = frame.data.first() == Some(&1);
                    if self.state == NetworkState::Hosting {
                        let answer = Frame::new(Kind::Hello, HOST, peer.id, &[1]);
                        send_packet(self.fast.as_ref(), token, Some(place), &answer);
                    }
                }
                Kind::Fast => self.take(index, frame),
                _ => {}
            }
        }
    }

    fn drop_closed(&mut self) {
        if self.state != NetworkState::Hosting {
            if self.peers.first().is_some_and(Peer::is_closed) {
                self.close("the connection to the host ended");
            }
            return;
        }
        let is_late = |peer: &Peer| peer.id == 0 && peer.since.elapsed() > JOIN_TIME;
        let mut gone = Vec::new();
        self.peers.retain(|peer| {
            let stays = !peer.is_closed() && !is_late(peer);
            if !stays && peer.id != 0 {
                gone.push(peer.id);
            }
            stays
        });
        for id in gone {
            self.players.remove(&id);
            self.events.push_back(NetworkEvent::Left(id));
            for peer in self.peers.iter_mut().filter(|peer| peer.id != 0) {
                peer.send(&Frame::new(Kind::Left, id, EVERYBODY, &[]));
            }
        }
    }
}

/// Windows keeps some ports only from UDP, so with the port 0 it tries until both work.
fn open_both(port: u16) -> std::io::Result<(TcpListener, Option<UdpSocket>)> {
    // held until the end, so the next try gets another port
    let mut wrong = Vec::new();
    loop {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let fast = open_fast(listener.local_addr()?.port());
        if fast.is_some() || port != 0 || wrong.len() > 300 {
            return Ok((listener, fast));
        }
        wrong.push(listener);
    }
}

fn open_fast(port: u16) -> Option<UdpSocket> {
    let socket = UdpSocket::bind(("0.0.0.0", port)).ok()?;
    socket.set_nonblocking(true).ok()?;
    Some(socket)
}

/// A lost packet is no problem, so errors are none too.
fn send_packet(socket: Option<&UdpSocket>, token: u64, place: Option<SocketAddr>, frame: &Frame) {
    let Some(socket) = socket else { return };
    let mut bytes = token.to_le_bytes().to_vec();
    bytes.extend(frame.bytes());
    let _ = match place {
        Some(place) => socket.send_to(&bytes, place),
        None => socket.send(&bytes),
    };
}

fn connect(address: &str, port: u16) -> Result<TcpStream, String> {
    // `1.2.3.4:5000` has its own port
    let found = match address.parse::<SocketAddr>() {
        Ok(place) => vec![place],
        Err(_) => match (address, port).to_socket_addrs() {
            Ok(places) => places.filter(SocketAddr::is_ipv4).collect(),
            Err(_) => return Err(format!("there is no address '{address}'")),
        },
    };
    let stream = found.iter().find_map(|place| TcpStream::connect_timeout(place, JOIN_TIME).ok());
    stream.ok_or_else(|| "nobody hosts a game at this address".to_string())
}

#[cfg(test)]
impl Network {
    pub(super) fn port(&self) -> u16 {
        self.listener.as_ref().unwrap().local_addr().unwrap().port()
    }

    pub(super) fn uses_fast_packets(&self) -> bool {
        self.peers.iter().all(|peer| peer.hears_fast() && peer.gets_fast)
    }
}
