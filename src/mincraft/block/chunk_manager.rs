use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use glam::{IVec3, Vec3};

use super::{BlockType, BlockWorld, Chunk, WorldGenerator};

const WORKER_COUNT: usize = 4;
/// Radius around the player, in chunks.
const RENDER_DISTANCE: i32 = 4;
const DISTANCE_UP: i32 = 2;
const DISTANCE_DOWN: i32 = 8;

/// Loads the chunks around the player on worker threads.
pub struct ChunkManager {
    /// None while a worker is building the chunk.
    chunks: HashMap<IVec3, Option<Chunk>>,
    /// Changes to chunks that are not loaded yet.
    pending_blocks: HashMap<IVec3, Vec<(IVec3, BlockType)>>,
    jobs: Option<Sender<IVec3>>,
    ready_chunks: Receiver<Chunk>,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl Default for ChunkManager {
    fn default() -> Self {
        Self::new(WorldGenerator)
    }
}

impl ChunkManager {
    pub fn new(generator: WorldGenerator) -> Self {
        let (jobs, job_receiver) = channel();
        let (ready_sender, ready_chunks) = channel();
        let job_receiver = Arc::new(Mutex::new(job_receiver));
        let stop = Arc::new(AtomicBool::new(false));

        let workers = (0..WORKER_COUNT)
            .map(|_| {
                let (jobs, ready) = (job_receiver.clone(), ready_sender.clone());
                let stop = stop.clone();
                std::thread::spawn(move || build_chunks(generator, &jobs, &ready, &stop))
            })
            .collect();
        Self {
            chunks: HashMap::new(),
            pending_blocks: HashMap::new(),
            jobs: Some(jobs),
            ready_chunks,
            stop,
            workers,
        }
    }

    /// Asks the workers for the missing chunks around the player.
    pub fn update(&mut self, player: Vec3) {
        let Some(jobs) = &self.jobs else { return };
        let center = to_chunk(to_block(player));
        for x in -RENDER_DISTANCE..=RENDER_DISTANCE {
            for y in -DISTANCE_DOWN..=DISTANCE_UP {
                for z in -RENDER_DISTANCE..=RENDER_DISTANCE {
                    let position = center + IVec3::new(x, y, z);
                    self.chunks.entry(position).or_insert_with(|| {
                        // fails only when every worker has stopped
                        let _ = jobs.send(position);
                        None
                    });
                }
            }
        }
    }

    pub fn upload_ready_chunks(&mut self) {
        while let Ok(mut chunk) = self.ready_chunks.try_recv() {
            let position = chunk.position();
            if let Some(blocks) = self.pending_blocks.remove(&position) {
                for (local, block) in blocks {
                    chunk.set_block(local, block);
                }
                chunk.generate_chunk();
            }
            chunk.upload_data();
            self.chunks.insert(position, Some(chunk));
        }
    }

    /// None when the chunk is not loaded.
    pub fn get_chunk(&self, position: IVec3) -> Option<&Chunk> {
        self.chunks.get(&position)?.as_ref()
    }

    pub fn loaded_count(&self) -> usize {
        self.chunks.values().flatten().count()
    }
}

/// Blocks are centered on whole numbers, so they go from -0.5 to 0.5.
pub(crate) fn to_block(position: Vec3) -> IVec3 {
    (position + 0.5).floor().as_ivec3()
}

fn to_chunk(world: IVec3) -> IVec3 {
    world.div_euclid(IVec3::splat(Chunk::SIZE))
}

fn build_chunks(
    generator: WorldGenerator,
    jobs: &Mutex<Receiver<IVec3>>,
    ready: &Sender<Chunk>,
    stop: &AtomicBool,
) {
    loop {
        // the lock is released before the chunk is built
        let job = match jobs.lock() {
            Ok(jobs) => jobs.recv(),
            Err(_) => return,
        };
        let Ok(position) = job else { return };
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let mut chunk = Chunk::new(position);
        chunk.init_chunk(&generator);
        chunk.generate_chunk();
        if ready.send(chunk).is_err() {
            return;
        }
    }
}

impl BlockWorld for ChunkManager {
    fn block_at(&self, world: IVec3) -> Option<BlockType> {
        self.get_chunk(to_chunk(world))?.block_at(world)
    }

    fn change_block(&mut self, world: IVec3, block: BlockType) {
        let position = to_chunk(world);
        match self.chunks.get_mut(&position) {
            Some(Some(chunk)) => chunk.change_block(world, block),
            _ => {
                let local = world - position * Chunk::SIZE;
                self.pending_blocks.entry(position).or_default().push((local, block));
            }
        }
    }

    fn render(&self) {
        for chunk in self.chunks.values().flatten() {
            chunk.render_chunk();
        }
    }
}

impl Drop for ChunkManager {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.jobs = None; // wakes up the waiting workers
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn negative_positions_use_the_right_chunk() {
        assert_eq!(to_chunk(IVec3::new(-1, 0, 16)), IVec3::new(-1, 0, 1));
        assert_eq!(to_chunk(IVec3::new(-16, -17, 15)), IVec3::new(-1, -2, 0));
        assert_eq!(to_block(Vec3::new(0.4, -0.4, 0.6)), IVec3::new(0, 0, 1));
    }

    #[test]
    fn workers_build_every_chunk_and_stop() {
        let mut manager = ChunkManager::default();
        manager.update(Vec3::new(0.0, 50.0, 0.0));
        let expected = manager.chunks.len();
        assert_eq!(expected, 9 * 11 * 9);
        for _ in 0..expected {
            let chunk = manager.ready_chunks.recv_timeout(Duration::from_secs(20)).unwrap();
            assert!(manager.chunks.contains_key(&chunk.position()));
        }
        // the same place asks for nothing new
        manager.update(Vec3::new(1.0, 50.0, 1.0));
        assert_eq!(manager.chunks.len(), expected);
    }
}
