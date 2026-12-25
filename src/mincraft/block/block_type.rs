#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum BlockType {
    #[default]
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Wood = 4,
    Leaves = 5,
}

impl BlockType {
    pub const ALL: [Self; 6] =
        [Self::Air, Self::Grass, Self::Dirt, Self::Stone, Self::Wood, Self::Leaves];

    /// None for an id that does not exist, it may come from the network.
    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|block| *block as i32 == id)
    }
}
