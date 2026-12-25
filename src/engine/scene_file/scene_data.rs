use std::any::TypeId;
use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use glam::{Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ComponentOrder, SceneView};
use crate::assets::{AssetLibrary, SCENE_EXTENSION, SCENE_FOLDER, moved_key};
use crate::camera::{CameraOutput, ECamera, Projection, ViewCamera};
use crate::component::{
    Component, ComponentRegistry, Material, Mesh, MeshRender, MeshSource, Parent, Transform,
};
use crate::ecs::{Background, EngineObject, Scene};
use crate::geometry::{Geometry, Primitive};
use crate::lamp::Lamp;
use crate::light::Light;
use crate::physics::{Collider, Rigidbody};
use crate::reflect::FieldValue;
use crate::render::Effects;
use crate::scripting::{FileScript, FileScripts};
use crate::shader::UniformValue;
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiButton, UiImage, UiText};
use crate::view::Portal;
use crate::{EngineContext, EngineError};

/// 2 added physics, 3 has a view of the editor next to the camera of the game, 4 added UI,
/// 5 has scripts that point to objects, 6 chooses the projection, the background and the light,
/// 7 added sprites, 8 added scripts in Lua, 9 added shadows,
/// 10 added the effects, 11 added lamps, 12 added layers, more cameras and portals.
const VERSION: u32 = 12;

/// `level2` is the short name of `Scenes/level2.scene`.
pub fn short_scene_name(key: &str) -> Option<&str> {
    let name = key.strip_prefix(SCENE_FOLDER)?.strip_prefix('/')?;
    name.strip_suffix(SCENE_EXTENSION)?.strip_suffix('.')
}

/// Changes all texts that name the file. True when there was one.
fn move_keys(value: &mut Value, from: &str, to: &str) -> bool {
    match value {
        Value::String(text) => {
            let Some(moved) = moved_key(text, from, to) else { return false };
            *text = moved;
            true
        }
        // every one, so no `any`
        Value::Array(values) => {
            values.iter_mut().fold(false, |found, value| move_keys(value, from, to) | found)
        }
        Value::Object(fields) => fields.iter_mut().fold(false, |found, (name, value)| {
            // a button can open a scene by its short name
            if let Value::String(text) = &*value
                && name == "LoadScene"
                && short_scene_name(from) == Some(text)
            {
                *value = short_scene_name(to).unwrap_or(to).into();
                return true;
            }
            move_keys(value, from, to) | found
        }),
        _ => false,
    }
}

