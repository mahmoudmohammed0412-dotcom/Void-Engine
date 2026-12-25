use glam::IVec3;

use super::BlockType;

/// Hills made of sine waves.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorldGenerator;

impl WorldGenerator {
    pub fn sample(&self, world: IVec3) -> BlockType {
        let height =
            20.0 * (world.x as f64 * 0.05).sin() + 20.0 * (world.z as f64 * 0.05).cos() + 40.0;
        let top_y = height.floor() as i32;
        match world.y {
            y if y > top_y => BlockType::Air,
            y if y == top_y => BlockType::Grass,
            y if y >= top_y - 4 => BlockType::Dirt,
            _ => BlockType::Stone,
        }
    }
}
