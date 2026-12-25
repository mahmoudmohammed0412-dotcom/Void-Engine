use glam::{IVec3, Vec2, Vec3};

use super::BlockType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockFace {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
}

/// The atlas has 10 tiles on each side.
const TILE: f32 = 0.1;

impl BlockFace {
    pub const ALL: [Self; 6] =
        [Self::Front, Self::Back, Self::Left, Self::Right, Self::Top, Self::Bottom];

    /// Points out of the block, to the neighbour on this side.
    pub fn normal(self) -> IVec3 {
        match self {
            Self::Front => IVec3::Z,
            Self::Back => IVec3::NEG_Z,
            Self::Left => IVec3::NEG_X,
            Self::Right => IVec3::X,
            Self::Top => IVec3::Y,
            Self::Bottom => IVec3::NEG_Y,
        }
    }

    /// The 4 corners around the center of the block, counter-clockwise.
    pub fn vertices(self) -> [Vec3; 4] {
        let normal = self.normal().as_vec3();
        let right = match self {
            Self::Front | Self::Top | Self::Bottom => Vec3::X,
            Self::Back => Vec3::NEG_X,
            Self::Left => Vec3::Z,
            Self::Right => Vec3::NEG_Z,
        };
        let up = normal.cross(right);
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
            .map(|(x, y)| normal * 0.5 + right * x + up * y)
    }

    /// Texture coordinates, in the same order as `vertices`.
    pub fn uvs(self, block: BlockType) -> [Vec2; 4] {
        // the atlas is not flipped: a bigger v is lower in the picture
        let tile = |x: f32, y: f32| {
            [(x, y), (x + 1.0, y), (x + 1.0, y + 1.0), (x, y + 1.0)]
                .map(|(u, v)| Vec2::new(u, v) * TILE)
        };
        match (block, self) {
            (BlockType::Grass, Self::Top) => tile(0.0, 0.0),
            (BlockType::Grass | BlockType::Dirt, Self::Bottom) | (BlockType::Dirt, _) => {
                tile(2.0, 0.0)
            }
            // the grass must be on the upper side
            (BlockType::Grass, _) => [(2.0, 1.0), (1.0, 1.0), (1.0, 0.0), (2.0, 0.0)]
                .map(|(u, v)| Vec2::new(u, v) * TILE),
            (BlockType::Stone, _) => tile(4.0, 0.0),
            (BlockType::Wood, _) => tile(0.0, 1.0),
            (BlockType::Leaves, _) => [(2.0, 2.0), (1.0, 2.0), (1.0, 1.0), (2.0, 1.0)]
                .map(|(u, v)| Vec2::new(u, v) * TILE),
            (BlockType::Air, _) => [Vec2::ZERO; 4],
        }
    }
}