/// A copy of the objects, the light and the camera of a scene.
/// Save, undo, Play and duplicate all use it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneData {
    /// None in the files of version 2 and before.
    #[serde(default)]
    camera: Option<CameraData>,
    light: LightData,
    #[serde(default)]
    background: Background,
    /// None in the files of version 9 and before.
    #[serde(default)]
    effects: Option<Effects>,
    /// A parent is always before its children. The undo steps share the ones that are the same.
    objects: Vec<Rc<ObjectData>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LightData {
    position: Vec3,
    rotation: Vec3,
    scale: Vec3,
    color: Vec3,
    intensity: f32,
    #[serde(default = "enabled")]
    enabled: bool,
    #[serde(default = "shadow_strength")]
    shadow_strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParentData {
    None,
    Light,
    /// The place of the parent in the list.
    Object(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectData {
    pub name: String,
    pub active: bool,
    #[serde(default)]
    pub layer: u8,
    pub parent: ParentData,
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
    pub mesh: Option<MeshData>,
    /// Some(false) is a MeshRender that is switched off.
    pub render: Option<bool>,
    #[serde(default = "enabled")]
    pub cast_shadows: bool,
    pub material: Option<MaterialData>,
    #[serde(default)]
    pub sprite: Option<Saved<SpriteRender>>,
    #[serde(default)]
    pub lamp: Option<Saved<Lamp>>,
    #[serde(default)]
    pub camera: Option<Saved<ViewCamera>>,
    #[serde(default)]
    pub portal: Option<Saved<Portal>>,
    pub scripts: Vec<ScriptData>,
    /// The name is the key of the file. There are only the fields that were changed.
    #[serde(default)]
    pub lua: Vec<ScriptData>,
    #[serde(default)]
    pub rigidbody: Option<Saved<Rigidbody>>,
    #[serde(default)]
    pub collider: Option<Saved<Collider>>,
    #[serde(default)]
    pub ui: UiData,
    /// Of the components in the Inspector. Empty is the normal order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
}

impl ObjectData {
    /// Takes away everything except the component with this name. False when it is not there.
    pub(super) fn keep_component(&mut self, name: &str) -> bool {
        let is = |other: &str| name == other;
        if !is("Mesh") {
            self.mesh = None;
        }
        if !is("MeshRender") {
            self.render = None;
        }
        if !is("Material") {
            self.material = None;
        }
        if !is("SpriteRender") {
            self.sprite = None;
        }
        if !is("Lamp") {
            self.lamp = None;
        }
        if !is("ViewCamera") {
            self.camera = None;
        }
        if !is("Portal") {
            self.portal = None;
        }
        if !is("Rigidbody") {
            self.rigidbody = None;
        }
        if !is("Collider") {
            self.collider = None;
        }
        if !is("RectTransform") {
            self.ui.rect = None;
        }
        if !is("UiImage") {
            self.ui.image = None;
        }
        if !is("UiText") {
            self.ui.text = None;
        }
        if !is("UiButton") {
            self.ui.button = None;
        }
        self.scripts.retain(|script| is(&script.name));
        self.lua.retain(|script| is(&script.name));
        self.order.clear();
        is("Transform")
            || self.mesh.is_some()
            || self.render.is_some()
            || self.material.is_some()
            || self.sprite.is_some()
            || self.lamp.is_some()
            || self.camera.is_some()
            || self.portal.is_some()
            || self.rigidbody.is_some()
            || self.collider.is_some()
            || self.ui != UiData::default()
            || !self.scripts.is_empty()
            || !self.lua.is_empty()
    }
}

/// The components that show on the screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiData {
    pub rect: Option<Saved<RectTransform>>,
    pub image: Option<Saved<UiImage>>,
    pub text: Option<Saved<UiText>>,
    pub button: Option<Saved<UiButton>>,
}

/// A component that is saved as it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved<T> {
    pub active: bool,
    pub value: T,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MeshData {
    Custom(Rc<Geometry>),
    Primitive(Primitive),
    Model { path: String, mesh: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialData {
    pub shader: String,
    pub uniforms: BTreeMap<String, UniformData>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum UniformData {
    Float(f32),
    Int(i32),
    Bool(bool),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
    /// None is the plain white texture.
    Texture(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScriptData {
    pub name: String,
    pub active: bool,
    pub fields: BTreeMap<String, FieldData>,
}

/// The Rust scripts of an object that are not compiled, for example because one has an error.
/// Their values stay in the scene until the scripts are back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MissingScripts {
    pub scripts: Vec<ScriptData>,
}

impl Component for MissingScripts {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FieldData {
    Int(i32),
    Float(f32),
    Bool(bool),
    Vec3(Vec3),
    Text(String),
    /// The place of the object in the list.
    Object(Option<usize>),
    /// An object that is not in the list, when only a part of the scene is copied.
    #[serde(skip)]
    Outside(EngineObject),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct CameraData {
    position: Vec3,
    rotation: Vec3,
    #[serde(default)]
    projection: Projection,
    #[serde(default = "default_size")]
    size: f32,
    fov: f32,
    speed: f32,
    sensitivity: f32,
    #[serde(default = "enabled")]
    enabled: bool,
    #[serde(default)]
    output: CameraOutput,
    #[serde(default = "enabled")]
    shown: bool,
}

fn enabled() -> bool {
    true
}

fn shadow_strength() -> f32 {
    Light::SHADOW_STRENGTH
}

fn default_size() -> f32 {
    ECamera::DEFAULT_SIZE
}

impl CameraData {
    fn capture(camera: &ECamera) -> Self {
        Self {
            position: camera.transform.position,
            rotation: camera.transform.rotation,
            projection: camera.projection,
            size: camera.size,
            fov: camera.fov(),
            speed: camera.speed,
            sensitivity: camera.sensitivity,
            enabled: camera.enabled,
            output: camera.output,
            shown: camera.shown,
        }
    }

    fn apply(&self, camera: &mut ECamera) {
        camera.transform.position = self.position;
        camera.transform.rotation = self.rotation;
        camera.projection = self.projection;
        camera.size = self.size;
        camera.set_fov(self.fov);
        camera.speed = self.speed;
        camera.sensitivity = self.sensitivity;
        camera.enabled = self.enabled;
        camera.output = self.output;
        camera.shown = self.shown;
    }
}

#[derive(Serialize, Deserialize)]
struct SceneFile {
    version: u32,
    /// Version 2 and before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera: Option<CameraData>,
    #[serde(default)]
    view: Option<SceneView>,
    scene: SceneData,
}

/// What is needed to build objects again.
pub struct Builder<'a> {
    pub engine: &'a EngineContext,
    pub registry: &'a ComponentRegistry,
    pub assets: &'a mut AssetLibrary,
}

// from the scene

fn capture_mesh(mesh: &Mesh) -> MeshData {
    match mesh.source() {
        MeshSource::Custom => MeshData::Custom(mesh.geometry().clone()),
        MeshSource::Primitive(primitive) => MeshData::Primitive(*primitive),
        MeshSource::Model { path, mesh } => {
            MeshData::Model { path: path.clone(), mesh: mesh.clone() }
        }
    }
}

fn capture_material(material: &Material, assets: &mut AssetLibrary) -> MaterialData {
    let mut uniforms = BTreeMap::new();
    for (name, value) in material.properties() {
        let value = match value {
            Some(UniformValue::Float(value)) => UniformData::Float(*value),
            Some(UniformValue::Int(value)) => UniformData::Int(*value),
            Some(UniformValue::Bool(value)) => UniformData::Bool(*value),
            Some(UniformValue::Vec2(value)) => UniformData::Vec2(*value),
            Some(UniformValue::Vec3(value)) => UniformData::Vec3(*value),
            Some(UniformValue::Vec4(value)) => UniformData::Vec4(*value),
            Some(UniformValue::Texture(texture)) => {
                let key = (!assets.is_white(texture)).then(|| assets.adopt(texture));
                UniformData::Texture(key)
            }
            // the engine fills these
            Some(UniformValue::Mat4(_) | UniformValue::Cubemap(_)) | None => continue,
        };
        uniforms.insert(name.to_string(), value);
    }
    MaterialData { shader: material.shader().name().to_string(), uniforms }
}

fn capture_component<T: Component + Clone>(
    scene: &Scene,
    object: EngineObject,
) -> Option<Saved<T>> {
    let value = scene.get_component::<T>(object)?.clone();
    Some(Saved { active: scene.is_component_active(object, TypeId::of::<T>()), value })
}

fn add_saved<T: Component + Clone>(
    scene: &mut Scene,
    object: EngineObject,
    data: &Option<Saved<T>>,
) {
    let Some(data) = data else { return };
    scene.add_component(object, data.value.clone());
    scene.set_component_active::<T>(object, data.active);
}

fn capture_field(scene: &Scene, value: FieldValue) -> FieldData {
    match value {
        FieldValue::Int(value) => FieldData::Int(value),
        FieldValue::Float(value) => FieldData::Float(value),
        FieldValue::Bool(value) => FieldData::Bool(value),
        FieldValue::Vec3(value) => FieldData::Vec3(value),
        FieldValue::Text(value) => FieldData::Text(value),
        // `link_objects` finds its place when the list is complete
        FieldValue::Object(object) => match object.filter(|object| scene.contains(*object)) {
            Some(object) => FieldData::Outside(object),
            None => FieldData::Object(None),
        },
    }
}

/// Ids are new after each load, so the scripts point to places in the list.
fn link_objects(objects: &mut [ObjectData], ids: &[EngineObject]) {
    let places: HashMap<_, _> = ids.iter().enumerate().map(|(place, id)| (*id, place)).collect();
    let scripts =
        objects.iter_mut().flat_map(|object| object.scripts.iter_mut().chain(&mut object.lua));
    for field in scripts.flat_map(|script| script.fields.values_mut()) {
        if let FieldData::Outside(object) = field
            && let Some(place) = places.get(object)
        {
            *field = FieldData::Object(Some(*place));
        }
    }
}

fn capture_scripts(
    scene: &mut Scene,
    registry: &ComponentRegistry,
    object: EngineObject,
) -> Vec<ScriptData> {
    let mut scripts = Vec::new();
    for type_id in scene.component_types(object) {
        let Some(script) = registry.find(type_id) else { continue };
        let component = scene.component_dyn_mut(object, type_id);
        let fields = component.and_then(|script| script.as_reflect()).map(|script| script.fields());
        scripts.push(ScriptData {
            name: script.name.clone(),
            active: scene.is_component_active(object, type_id),
            fields: fields
                .unwrap_or_default()
                .into_iter()
                .map(|field| (field.name.to_string(), capture_field(scene, field.value)))
                .collect(),
        });
    }
    if let Some(missing) = scene.get_component::<MissingScripts>(object) {
        scripts.extend(missing.scripts.iter().cloned());
    }
    for field in scripts.iter_mut().flat_map(|script| script.fields.values_mut()) {
        if matches!(field, FieldData::Outside(object) if !scene.contains(*object)) {
            *field = FieldData::Object(None);
        }
    }
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    scripts
}

fn capture_lua(scene: &Scene, object: EngineObject) -> Vec<ScriptData> {
    let Some(scripts) = scene.get_component::<FileScripts>(object) else { return Vec::new() };
    let capture = |script: &FileScript| ScriptData {
        name: script.file.clone(),
        active: script.active,
        fields: script
            .fields
            .iter()
            .map(|(name, value)| (name.clone(), capture_field(scene, value.clone())))
            .collect(),
    };
    scripts.scripts.iter().map(capture).collect()
}

/// Adds an object and everything below it to the list.
/// Without its children. A script still knows the other objects by their ids.
pub(super) fn capture_alone(
    scene: &mut Scene,
    registry: &ComponentRegistry,
    assets: &mut AssetLibrary,
    object: EngineObject,
) -> ObjectData {
    let scripts = capture_scripts(scene, registry, object);
    let render = scene.get_component::<MeshRender>(object).cloned();
    let render_active = scene.is_component_active(object, TypeId::of::<MeshRender>());
    let &Transform { position, rotation, scale, .. } = scene.transform(object);
    let order = scene.get_component::<ComponentOrder>(object);
    let order = order.map(|order| order.names.clone()).unwrap_or_default();
    ObjectData {
        name: scene.name(object).to_string(),
        active: scene.is_active(object),
        layer: scene.layer(object),
        parent: ParentData::None,
        position,
        rotation,
        scale,
        mesh: scene.get_component::<Mesh>(object).map(capture_mesh),
        cast_shadows: render.as_ref().is_none_or(|render| render.cast_shadows),
        render: render.map(|_| render_active),
        material: scene
            .get_component::<Material>(object)
            .map(|material| capture_material(material, assets)),
        sprite: capture_component(scene, object),
        lamp: capture_component(scene, object),
        camera: capture_component(scene, object),
        portal: capture_component(scene, object),
        scripts,
        lua: capture_lua(scene, object),
        rigidbody: capture_component(scene, object),
        collider: capture_component(scene, object),
        ui: UiData {
            rect: capture_component(scene, object),
            image: capture_component(scene, object),
            text: capture_component(scene, object),
            button: capture_component(scene, object),
        },
        order,
    }
}

fn capture_tree(
    scene: &mut Scene,
    registry: &ComponentRegistry,
    assets: &mut AssetLibrary,
    object: EngineObject,
    parent: ParentData,
    objects: &mut Vec<ObjectData>,
    ids: &mut Vec<EngineObject>,
) {
    ids.push(object);
    let index = objects.len();
    let data = capture_alone(scene, registry, assets, object);
    objects.push(ObjectData { parent, ..data });
    for child in scene.children(object) {
        capture_tree(scene, registry, assets, child, ParentData::Object(index), objects, ids);
    }
}

pub fn capture_object(
    scene: &mut Scene,
    registry: &ComponentRegistry,
    assets: &mut AssetLibrary,
    object: EngineObject,
) -> Vec<ObjectData> {
    let (mut objects, mut ids) = (Vec::new(), Vec::new());
    capture_tree(scene, registry, assets, object, ParentData::None, &mut objects, &mut ids);
    link_objects(&mut objects, &ids);
    objects
}

// to the scene

/// None is an object of the list, it can be created later than the script.
fn build_field(value: &FieldData) -> Option<FieldValue> {
    Some(match value {
        FieldData::Int(value) => FieldValue::Int(*value),
        FieldData::Float(value) => FieldValue::Float(*value),
        FieldData::Bool(value) => FieldValue::Bool(*value),
        FieldData::Vec3(value) => FieldValue::Vec3(*value),
        FieldData::Text(value) => FieldValue::Text(value.clone()),
        FieldData::Object(None) => FieldValue::Object(None),
        FieldData::Outside(object) => FieldValue::Object(Some(*object)),
        FieldData::Object(Some(_)) => return None,
    })
}

fn build_lua(scene: &mut Scene, object: EngineObject, data: &[ScriptData]) {
    let build = |data: &ScriptData| FileScript {
        file: data.name.clone(),
        active: data.active,
        fields: data
            .fields
            .iter()
            .filter_map(|(name, value)| Some((name.clone(), build_field(value)?)))
            .collect(),
    };
    for script in data {
        FileScripts::add_to(scene, object, build(script));
    }
}

impl Builder<'_> {
    fn build_mesh(&mut self, data: &MeshData) -> Option<Mesh> {
        match data {
            MeshData::Custom(geometry) => Some(Mesh::from_shared(geometry.clone())),
            MeshData::Primitive(primitive) => Some(Mesh::from_primitive(*primitive)),
            MeshData::Model { path, mesh } => {
                let model = self.assets.model(path).inspect_err(|e| report!(Error, "{e}")).ok()?;
                let found = model.meshes.iter().find(|other| other.name == *mesh);
                if found.is_none() {
                    report!(Warning, "[Scene] {path} has no mesh {mesh}");
                }
                found.map(|mesh| Mesh::from_model(path, mesh))
            }
        }
    }

    fn build_material(&mut self, data: &MaterialData) -> Material {
        let shader = self.engine.shaders.iter().find(|shader| shader.name() == data.shader);
        let mut material = match shader {
            Some(shader) => Material::new(shader.clone()),
            None => {
                report!(Warning, "[Scene] no shader {}, using the default one", data.shader);
                Material::stander(self.engine)
            }
        };
        for (name, value) in &data.uniforms {
            // the shader can change after the scene was saved
            if !material.shader().uniforms_parsed().contains_key(name) {
                continue;
            }
            match value {
                UniformData::Float(value) => material.set_uniform(name, *value),
                UniformData::Int(value) => material.set_uniform(name, *value),
                UniformData::Bool(value) => material.set_uniform(name, *value),
                UniformData::Vec2(value) => material.set_uniform(name, *value),
                UniformData::Vec3(value) => material.set_uniform(name, *value),
                UniformData::Vec4(value) => material.set_uniform(name, *value),
                UniformData::Texture(None) => material.set_uniform(name, self.assets.white()),
                UniformData::Texture(Some(key)) => {
                    let texture = self.assets.texture(key).unwrap_or_else(|e| {
                        report!(Error, "{e}");
                        self.assets.white()
                    });
                    material.set_uniform(name, texture);
                }
            }
        }
        material
    }

    fn build_script(&self, scene: &mut Scene, object: EngineObject, data: &ScriptData) {
        let Some(script) = self.registry.scripts().iter().find(|script| script.name == data.name)
        else {
            report!(Error, "[Scene] the script {} is missing", data.name);
            if let Some(missing) = scene.get_component_mut::<MissingScripts>(object) {
                missing.scripts.push(data.clone());
            } else {
                scene.add_component(object, MissingScripts { scripts: vec![data.clone()] });
            }
            return;
        };
        (script.add)(scene, object);
        let component = scene.component_dyn_mut(object, script.type_id);
        if let Some(component) = component.and_then(|script| script.as_reflect()) {
            for (name, value) in &data.fields {
                // the object may not exist yet, see `build_links`
                let Some(value) = build_field(value) else { continue };
                component.set_field(name, value);
            }
        }
        scene.set_component_active_by_type(object, script.type_id, data.active);
    }

    /// Points the scripts to the new objects, when all of them exist.
    fn build_links(
        &self,
        scene: &mut Scene,
        objects: &[impl Borrow<ObjectData>],
        created: &[EngineObject],
    ) {
        for (data, object) in objects.iter().zip(created) {
            let missing = scene.get_component_mut::<MissingScripts>(*object);
            let missing = missing.into_iter().flat_map(|missing| &mut missing.scripts);
            for field in missing.flat_map(|script| script.fields.values_mut()) {
                if let FieldData::Object(Some(place)) = field {
                    *field = created
                        .get(*place)
                        .map_or(FieldData::Object(None), |o| FieldData::Outside(*o));
                }
            }
            for script in &data.borrow().scripts {
                let entry = self.registry.scripts().iter().find(|entry| entry.name == script.name);
                let Some(entry) = entry else { continue };
                let component = scene.component_dyn_mut(*object, entry.type_id);
                let Some(component) = component.and_then(|script| script.as_reflect()) else {
                    continue;
                };
                for (name, value) in &script.fields {
                    if let FieldData::Object(Some(place)) = value {
                        let target = created.get(*place).copied();
                        component.set_field(name, FieldValue::Object(target));
                    }
                }
            }
            for script in &data.borrow().lua {
                let scripts = scene.get_component_mut::<FileScripts>(*object);
                let Some(built) = scripts.and_then(|scripts| scripts.find_mut(&script.name)) else {
                    continue;
                };
                for (name, value) in &script.fields {
                    if let FieldData::Object(Some(place)) = value {
                        let target = created.get(*place).copied();
                        built.fields.insert(name.clone(), FieldValue::Object(target));
                    }
                }
            }
        }
    }

    fn add_all(
        &mut self,
        scene: &mut Scene,
        object: EngineObject,
        data: &ObjectData,
        known: &mut HashMap<String, (MeshData, Mesh)>,
    ) {
        if let Some(mesh_data) = &data.mesh {
            let mesh = match known.remove(&data.name) {
                Some((old, mesh)) if old == *mesh_data => Some(mesh),
                _ => self.build_mesh(mesh_data),
            };
            if let Some(mesh) = mesh {
                scene.add_component(object, mesh);
            }
        }
        if let Some(material) = &data.material {
            let material = self.build_material(material);
            scene.add_component(object, material);
        }
        if let Some(active) = data.render {
            let cast_shadows = data.cast_shadows;
            scene.add_component(object, MeshRender { cast_shadows });
            scene.set_component_active::<MeshRender>(object, active);
        }
        add_saved(scene, object, &data.sprite);
        add_saved(scene, object, &data.lamp);
        add_saved(scene, object, &data.camera);
        add_saved(scene, object, &data.portal);
        add_saved(scene, object, &data.rigidbody);
        add_saved(scene, object, &data.collider);
        add_saved(scene, object, &data.ui.rect);
        add_saved(scene, object, &data.ui.image);
        add_saved(scene, object, &data.ui.text);
        add_saved(scene, object, &data.ui.button);
        for script in &data.scripts {
            self.build_script(scene, object, script);
        }
        build_lua(scene, object, &data.lua);
    }

    /// Next to the components that the object already has.
    pub(super) fn add_components(
        &mut self,
        scene: &mut Scene,
        object: EngineObject,
        data: &ObjectData,
    ) {
        self.add_all(scene, object, data, &mut HashMap::new());
    }

    /// Creates the objects. The ones without a parent go below `parent`.
    /// `known` has the meshes that are already on the GPU, by object name.
    fn build(
        &mut self,
        scene: &mut Scene,
        objects: &[impl Borrow<ObjectData>],
        parent: Option<Parent>,
        known: &mut HashMap<String, (MeshData, Mesh)>,
    ) -> Vec<EngineObject> {
        let mut created: Vec<EngineObject> = Vec::with_capacity(objects.len());
        for data in objects {
            let data: &ObjectData = data.borrow();
            let name = if data.name.trim().is_empty() { "GameObject" } else { &data.name };
            let object = scene.create_engine_object(&scene.unique_name(name));

            self.add_all(scene, object, data, known);
            if !data.order.is_empty() {
                scene.add_component(object, ComponentOrder { names: data.order.clone() });
            }
            scene.set_active(object, data.active);
            scene.set_layer(object, data.layer);

            let parent = match data.parent {
                ParentData::None => parent,
                ParentData::Light => Some(Parent::Light),
                ParentData::Object(index) => created.get(index).copied().map(Parent::Object),
            };
            match parent {
                Some(Parent::Object(parent)) => scene.set_parent(object, Some(parent)),
                Some(Parent::Light) => scene.attach_to_light(object),
                None => {}
            }
            let transform = scene.transform_mut(object);
            transform.position = data.position;
            transform.rotation = data.rotation;
            transform.scale = data.scale;
            created.push(object);
        }
        self.build_links(scene, objects, &created);
        created
    }

    /// Adds the objects to the scene and returns the first one.
    pub fn add(
        &mut self,
        scene: &mut Scene,
        objects: &[ObjectData],
        parent: Option<Parent>,
    ) -> Option<EngineObject> {
        self.build(scene, objects, parent, &mut HashMap::new()).first().copied()
    }
}

impl SceneData {
    /// Scripts must be registered, or they are left out.
    pub fn capture(
        scene: &mut Scene,
        registry: &ComponentRegistry,
        assets: &mut AssetLibrary,
    ) -> Self {
        let (mut objects, mut ids) = (Vec::new(), Vec::new());
        for object in scene.root_objects() {
            let parent = match scene.transform(object).parent() {
                Some(Parent::Light) => ParentData::Light,
                _ => ParentData::None,
            };
            capture_tree(scene, registry, assets, object, parent, &mut objects, &mut ids);
        }
        link_objects(&mut objects, &ids);
        let light = &scene.light;
        Self {
            camera: Some(CameraData::capture(&scene.camera)),
            light: LightData {
                position: light.transform.position,
                rotation: light.transform.rotation,
                scale: light.transform.scale,
                color: light.color,
                intensity: light.intensity,
                enabled: light.enabled,
                shadow_strength: light.shadow_strength,
            },
            background: scene.background,
            effects: Some(scene.effects),
            objects: objects.into_iter().map(Rc::new).collect(),
        }
    }

    /// Replaces the objects, the light and the camera of the scene. The objects get new ids.
    pub fn apply(
        &self,
        scene: &mut Scene,
        engine: &EngineContext,
        registry: &ComponentRegistry,
        assets: &mut AssetLibrary,
    ) {
        let mut known = HashMap::new();
        for object in scene.objects() {
            let name = scene.name(object).to_string();
            let Some(mesh) = scene.get_component::<Mesh>(object).cloned() else { continue };
            known.insert(name, (capture_mesh(&mesh), mesh));
        }
        for object in scene.root_objects() {
            scene.destroy_engine_object(object);
        }

        if let Some(camera) = &self.camera {
            camera.apply(&mut scene.camera);
        }
        let light = &mut scene.light;
        light.transform.position = self.light.position;
        light.transform.rotation = self.light.rotation;
        light.transform.scale = self.light.scale;
        light.color = self.light.color;
        light.intensity = self.light.intensity;
        light.enabled = self.light.enabled;
        light.shadow_strength = self.light.shadow_strength;
        scene.background = self.background;
        scene.effects = self.effects.unwrap_or_else(|| self.first_effects());

        let mut builder = Builder { engine, registry, assets };
        builder.build(scene, &self.objects, None, &mut known);
        scene.update_transforms();
    }

    /// `view` is where the editor looks from the next time.
    pub fn save(&self, view: Option<SceneView>, path: &Path) -> Result<(), EngineError> {
        let file = SceneFile { version: VERSION, camera: None, view, scene: self.clone() };
        let failed = |reason: String| EngineError::Scene { path: path.to_path_buf(), reason };
        let text = serde_json::to_string_pretty(&file).map_err(|e| failed(e.to_string()))?;
        // numbers such as NaN are written but can not be read again
        serde_json::from_str::<SceneFile>(&text)
            .map_err(|e| failed(format!("not saved, a value is not a normal number ({e})")))?;

        // the old file stays whole if the disk is full
        let temporary = path.with_extension("tmp");
        let write = || {
            std::fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
            std::fs::write(&temporary, text)?;
            std::fs::rename(&temporary, path)
        };
        write().map_err(|source| EngineError::File { path: path.to_path_buf(), source })
    }

    /// Reads a scene file. The scene changes with `apply`.
    pub fn load(path: &Path) -> Result<(Self, Option<SceneView>), EngineError> {
        let text = std::fs::read_to_string(path)
            .map_err(|source| EngineError::File { path: path.to_path_buf(), source })?;
        let failed = |reason: String| EngineError::Scene { path: path.to_path_buf(), reason };
        let file: SceneFile = serde_json::from_str(&text).map_err(|e| failed(e.to_string()))?;
        if file.version > VERSION {
            return Err(failed("it was saved by a newer version of the engine".into()));
        }
        let mut scene = file.scene;
        scene.camera = scene.camera.or(file.camera);
        Ok((scene, file.view))
    }

    /// The same light without objects.
    pub fn without_objects(&self) -> Self {
        Self { objects: Vec::new(), ..self.clone() }
    }

    /// A flat camera and a plain background, for a new 2D scene.
    pub fn into_2d(mut self) -> Self {
        let mut camera = ECamera::new(1.0);
        camera.transform.position = Vec3::Z * 10.0;
        camera.projection = Projection::Orthographic;
        // the keys are for the player of the game
        camera.enabled = false;
        self.camera = Some(CameraData::capture(&camera));
        self.background = Background::DEFAULT_COLOR;
        self.effects = Some(self.first_effects());
        self
    }

    /// The camera and the sky of a new 3D scene.
    pub fn into_3d(mut self) -> Self {
        let mut camera = ECamera::new(1.0);
        camera.transform.position = Vec3::new(0.0, 1.0, 8.0);
        self.camera = Some(CameraData::capture(&camera));
        self.background = Background::Sky;
        self.effects = Some(self.first_effects());
        self
    }

    fn first_effects(&self) -> Effects {
        if self.is_2d() { Effects::flat() } else { Effects::default() }
    }

    pub fn is_2d(&self) -> bool {
        self.camera.as_ref().is_some_and(|camera| camera.projection == Projection::Orthographic)
    }

    /// Uses the objects of `other` again where nothing changed, so an undo step is small.
    pub fn share_objects(&mut self, other: &Self) {
        let mut names = HashMap::new();
        for (index, object) in self.objects.iter_mut().enumerate() {
            let same_place = other.objects.get(index).filter(|old| old.name == object.name);
            // the places change when an object before it was deleted
            let old = same_place.or_else(|| {
                if names.is_empty() {
                    names.extend(other.objects.iter().map(|old| (old.name.as_str(), old)));
                }
                names.get(object.name.as_str()).copied()
            });
            if let Some(old) = old.filter(|old| *old == object) {
                *object = old.clone();
            }
        }
    }

    /// The same scene after the file or folder `from` moved to `to`. None when the scene
    /// does not name it.
    pub fn after_move(&self, from: &str, to: &str) -> Option<Self> {
        let mut value = serde_json::to_value(self).ok()?;
        move_keys(&mut value, from, to).then(|| serde_json::from_value(value).ok())?
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.objects.iter().position(|object| object.name == name)
    }

    pub fn name_at(&self, index: usize) -> Option<&str> {
        self.objects.get(index).map(|object| object.name.as_str())
    }
}

#[cfg(test)]
impl SceneData {
    /// A scene with a light of this brightness, for the tests.
    pub fn example(intensity: f32) -> Self {
        use crate::ui::ButtonAction;

        let light = LightData {
            position: Vec3::new(0.1, 5.0, 3.0),
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            color: Vec3::ONE,
            intensity,
            enabled: true,
            shadow_strength: 0.4,
        };
        let object = |name: &str, parent| ObjectData {
            name: name.to_string(),
            active: true,
            layer: 3,
            parent,
            position: Vec3::new(1.0 / 3.0, -2.5e-8, 1.0e7),
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            mesh: Some(MeshData::Model { path: "Models/a.fbx".into(), mesh: "Body".into() }),
            render: Some(false),
            cast_shadows: false,
            material: Some(MaterialData {
                shader: "Lit".into(),
                uniforms: BTreeMap::from([
                    ("baseMap".into(), UniformData::Texture(Some("a.fbx#b.png".into()))),
                    ("roughness".into(), UniformData::Float(0.1)),
                ]),
            }),
            sprite: Some(Saved {
                active: true,
                value: SpriteRender::new("Textures/a.png", Vec2::new(2.0, 0.1)),
            }),
            lamp: Some(Saved { active: false, value: Lamp::spot() }),
            camera: Some(Saved { active: true, value: ViewCamera::default() }),
            portal: Some(Saved { active: true, value: Portal { exit: "b".into() } }),
            scripts: vec![ScriptData {
                name: "Script".into(),
                active: true,
                fields: BTreeMap::from([
                    ("abdo".into(), FieldData::Int(5)),
                    ("target".into(), FieldData::Object(Some(1))),
                    ("title".into(), FieldData::Text("a \"b\"".into())),
                ]),
            }],
            lua: vec![ScriptData {
                name: "Scripts/Door.lua".into(),
                active: false,
                fields: BTreeMap::from([
                    ("speed".into(), FieldData::Float(0.1)),
                    ("player".into(), FieldData::Object(Some(0))),
                ]),
            }],
            rigidbody: Some(Saved { active: true, value: Rigidbody::default() }),
            collider: Some(Saved { active: false, value: Collider::default() }),
            ui: UiData {
                rect: Some(Saved { active: true, value: RectTransform::default() }),
                button: Some(Saved {
                    active: false,
                    value: UiButton { action: ButtonAction::LoadScene("Scenes/b.scene".into()) },
                }),
                ..Default::default()
            },
            order: vec!["Lamp".into(), "Scripts/Door.lua".into()],
        };
        let objects = vec![object("a", ParentData::None), object("b", ParentData::Object(0))];
        Self {
            camera: Some(CameraData::capture(&ECamera::new(1.0))),
            light,
            background: Background::Color(Vec3::new(0.1, 0.2, 0.3)),
            effects: Some(Effects { glow: 0.1, ..Effects::flat() }),
            objects: objects.into_iter().map(Rc::new).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_files_keep_working() {
        let data = SceneData::example(5.0);
        let text = |data: &SceneData| serde_json::to_string(data).unwrap();
        let moved = data.after_move("Models/a.fbx", "Cars/red.fbx").unwrap();
        assert!(text(&moved).contains("\"Cars/red.fbx\"") && !text(&moved).contains("Models/a"));
        let moved = data.after_move("a.fbx", "Cars/b.fbx").unwrap();
        assert!(text(&moved).contains("\"Cars/b.fbx#b.png\""));
        let moved = data.after_move("Textures", "Art/Pictures").unwrap();
        assert!(text(&moved).contains("\"Art/Pictures/a.png\""));
        assert_eq!(moved.after_move("Art/Pictures", "Textures").unwrap(), data);
        // only a part of a name
        assert!(data.after_move("Texture", "b").is_none());

        let mut button = serde_json::json!({"action": {"LoadScene": "level2"}, "Text": "level2"});
        assert!(move_keys(&mut button, "Scenes/level2.scene", "Scenes/end.scene"));
        assert_eq!(button, serde_json::json!({"action": {"LoadScene": "end"}, "Text": "level2"}));
        assert!(move_keys(&mut button, "Scenes/end.scene", "Old/end.scene"));
        assert_eq!(button["action"]["LoadScene"], "Old/end.scene");
    }

    #[test]
    fn one_component_can_be_copied() {
        let objects = SceneData::example(5.0).objects;
        let object = ObjectData::clone(&objects[0]);
        let keep = |name: &str| {
            let mut data = object.clone();
            data.keep_component(name).then_some(data)
        };
        let lamp = keep("Lamp").unwrap();
        assert_eq!(lamp.lamp, object.lamp);
        assert!(lamp.collider.is_none() && lamp.scripts.is_empty() && lamp.lua.is_empty());
        assert_eq!(keep("Scripts/Door.lua").unwrap().lua, object.lua);
        assert_eq!(keep("Script").unwrap().scripts, object.scripts);
        assert_eq!(keep("UiButton").unwrap().ui.button, object.ui.button);
        assert_eq!(keep("Transform").unwrap().position, object.position);
        assert!(keep("UiText").is_none() && keep("Door").is_none());
    }

    #[test]
    fn json_keeps_every_value() {
        let data = SceneData::example(5.0);
        let text = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<SceneData>(&text).unwrap(), data);
    }

    #[test]
    fn scenes_from_before_physics_and_ui_still_open() {
        let mut json = serde_json::to_value(SceneData::example(5.0)).unwrap();
        for object in json["objects"].as_array_mut().unwrap() {
            let object = object.as_object_mut().unwrap();
            object.remove("rigidbody");
            object.remove("collider");
            object.remove("ui");
            object.remove("sprite");
            object.remove("lamp");
            object.remove("camera");
            object.remove("portal");
            object.remove("layer");
            object.remove("lua");
        }
        let data: SceneData = serde_json::from_value(json).unwrap();
        assert!(data.objects.iter().all(|o| o.rigidbody.is_none() && o.collider.is_none()));
        assert!(data.objects.iter().all(|o| o.ui == UiData::default()));
        assert!(data.objects.iter().all(|o| o.layer == 0 && o.camera.is_none()));
    }

    #[test]
    fn scenes_from_before_2d_look_the_same() {
        let mut json = serde_json::to_value(SceneData::example(5.0)).unwrap();
        json.as_object_mut().unwrap().remove("background");
        json.as_object_mut().unwrap().remove("effects");
        json["light"].as_object_mut().unwrap().remove("enabled");
        json["light"].as_object_mut().unwrap().remove("shadow_strength");
        for name in ["projection", "size", "output", "shown"] {
            json["camera"].as_object_mut().unwrap().remove(name);
        }
        let data: SceneData = serde_json::from_value(json).unwrap();
        assert_eq!(data.background, Background::Sky);
        assert_eq!(data.effects, None);
        assert!(data.first_effects().soft_highlights);
        assert!(!data.clone().into_2d().effects.unwrap().soft_highlights);
        assert!(data.light.enabled && data.light.shadow_strength == Light::SHADOW_STRENGTH);
        let camera = data.camera.unwrap();
        assert_eq!((camera.projection, camera.size), (Projection::Perspective, 5.0));
        assert!(camera.shown && camera.output == CameraOutput::default());
    }

    #[test]
    fn undo_steps_share_what_did_not_change() {
        let old = SceneData::example(1.0);
        let mut new = SceneData::example(1.0);
        Rc::make_mut(&mut new.objects[1]).position.x = 7.0;
        new.share_objects(&old);
        assert!(Rc::ptr_eq(&new.objects[0], &old.objects[0]));
        assert!(!Rc::ptr_eq(&new.objects[1], &old.objects[1]));
        assert_eq!(new.objects[1].position.x, 7.0);

        let mut without_first = SceneData::example(1.0);
        without_first.objects.remove(0);
        without_first.share_objects(&old);
        assert!(Rc::ptr_eq(&without_first.objects[0], &old.objects[1]));
    }

    #[test]
    fn scripts_point_to_the_copies_after_a_load() {
        use crate::component::ObjectRef;
        use crate::scripts::Follow;

        let mut registry = ComponentRegistry::default();
        registry.register::<Follow>();
        let mut scene = Scene::empty(1.0);
        let [a, b, c] = ["a", "b", "c"].map(|name| scene.create_engine_object(name));
        scene.set_parent(b, Some(a));
        let follow = |target| Follow { target: ObjectRef::new(target), ..Default::default() };
        // c is outside when only a and its child are copied
        scene.add_component(a, follow(b));
        scene.add_component(b, follow(c));
        scene.add_component(c, follow(a));

        let fields = |scene: &mut Scene, ids: &[EngineObject]| -> Vec<FieldData> {
            let mut objects: Vec<_> = ids
                .iter()
                .map(|id| {
                    let scripts = capture_scripts(scene, &registry, *id);
                    let mut data = Rc::unwrap_or_clone(SceneData::example(1.0).objects.remove(0));
                    data.scripts = scripts;
                    data
                })
                .collect();
            link_objects(&mut objects, ids);
            objects.iter().map(|object| object.scripts[0].fields["target"].clone()).collect()
        };
        let place = |place| FieldData::Object(Some(place));
        assert_eq!(fields(&mut scene, &[a, b, c]), [place(1), place(2), place(0)]);
        assert_eq!(fields(&mut scene, &[a, b]), [place(1), FieldData::Outside(c)]);

        scene.destroy_engine_object(c);
        assert_eq!(fields(&mut scene, &[a, b]), [place(1), FieldData::Object(None)]);
    }

    #[test]
    fn a_missing_script_keeps_its_values() {
        let mut scene = Scene::empty(1.0);
        let [door, player] = ["door", "player"].map(|name| scene.create_engine_object(name));
        let script = |target| ScriptData {
            name: "Lost".into(),
            active: false,
            fields: BTreeMap::from([
                ("speed".to_string(), FieldData::Float(7.0)),
                ("target".to_string(), target),
            ]),
        };
        let scripts = vec![script(FieldData::Outside(player))];
        scene.add_component(door, MissingScripts { scripts });

        let registry = ComponentRegistry::default();
        let mut data = Rc::unwrap_or_clone(SceneData::example(1.0).objects.remove(0));
        data.scripts = capture_scripts(&mut scene, &registry, door);
        let mut objects = [data];
        link_objects(&mut objects, &[player, door]);
        assert_eq!(objects[0].scripts, [script(FieldData::Object(Some(0)))]);

        scene.destroy_engine_object(player);
        let scripts = capture_scripts(&mut scene, &registry, door);
        assert_eq!(scripts, [script(FieldData::Object(None))]);
    }

    #[test]
    fn lua_scripts_keep_their_changed_fields() {
        let mut scene = Scene::empty(1.0);
        let [door, player] = ["door", "player"].map(|name| scene.create_engine_object(name));
        let mut script = FileScript::new("Scripts/Door.lua");
        script.active = false;
        script.fields.insert("speed".into(), FieldValue::Float(0.5));
        script.fields.insert("player".into(), FieldValue::Object(Some(player)));
        FileScripts::add_to(&mut scene, door, script.clone());

        let mut data = Rc::unwrap_or_clone(SceneData::example(1.0).objects.remove(0));
        data.lua = capture_lua(&scene, door);
        let mut objects = [data];
        link_objects(&mut objects, &[player, door]);
        assert_eq!(objects[0].lua[0].fields["player"], FieldData::Object(Some(0)));

        let copy = scene.create_engine_object("copy");
        let data = capture_lua(&scene, door);
        build_lua(&mut scene, copy, &data);
        let built = scene.get_component::<FileScripts>(copy).unwrap();
        assert_eq!(built.scripts, [script]);
    }
}
