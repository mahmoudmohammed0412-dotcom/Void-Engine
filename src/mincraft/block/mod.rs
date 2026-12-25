mod block_data;
mod block_type;
mod chunk;
mod chunk_manager;
mod world_generator;

use glam::IVec3;

pub use block_data::BlockFace;
pub use block_type::BlockType;
pub use chunk::Chunk;
pub use chunk_manager::ChunkManager;
pub(crate) use chunk_manager::to_block;
pub use world_generator::WorldGenerator;

/// Something made of blocks that a player can look at and change.
/// Every position is in world blocks.
pub trait BlockWorld {
    /// None where nothing is loaded.
    fn block_at(&self, world: IVec3) -> Option<BlockType>;
    fn change_block(&mut self, world: IVec3, block: BlockType);
    fn render(&self);
}
