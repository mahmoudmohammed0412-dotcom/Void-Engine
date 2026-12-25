use std::collections::HashMap;
use std::f32::consts::PI;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::thread::JoinHandle;

use super::{ElementBuffer, VertexArray, VertexBuffer, VertexLayout};
use crate::component::Mesh;
use crate::geometry::{Geometry, IGeo, Primitive, simplify};

/// The full model and three simpler ones for far away.
pub(crate) const LEVELS: usize = 4;
/// Into how many cells the longest side of a model is divided, for each simpler level.
const CELLS: [f32; LEVELS - 1] = [64.0, 24.0, 10.0];
/// Models with fewer triangles are always drawn completely.
const MIN_TRIANGLES: usize = 400;
/// A simpler model must have fewer triangles than this part of the full one.
const MAX_PART: f32 = 0.7;
/// How many simpler models are made at the same time.
const MAX_WORKERS: usize = 4;

/// A mesh on the graphics card.
pub(crate) struct MeshBuffers {
    pub vao: VertexArray,
    _vbo: VertexBuffer,
    _ebo: ElementBuffer,
    pub index_count: usize,
}

impl MeshBuffers {
    fn new(mesh: &Mesh) -> Self {
        let vao = VertexArray::default();
        let vbo = VertexBuffer::new(&mesh.data());
        vao.add_buffer(&vbo, &VertexLayout::floats(&Mesh::LAYOUT), 0);
        let ebo = ElementBuffer::new(mesh.indices());
        vao.unbind();
        Self { vao, _vbo: vbo, _ebo: ebo, index_count: mesh.indices().len() }
    }
}

/// A round shape with fewer sides, and how far its surface is from the full one.
fn simpler_primitive(primitive: Primitive, level: usize) -> Option<(Primitive, f32)> {
    let fewer = |count: u32, least: u32| (count >> level).max(least);
    // the distance between a circle and the middle of a straight side
    let gap = |radius: f32, half_angle: f32| radius * (1.0 - half_angle.cos());
    let (simple, error) = match primitive {
        Primitive::Cube | Primitive::Plane { .. } => return None,
        Primitive::Sphere { radius, segments, rings } => {
            let (segments, rings) = (fewer(segments, 6), fewer(rings, 4));
            let error = gap(radius, PI / segments as f32) + gap(radius, PI / (2 * rings) as f32);
            (Primitive::Sphere { radius, segments, rings }, error)
        }
        Primitive::Capsule { radius, height, segments, rings } => {
            let (segments, rings) = (fewer(segments, 6), fewer(rings, 2));
            let error = gap(radius, PI / segments as f32) + gap(radius, PI / (4 * rings) as f32);
            (Primitive::Capsule { radius, height, segments, rings }, error)
        }
    };
    Some((simple, error))
}

/// How far the surface of each level can be from the full model, before the transform.
/// Infinity when there is no such level.
pub(crate) fn level_errors(mesh: &Mesh) -> [f32; LEVELS] {
    let mut errors = [f32::INFINITY; LEVELS];
    errors[0] = 0.0;
    if mesh.indices().len() / 3 < MIN_TRIANGLES && mesh.primitive().is_none() {
        return errors;
    }
    for (level, error) in errors.iter_mut().enumerate().skip(1) {
        *error = match mesh.primitive() {
            Some(primitive) => {
                simpler_primitive(primitive, level).map_or(f32::INFINITY, |(_, error)| error)
            }
            None => cell_size(mesh, level),
        };
    }
    errors
}

fn cell_size(mesh: &Mesh, level: usize) -> f32 {
    let [low, high] = mesh.bounds();
    (high - low).max_element().max(f32::MIN_POSITIVE) / CELLS[level - 1]
}

enum Level {
    /// Nothing was far enough yet.
    Unused,
    /// Another processor core makes it, so the game does not stop.
    Building(JoinHandle<Geometry>),
    /// None when it is not simpler than the full model.
    Ready(Option<MeshBuffers>),
}

struct Entry {
    geometry: Weak<Geometry>,
    full: MeshBuffers,
    levels: [Level; LEVELS - 1],
}

/// Objects with the same geometry share one copy on the graphics card.
// a Weak keeps the address taken, so another geometry can not get the same key,
// and Rc::make_mut moves a changed geometry to a new address
#[derive(Default)]
pub(crate) struct MeshCache {
    meshes: HashMap<*const Geometry, Entry>,
    /// Each thread holds a copy, so this counts them.
    workers: Arc<()>,
}

fn start_level(mesh: &Mesh, level: usize, workers: &Arc<()>) -> Level {
    if let Some(primitive) = mesh.primitive() {
        let simple = simpler_primitive(primitive, level);
        return finish_level(simple.map(|(simple, _)| simple.build()), mesh.indices().len());
    }
    if Arc::strong_count(workers) > MAX_WORKERS {
        return Level::Unused;
    }
    let worker = workers.clone();
    let (geometry, cell) = (Geometry::clone(mesh.geometry()), cell_size(mesh, level));
    Level::Building(std::thread::spawn(move || {
        let _worker = worker;
        simplify(&geometry, cell)
    }))
}

fn finish_level(simple: Option<Geometry>, full_count: usize) -> Level {
    let is_simpler = |simple: &Geometry| (simple.index.len() as f32) < full_count as f32 * MAX_PART;
    Level::Ready(
        simple.filter(is_simpler).map(|simple| MeshBuffers::new(&Mesh::from_geometry(simple))),
    )
}

impl MeshCache {
    /// Uploads the mesh, or its simpler `level`, the first time.
    pub fn get(&mut self, mesh: &Mesh, level: usize) -> &MeshBuffers {
        let geometry = mesh.geometry();
        let entry = self.meshes.entry(Rc::as_ptr(geometry)).or_insert_with(|| Entry {
            geometry: Rc::downgrade(geometry),
            full: MeshBuffers::new(mesh),
            levels: std::array::from_fn(|_| Level::Unused),
        });
        let Some(state) = level.checked_sub(1).map(|index| &mut entry.levels[index]) else {
            return &entry.full;
        };
        match std::mem::replace(state, Level::Ready(None)) {
            Level::Unused => *state = start_level(mesh, level, &self.workers),
            Level::Building(thread) if thread.is_finished() => {
                // a panic there has no simpler model
                *state = finish_level(thread.join().ok(), entry.full.index_count);
            }
            old => *state = old,
        }
        match state {
            Level::Ready(Some(simple)) => simple,
            _ => &entry.full,
        }
    }

    /// Frees the meshes that no object uses any more.
    pub fn remove_unused(&mut self) {
        self.meshes.retain(|_, entry| entry.geometry.strong_count() > 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simpler_levels_are_less_exact() {
        let sphere = Primitive::Sphere { radius: 0.5, segments: 30, rings: 30 };
        for mesh in [Mesh::from_primitive(sphere), Mesh::from_geometry(sphere.build())] {
            let errors = level_errors(&mesh);
            assert!(errors.is_sorted() && errors[1] > 0.0 && errors[3] < 0.2, "{errors:?}");
        }
        for simple in [Primitive::Cube, Primitive::Plane { size: 1.0, segments: 50 }] {
            assert_eq!(level_errors(&Mesh::from_primitive(simple))[1], f32::INFINITY);
        }
    }
}
