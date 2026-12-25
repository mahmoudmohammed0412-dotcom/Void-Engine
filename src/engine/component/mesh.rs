use std::cell::RefCell;
use std::rc::{Rc, Weak};

use glam::{Vec2, Vec3};

use super::Component;
use crate::geometry::{Geometry, IGeo, Primitive};
use crate::model::ModelMesh;

/// Where a mesh comes from, so a scene can be saved without its vertices.
#[derive(Clone, Debug, PartialEq)]
pub enum MeshSource {
    /// Made by code.
    Custom,
    Primitive(Primitive),
    /// `path` is inside the assets folder, `mesh` is a name in that file.
    Model {
        path: String,
        mesh: String,
    },
}

thread_local! {
    /// The built-in shapes that are in use, so the same ones share their geometry.
    static PRIMITIVES: RefCell<Vec<(Primitive, Weak<Geometry>)>> = RefCell::default();
}

/// The shape of an object. The RenderSystem uploads it to the GPU.
#[derive(Clone)]
pub struct Mesh {
    /// Shared by the copies of a mesh.
    geometry: Rc<Geometry>,
    source: MeshSource,
    bounds: [Vec3; 2],
}

impl Component for Mesh {}

impl Mesh {
    /// Position, uv, color, normal.
    pub const LAYOUT: [i32; 4] = [3, 2, 3, 3];

    pub fn new(shape: &impl IGeo) -> Self {
        Self::from_geometry(shape.build())
    }

    pub fn from_primitive(primitive: Primitive) -> Self {
        let known = PRIMITIVES.with_borrow(|known| {
            known.iter().find(|(other, _)| *other == primitive).and_then(|(_, g)| g.upgrade())
        });
        if let Some(geometry) = known {
            return Self {
                source: MeshSource::Primitive(primitive),
                ..Self::from_shared(geometry)
            };
        }
        let mesh = Self { source: MeshSource::Primitive(primitive), ..Self::new(&primitive) };
        PRIMITIVES.with_borrow_mut(|known| {
            known.retain(|(_, geometry)| geometry.strong_count() > 0);
            known.push((primitive, Rc::downgrade(&mesh.geometry)));
        });
        mesh
    }

    pub fn from_model(path: &str, mesh: &ModelMesh) -> Self {
        let source = MeshSource::Model { path: path.to_string(), mesh: mesh.name.clone() };
        Self { source, ..Self::from_shared(mesh.geometry.clone()) }
    }

    pub fn source(&self) -> &MeshSource {
        &self.source
    }

    /// The built-in shape this mesh was made from.
    pub fn primitive(&self) -> Option<Primitive> {
        match self.source {
            MeshSource::Primitive(primitive) => Some(primitive),
            _ => None,
        }
    }

    /// Missing uvs, colors and normals get a default value.
    pub fn from_geometry(geometry: Geometry) -> Self {
        Self::from_shared(Rc::new(geometry))
    }

    pub fn from_shared(mut geometry: Rc<Geometry>) -> Self {
        let count = geometry.vertex.len();
        if geometry.uv.len() != count || geometry.color.len() != count {
            let geometry = Rc::make_mut(&mut geometry);
            geometry.uv.resize(count, Vec2::ZERO);
            geometry.color.resize(count, Vec3::ONE);
        }
        let bounds = find_bounds(&geometry);
        let mut mesh = Self { geometry, source: MeshSource::Custom, bounds };
        if mesh.geometry.normal.len() != count {
            mesh.recalculate_normals();
        }
        mesh
    }

    pub fn recalculate_normals(&mut self) {
        let geometry = Rc::make_mut(&mut self.geometry);
        geometry.normal = vec![Vec3::ZERO; geometry.vertex.len()];
        for triangle in geometry.index.as_chunks::<3>().0 {
            let [i0, i1, i2] = triangle.map(|index| index as usize);
            let edge1 = geometry.vertex[i1] - geometry.vertex[i0];
            let edge2 = geometry.vertex[i2] - geometry.vertex[i0];
            let normal = edge1.cross(edge2).normalize_or_zero();
            for index in [i0, i1, i2] {
                geometry.normal[index] += normal;
            }
        }
        for normal in &mut geometry.normal {
            *normal = normal.normalize_or_zero();
        }
    }

    pub fn geometry(&self) -> &Rc<Geometry> {
        &self.geometry
    }

    /// Replaces the shape. The mesh no longer belongs to a primitive or a model.
    pub fn set_geometry(&mut self, geometry: Geometry) {
        *self = Self::from_geometry(geometry);
    }

    /// The lowest and the highest corner, before the transform.
    pub fn bounds(&self) -> [Vec3; 2] {
        self.bounds
    }

    pub fn data(&self) -> Vec<f32> {
        let geometry = &self.geometry;
        let mut data = Vec::with_capacity(geometry.vertex.len() * 11);
        for (i, vertex) in geometry.vertex.iter().enumerate() {
            data.extend(vertex.to_array());
            data.extend(geometry.uv[i].to_array());
            data.extend(geometry.color[i].to_array());
            data.extend(geometry.normal[i].to_array());
        }
        data
    }

    pub fn indices(&self) -> &[u32] {
        &self.geometry.index
    }
}

fn find_bounds(geometry: &Geometry) -> [Vec3; 2] {
    let vertex = geometry.vertex.iter().copied();
    [vertex.clone().reduce(Vec3::min), vertex.reduce(Vec3::max)].map(Option::unwrap_or_default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_what_is_missing() {
        let mesh = Mesh::from_geometry(Geometry {
            vertex: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            index: vec![0, 1, 2],
            ..Default::default()
        });
        assert_eq!(mesh.geometry.normal, vec![Vec3::Z; 3]);
        assert_eq!(mesh.data().len(), 3 * Mesh::LAYOUT.iter().sum::<i32>() as usize);
    }

    #[test]
    fn the_same_primitives_share_their_geometry() {
        let sphere = |radius| Primitive::Sphere { radius, segments: 8, rings: 8 };
        let [a, mut b, c] = [1.0, 1.0, 2.0].map(|radius| Mesh::from_primitive(sphere(radius)));
        assert!(Rc::ptr_eq(&a.geometry, &b.geometry) && !Rc::ptr_eq(&a.geometry, &c.geometry));
        // a change is only for one of them
        b.recalculate_normals();
        assert!(!Rc::ptr_eq(&a.geometry, &b.geometry));
    }
}
