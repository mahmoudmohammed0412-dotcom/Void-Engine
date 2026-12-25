use glam::{IVec3, Vec3};

use crate::mincraft::block::{BlockType, BlockWorld, to_block};

const MAX_DISTANCE: f32 = 6.0; // max reach
const STEP: f32 = 0.1; // precision of stepping

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RayHit {
    pub block: IVec3,
    /// The empty block just before the hit, where a new block goes.
    pub place: Option<IVec3>,
}

/// Finds the first solid block in front of `origin`.
pub fn cast_ray(origin: Vec3, direction: Vec3, world: &impl BlockWorld) -> Option<RayHit> {
    let mut place = None;
    let steps = (MAX_DISTANCE / STEP).round() as i32;
    for step in 1..=steps {
        let block = to_block(origin + direction * STEP * step as f32);
        match world.block_at(block) {
            None => {}
            Some(BlockType::Air) => place = Some(block),
            Some(_) => return Some(RayHit { block, place }),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mincraft::block::Chunk;

    #[test]
    fn hits_the_block_that_is_drawn() {
        let mut chunk = Chunk::new(IVec3::ZERO);
        let block = IVec3::new(5, 5, 5);
        chunk.set_block(block, BlockType::Stone);

        // the block is drawn from 4.5 to 5.5
        let hit = cast_ray(Vec3::new(5.4, 8.0, 4.6), Vec3::NEG_Y, &chunk);
        assert_eq!(hit, Some(RayHit { block, place: Some(IVec3::new(5, 6, 5)) }));
        assert_eq!(cast_ray(Vec3::new(5.6, 8.0, 5.0), Vec3::NEG_Y, &chunk), None);
        // too far
        assert_eq!(cast_ray(Vec3::new(5.0, 12.0, 5.0), Vec3::NEG_Y, &chunk), None);
    }
}
