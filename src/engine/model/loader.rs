use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use glam::{EulerRot, Quat, Vec2, Vec3};

use super::{Model, ModelMaterial, ModelMesh, ModelNode, ModelPart, ModelTexture};
use crate::EngineError;
use crate::geometry::Geometry;

impl Model {
    /// Reads an FBX or OBJ file, in meters with Y up.
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let failed = |reason: String| EngineError::Model { path: path.to_path_buf(), reason };
        let file = path.to_str().ok_or_else(|| failed("the path is not valid text".into()))?;
        let options = ufbx::LoadOpts {
            target_axes: ufbx::CoordinateAxes::right_handed_y_up(),
            target_unit_meters: 1.0,
            space_conversion: ufbx::SpaceConversion::ModifyGeometry,
            geometry_transform_handling: ufbx::GeometryTransformHandling::ModifyGeometry,
            inherit_mode_handling: ufbx::InheritModeHandling::Compensate,
            generate_missing_normals: true,
            normalize_normals: true,
            ignore_animation: true,
            // the .mtl file of an .obj
            load_external_files: true,
            ignore_missing_external_files: true,
            ..Default::default()
        };
        let scene = ufbx::load_file(file, options)
            .map_err(|error| failed(error.description.to_string()))?;

        let mut loader = Loader::new(path);
        loader.materials = scene.materials.iter().map(|m| loader.read_material(m)).collect();
        for node in &scene.root_node.children {
            loader.read_node(node, None);
        }
        if loader.meshes.is_empty() {
            return Err(failed("there is no mesh in this file".into()));
        }
        Ok(Self {
            nodes: loader.nodes,
            meshes: loader.meshes,
            materials: loader.materials,
            embedded: loader.embedded,
        })
    }
}

struct Loader<'a> {
    path: &'a Path,
    nodes: Vec<ModelNode>,
    meshes: Vec<ModelMesh>,
    materials: Vec<ModelMaterial>,
    embedded: BTreeMap<String, Vec<u8>>,
    /// Nodes can share a mesh. The key is the mesh and its material part.
    mesh_indices: HashMap<(u32, usize), usize>,
    mesh_names: HashSet<String>,
}

fn vec3(value: ufbx::Vec3) -> Vec3 {
    Vec3::new(value.x as f32, value.y as f32, value.z as f32)
}

/// Modelling programs save linear colors, the inspector shows sRGB colors.
fn to_srgb(color: Vec3) -> Vec3 {
    color.max(Vec3::ZERO).powf(1.0 / 2.2).min(Vec3::ONE)
}

fn has_mesh(node: &ufbx::Node) -> bool {
    node.mesh.as_ref().is_some_and(|mesh| mesh.num_triangles > 0)
        || node.children.iter().any(|child| has_mesh(child))
}

impl<'a> Loader<'a> {
    fn new(path: &'a Path) -> Self {
        Self {
            path,
            nodes: Vec::new(),
            meshes: Vec::new(),
            materials: Vec::new(),
            embedded: BTreeMap::new(),
            mesh_indices: HashMap::new(),
            mesh_names: HashSet::new(),
        }
    }

    /// Bones, lights and cameras are left out.
    fn read_node(&mut self, node: &ufbx::Node, parent: Option<usize>) {
        if !node.visible || !has_mesh(node) {
            return;
        }
        let transform = &node.local_transform;
        let rotation = &transform.rotation;
        let rotation = Quat::from_xyzw(
            rotation.x as f32,
            rotation.y as f32,
            rotation.z as f32,
            rotation.w as f32,
        );
        let (x, y, z) = rotation.normalize().to_euler(EulerRot::XYZ);
        let index = self.nodes.len();
        let parts = self.read_parts(node);
        self.nodes.push(ModelNode {
            name: node.element.name.to_string(),
            parent,
            position: vec3(transform.translation),
            rotation: Vec3::new(x, y, z).map(f32::to_degrees),
            scale: vec3(transform.scale),
            parts,
        });
        for child in &node.children {
            self.read_node(child, Some(index));
        }
    }

