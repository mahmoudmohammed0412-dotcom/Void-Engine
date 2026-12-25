use glam::IVec3;

use super::{BlockFace, BlockType, BlockWorld, WorldGenerator};
use VOID::render::{ElementBuffer, VertexArray, VertexBuffer, VertexLayout};

const SIZE: usize = Chunk::SIZE as usize;

/// A cube of blocks and its mesh. `init_chunk` and `generate_chunk` use no GL,
/// so they can run on a worker thread. `upload_data` needs the main thread.
pub struct Chunk {
    /// Position in chunks, not in blocks.
    position: IVec3,
    blocks: Box<[BlockType; SIZE * SIZE * SIZE]>,
    vertices: Vec<f32>,
    indices: Vec<u32>,
    buffers: Option<ChunkBuffers>,
}

struct ChunkBuffers {
    vao: VertexArray,
    vbo: VertexBuffer,
    ebo: ElementBuffer,
    index_count: usize,
}

impl Chunk {
    pub const SIZE: i32 = 16;

    pub fn new(position: IVec3) -> Self {
        Self {
            position,
            blocks: Box::new([BlockType::Air; SIZE * SIZE * SIZE]),
            vertices: Vec::new(),
            indices: Vec::new(),
            buffers: None,
        }
    }

    pub fn position(&self) -> IVec3 {
        self.position
    }

    /// The world position of the first block.
    pub fn origin(&self) -> IVec3 {
        self.position * Self::SIZE
    }

    fn index(local: IVec3) -> Option<usize> {
        let in_bounds = local.min_element() >= 0 && local.max_element() < Self::SIZE;
        in_bounds.then(|| local.x as usize + SIZE * (local.y as usize + SIZE * local.z as usize))
    }

    /// None outside of the chunk.
    pub fn get_block(&self, local: IVec3) -> Option<BlockType> {
        Self::index(local).map(|index| self.blocks[index])
    }

    pub fn set_block(&mut self, local: IVec3, block: BlockType) {
        if let Some(index) = Self::index(local) {
            self.blocks[index] = block;
        }
    }

    fn positions() -> impl Iterator<Item = IVec3> {
        (0..Self::SIZE).flat_map(|z| {
            (0..Self::SIZE).flat_map(move |y| (0..Self::SIZE).map(move |x| IVec3::new(x, y, z)))
        })
    }

    pub fn init_chunk(&mut self, generator: &WorldGenerator) {
        for local in Self::positions() {
            self.set_block(local, generator.sample(self.origin() + local));
        }
    }

    /// Grows a tree with its first block at `base`.
    pub fn generate_tree(&mut self, base: IVec3) {
        const TREE_HEIGHT: i32 = 10;
        const LEAF_RADIUS: i32 = 2;

        for y in 0..TREE_HEIGHT {
            self.set_block(base + IVec3::Y * y, BlockType::Wood);
        }
        let top = base + IVec3::Y * (TREE_HEIGHT - 1);
        for x in -LEAF_RADIUS..=LEAF_RADIUS {
            for y in -1..=1 {
                for z in -LEAF_RADIUS..=LEAF_RADIUS {
                    let offset = IVec3::new(x, y, z);
                    if offset.abs().element_sum() <= 3
                        && self.get_block(top + offset) == Some(BlockType::Air)
                    {
                        self.set_block(top + offset, BlockType::Leaves);
                    }
                }
            }
        }
    }

    /// Builds the mesh from the faces that touch air.
    pub fn generate_chunk(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        let mut index_offset = 0;

        for local in Self::positions() {
            let block = self.get_block(local).unwrap_or_default();
            if block == BlockType::Air {
                continue;
            }
            let center = (self.origin() + local).as_vec3();
            for face in BlockFace::ALL {
                let neighbour = self.get_block(local + face.normal()).unwrap_or_default();
                if neighbour != BlockType::Air {
                    continue;
                }
                let normal = face.normal().as_vec3();
                for (vertex, uv) in face.vertices().into_iter().zip(face.uvs(block)) {
                    self.vertices.extend((center + vertex).to_array());
                    self.vertices.extend(uv.to_array());
                    self.vertices.extend(normal.to_array());
                }
                self.indices.extend([0, 1, 2, 2, 3, 0].map(|i| index_offset + i));
                index_offset += 4;
            }
        }
    }

