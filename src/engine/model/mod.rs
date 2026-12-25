//! 3D models from FBX and OBJ files.

mod loader;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use glam::Vec3;

use crate::geometry::Geometry;

pub const EXTENSIONS: [&str; 2] = ["fbx", "obj"];

/// What was read from one file.
pub struct Model {
    /// A parent is always before its children.
    pub nodes: Vec<ModelNode>,
    pub meshes: Vec<ModelMesh>,
    pub materials: Vec<ModelMaterial>,
    /// The pictures saved inside the file, still as png, jpg...
    pub embedded: BTreeMap<String, Vec<u8>>,
}

pub struct ModelNode {
    pub name: String,
    pub parent: Option<usize>,
    pub position: Vec3,
    /// Degrees, like Transform.
    pub rotation: Vec3,
    pub scale: Vec3,
    pub parts: Vec<ModelPart>,
}

/// A mesh with several materials has one part for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelPart {
    pub mesh: usize,
    pub material: Option<usize>,
}

pub struct ModelMesh {
    /// Unique in its model.
    pub name: String,
    pub geometry: Rc<Geometry>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModelTexture {
    File(PathBuf),
    /// A key of `Model::embedded`.
    Embedded(String),
}

#[derive(Clone, Debug)]
pub struct ModelMaterial {
    pub name: String,
    pub base_color: Vec3,
    pub metallic: f32,
    pub roughness: f32,
    pub emission: Vec3,
    /// The base texture has holes, such as leaves.
    pub cutout: bool,
    pub base_map: Option<ModelTexture>,
    pub normal_map: Option<ModelTexture>,
    pub metallic_map: Option<ModelTexture>,
    pub roughness_map: Option<ModelTexture>,
    pub emission_map: Option<ModelTexture>,
}

impl ModelMaterial {
    pub fn textures(&self) -> impl Iterator<Item = &ModelTexture> {
        [
            &self.base_map,
            &self.normal_map,
            &self.metallic_map,
            &self.roughness_map,
            &self.emission_map,
        ]
        .into_iter()
        .flatten()
    }
}