    fn read_parts(&mut self, node: &ufbx::Node) -> Vec<ModelPart> {
        let Some(mesh) = &node.mesh else { return Vec::new() };
        let mut parts = Vec::new();
        for (part_index, part) in mesh.material_parts.iter().enumerate() {
            if part.num_triangles == 0 {
                continue;
            }
            // a node can use other materials than its mesh
            let material = node.materials.get(part_index).or(mesh.materials.get(part_index));
            let key = (mesh.element.typed_id, part_index);
            let index = match self.mesh_indices.get(&key) {
                Some(index) => *index,
                None => {
                    let name = if mesh.element.name.is_empty() {
                        node.element.name.to_string()
                    } else {
                        mesh.element.name.to_string()
                    };
                    let name = self.unique_mesh_name(&name);
                    let geometry = Rc::new(read_geometry(mesh, part));
                    self.meshes.push(ModelMesh { name, geometry });
                    self.mesh_indices.insert(key, self.meshes.len() - 1);
                    self.meshes.len() - 1
                }
            };
            let material = material.map(|material| material.element.typed_id as usize);
            parts.push(ModelPart { mesh: index, material });
        }
        parts
    }

    fn unique_mesh_name(&mut self, name: &str) -> String {
        let name = if name.is_empty() { "Mesh" } else { name };
        let mut unique = name.to_string();
        let mut number = 1;
        while !self.mesh_names.insert(unique.clone()) {
            unique = format!("{name} ({number})");
            number += 1;
        }
        unique
    }

    fn read_material(&mut self, material: &ufbx::Material) -> ModelMaterial {
        let (pbr, fbx) = (&material.pbr, &material.fbx);
        let number = |map: &ufbx::MaterialMap, default: f32| {
            if map.has_value { map.value_vec4.x as f32 } else { default }
        };
        let color = |map: &ufbx::MaterialMap, factor: &ufbx::MaterialMap, default: Vec3| {
            if !map.has_value {
                return default;
            }
            let value = &map.value_vec4;
            Vec3::new(value.x as f32, value.y as f32, value.z as f32) * number(factor, 1.0)
        };
        let base_map = self.read_texture(&pbr.base_color);
        let emission_map = self.read_texture(&pbr.emission_color);
        let roughness = if material.features.roughness_as_glossiness.enabled {
            1.0 - number(&pbr.glossiness, 0.5)
        } else {
            number(&pbr.roughness, 0.5)
        };
        ModelMaterial {
            name: material.element.name.to_string(),
            // a texture replaces the color
            base_color: if base_map.is_some() {
                Vec3::ONE
            } else {
                to_srgb(color(&pbr.base_color, &pbr.base_factor, Vec3::splat(0.8)))
            },
            metallic: number(&pbr.metalness, 0.0).clamp(0.0, 1.0),
            roughness: roughness.clamp(0.0, 1.0),
            emission: if emission_map.is_some() {
                Vec3::ONE
            } else if pbr.emission_color.texture.is_some() {
                // the texture is lost: the whole model must not glow
                Vec3::ZERO
            } else {
                to_srgb(color(&pbr.emission_color, &pbr.emission_factor, Vec3::ZERO))
            },
            cutout: base_map.is_some() && pbr.opacity.texture.is_some(),
            // many programs save the normal map in the bump slot
            normal_map: self
                .read_texture(&pbr.normal_map)
                .or_else(|| self.read_texture(&fbx.normal_map))
                .or_else(|| self.read_texture(&fbx.bump)),
            metallic_map: self.read_texture(&pbr.metalness),
            roughness_map: self.read_texture(&pbr.roughness),
            base_map,
            emission_map,
        }
    }

    fn read_texture(&mut self, map: &ufbx::MaterialMap) -> Option<ModelTexture> {
        let texture = map.texture.as_ref().filter(|_| map.texture_enabled)?;
        // a layered texture shows its first picture
        let texture = texture.file_textures.first().unwrap_or(texture);
        let names = [&texture.filename, &texture.relative_filename, &texture.absolute_filename];
        // the file can come from another system, so split at both slashes
        let short_name = names
            .iter()
            .find_map(|name| name.rsplit(['/', '\\']).next().filter(|name| !name.is_empty()))
            .unwrap_or(&texture.element.name);

        if !texture.content.is_empty() {
            let name = short_name.to_string();
            self.embedded.entry(name.clone()).or_insert_with(|| texture.content.to_vec());
            return Some(ModelTexture::Embedded(name));
        }
        let found = self.find_texture(&texture.filename, &texture.relative_filename, short_name);
        if found.is_none() {
            report!(Warning, "[Model] {}: texture {short_name} not found", self.path.display());
        }
        found.map(ModelTexture::File)
    }