    /// Sends the mesh to the GPU and frees it here.
    pub fn upload_data(&mut self) {
        let vertices = std::mem::take(&mut self.vertices);
        let indices = std::mem::take(&mut self.indices);
        let buffers = self.buffers.get_or_insert_with(|| {
            let vao = VertexArray::default();
            let vbo = VertexBuffer::default();
            // position, texcoords, normals
            vao.add_buffer(&vbo, &VertexLayout::floats(&[3, 2, 3]), 0);
            let ebo = ElementBuffer::default();
            ebo.bind();
            ChunkBuffers { vao, vbo, ebo, index_count: 0 }
        });
        buffers.vao.bind();
        buffers.vbo.add_data(&vertices);
        buffers.ebo.add_data(&indices);
        buffers.vao.unbind();
        buffers.index_count = indices.len();
    }

    pub fn is_uploaded(&self) -> bool {
        self.buffers.is_some()
    }

    pub fn render_chunk(&self) {
        if let Some(buffers) = &self.buffers
            && buffers.index_count > 0
        {
            buffers.vao.draw_elements(buffers.index_count);
        }
    }
}

/// A single chunk is a small world.
impl BlockWorld for Chunk {
    fn block_at(&self, world: IVec3) -> Option<BlockType> {
        self.get_block(world - self.origin())
    }

    fn change_block(&mut self, world: IVec3, block: BlockType) {
        self.set_block(world - self.origin(), block);
        self.generate_chunk();
        self.upload_data();
    }

    fn render(&self) {
        self.render_chunk();
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn hides_the_faces_between_blocks() {
        let mut chunk = Chunk::new(IVec3::new(-1, 0, 2));
        chunk.set_block(IVec3::new(4, 4, 4), BlockType::Stone);
        chunk.generate_chunk();
        assert_eq!(chunk.indices.len(), 6 * 6);
        assert_eq!(chunk.vertices.len(), 6 * 4 * 8);
        let first = Vec3::from_slice(&chunk.vertices);
        assert!((first - Vec3::new(-12.0, 4.0, 36.0)).abs().max_element() <= 0.5);

        chunk.set_block(IVec3::new(5, 4, 4), BlockType::Dirt);
        chunk.generate_chunk();
        assert_eq!(chunk.indices.len(), 10 * 6);
    }

    #[test]
    fn faces_match_the_java_tables() {
        assert_eq!(
            BlockFace::Top.vertices(),
            [
                Vec3::new(-0.5, 0.5, 0.5),
                Vec3::new(0.5, 0.5, 0.5),
                Vec3::new(0.5, 0.5, -0.5),
                Vec3::new(-0.5, 0.5, -0.5)
            ]
        );
        assert_eq!(BlockFace::Left.vertices()[1], Vec3::new(-0.5, -0.5, 0.5));
        assert_eq!(BlockFace::Bottom.vertices()[0], Vec3::new(-0.5, -0.5, -0.5));
        assert_eq!(BlockFace::Back.vertices()[0], Vec3::new(0.5, -0.5, -0.5));
        assert_eq!(BlockFace::Right.vertices()[0], Vec3::new(0.5, -0.5, 0.5));
    }

    #[test]
    fn trees_stay_inside_the_chunk() {
        let mut chunk = Chunk::new(IVec3::ZERO);
        chunk.generate_tree(IVec3::new(0, 10, 0));
        assert_eq!(chunk.get_block(IVec3::new(0, 15, 0)), Some(BlockType::Wood));
        assert_eq!(chunk.get_block(IVec3::new(0, 16, 0)), None);
    }
}
