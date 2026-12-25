use std::io::{self, Read, Write};

use glam::{IVec3, Vec3};

/// What the client and the server send to each other.
/// On the wire: one byte for the kind, then every number in 4 little-endian bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Packet {
    PlayerPosition { player_id: i32, position: Vec3 },
    AddBlock { position: IVec3, block_id: i32 },
    RemoveBlock { position: IVec3 },
}

const PLAYER_POSITION: u8 = 1;
const ADD_BLOCK: u8 = 2;
const REMOVE_BLOCK: u8 = 3;

impl Packet {
    pub fn write(&self, writer: &mut impl Write) -> io::Result<()> {
        let mut bytes = Vec::with_capacity(17);
        match self {
            Self::PlayerPosition { player_id, position } => {
                bytes.push(PLAYER_POSITION);
                bytes.extend(player_id.to_le_bytes());
                bytes.extend(position.to_array().into_iter().flat_map(f32::to_le_bytes));
            }
            Self::AddBlock { position, block_id } => {
                bytes.push(ADD_BLOCK);
                bytes.extend(position.to_array().into_iter().flat_map(i32::to_le_bytes));
                bytes.extend(block_id.to_le_bytes());
            }
            Self::RemoveBlock { position } => {
                bytes.push(REMOVE_BLOCK);
                bytes.extend(position.to_array().into_iter().flat_map(i32::to_le_bytes));
            }
        }
        // one write, so a packet is never mixed with another one
        writer.write_all(&bytes)
    }

    pub fn read(reader: &mut impl Read) -> io::Result<Self> {
        let [kind] = read_bytes(reader)?;
        match kind {
            PLAYER_POSITION => Ok(Self::PlayerPosition {
                player_id: read_int(reader)?,
                position: Vec3::new(read_float(reader)?, read_float(reader)?, read_float(reader)?),
            }),
            ADD_BLOCK => {
                Ok(Self::AddBlock { position: read_position(reader)?, block_id: read_int(reader)? })
            }
            REMOVE_BLOCK => Ok(Self::RemoveBlock { position: read_position(reader)? }),
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "unknown packet")),
        }
    }
}

fn read_bytes<const N: usize>(reader: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn read_int(reader: &mut impl Read) -> io::Result<i32> {
    read_bytes(reader).map(i32::from_le_bytes)
}

fn read_float(reader: &mut impl Read) -> io::Result<f32> {
    read_bytes(reader).map(f32::from_le_bytes)
}

fn read_position(reader: &mut impl Read) -> io::Result<IVec3> {
    Ok(IVec3::new(read_int(reader)?, read_int(reader)?, read_int(reader)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_survive_the_trip() {
        let packets = [
            Packet::PlayerPosition { player_id: 7, position: Vec3::new(1.5, -2.0, 3.25) },
            Packet::AddBlock { position: IVec3::new(-1, 50, 9), block_id: 3 },
            Packet::RemoveBlock { position: IVec3::new(4, -5, 6) },
        ];
        let mut bytes = Vec::new();
        for packet in packets {
            packet.write(&mut bytes).unwrap();
        }
        let mut reader = bytes.as_slice();
        for packet in packets {
            assert_eq!(Packet::read(&mut reader).unwrap(), packet);
        }
        assert!(reader.is_empty());
        assert!(Packet::read(&mut [99u8].as_slice()).is_err());
    }
}