    /// The saved path is often from the computer of the artist, so look around the model too.
    fn find_texture(&self, full: &str, relative: &str, short_name: &str) -> Option<PathBuf> {
        if short_name.is_empty() {
            return None;
        }
        let folder = self.path.parent().unwrap_or(Path::new(""));
        [
            PathBuf::from(full),
            folder.join(relative),
            folder.join(short_name),
            folder.join("textures").join(short_name),
            self.path.with_extension("fbm").join(short_name),
            folder.join("..").join("textures").join(short_name),
        ]
        .into_iter()
        .find(|path| path.is_file())
    }
}

/// The triangles of one material. Equal corners become one vertex.
fn read_geometry(mesh: &ufbx::Mesh, part: &ufbx::MeshPart) -> Geometry {
    let mut geometry = Geometry::default();
    let mut known: HashMap<[u32; 11], u32> = HashMap::new();
    let mut corners = Vec::new();
    for &face in &part.face_indices {
        let count = ufbx::triangulate_face_vec(&mut corners, mesh, mesh.faces[face as usize]);
        for &corner in &corners[..count as usize * 3] {
            let corner = corner as usize;
            let position = vec3(mesh.vertex_position[corner]);
            let normal = vec3(mesh.vertex_normal[corner]);
            let uv = if mesh.vertex_uv.exists {
                let uv = mesh.vertex_uv[corner];
                Vec2::new(uv.x as f32, uv.y as f32)
            } else {
                Vec2::ZERO
            };
            let color = if mesh.vertex_color.exists {
                let color = mesh.vertex_color[corner];
                Vec3::new(color.x as f32, color.y as f32, color.z as f32)
            } else {
                Vec3::ONE
            };
            let mut key = [0; 11];
            let numbers = position
                .to_array()
                .into_iter()
                .chain(normal.to_array())
                .chain(uv.to_array())
                .chain(color.to_array());
            for (slot, number) in key.iter_mut().zip(numbers) {
                *slot = number.to_bits();
            }
            let index = *known.entry(key).or_insert_with(|| {
                geometry.vertex.push(position);
                geometry.normal.push(normal);
                geometry.uv.push(uv);
                geometry.color.push(color);
                geometry.vertex.len() as u32 - 1
            });
            geometry.index.push(index);
        }
    }
    geometry
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, name: &str, text: &str) -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn reads_an_obj_with_its_materials() {
        let folder = std::env::temp_dir().join(format!("engine_obj_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        write(&folder, "wood.png", "only the name matters here");
        write(
            &folder,
            "box.mtl",
            "newmtl Red\nKd 1 0 0\n\nnewmtl Wood\nKd 1 1 1\nmap_Kd C:\\artist\\wood.png\n",
        );
        let path = write(
            &folder,
            "box.obj",
            "mtllib box.mtl\no Box\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\n\
             vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl Red\nf 1/1 2/2 3/3 4/4\n\
             usemtl Wood\nf 1/1 2/2 5/3\n",
        );
        let model = Model::load(&path);
        std::fs::remove_dir_all(&folder).unwrap();
        let model = model.unwrap();

        assert_eq!(model.meshes.len(), 2);
        let square = &model.meshes[0].geometry;
        assert_eq!((square.vertex.len(), square.index.len()), (4, 6));
        assert!(square.normal.iter().all(|normal| normal.abs_diff_eq(Vec3::Z, 1e-5)));

        let node = model.nodes.iter().find(|node| node.parts.len() == 2).unwrap();
        let material = |part: usize| &model.materials[node.parts[part].material.unwrap()];
        assert_eq!(material(0).name, "Red");
        assert_eq!(material(0).base_color, Vec3::X);
        let Some(ModelTexture::File(texture)) = &material(1).base_map else { panic!() };
        assert!(texture.ends_with("wood.png"));
    }

    #[test]
    fn a_broken_file_is_an_error() {
        assert!(Model::load(Path::new("no such file.fbx")).is_err());
    }
}
