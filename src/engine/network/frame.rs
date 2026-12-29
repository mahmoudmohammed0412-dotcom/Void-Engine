//! What goes through the wire: one byte for the kind, the sender, the receiver, then the data.
//! TCP puts the length in front of it.

/// The first bytes of a player that joins. Another version of the engine has other ones.
pub const GREETING: &[u8] = b"VOID NETWORK 1";
/// The largest message. A wrong length must not take all the memory.
pub const MOST_BYTES: usize = 64 * 1024;
/// The receiver of a message for everybody.
pub const EVERYBODY: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hello = 1,
    Welcome,
    Full,
    Joined,
    Left,
    Message,
    Ping,
    /// Can get lost and has a number, so an old one never replaces a new one.
    Fast,
}

impl Kind {
    const ALL: [Self; 8] = [
        Self::Hello,
        Self::Welcome,
        Self::Full,
        Self::Joined,
        Self::Left,
        Self::Message,
        Self::Ping,
        Self::Fast,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: Kind,
    pub from: u8,
    pub to: u8,
    pub data: Vec<u8>,
}

impl Frame {
    pub fn new(kind: Kind, from: u8, to: u8, data: &[u8]) -> Self {
        Self { kind, from, to, data: data.to_vec() }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = vec![self.kind as u8, self.from, self.to];
        bytes.extend(&self.data);
        bytes
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        let [kind, from, to, data @ ..] = bytes else { return None };
        let kind = Kind::ALL.into_iter().find(|other| *other as u8 == *kind)?;
        Some(Self { kind, from: *from, to: *to, data: data.to_vec() })
    }

    /// The number of a fast message and its text.
    pub fn numbered(&self) -> Option<(u32, &[u8])> {
        let (number, text) = self.data.split_first_chunk::<4>()?;
        Some((u32::from_le_bytes(*number), text))
    }
}
