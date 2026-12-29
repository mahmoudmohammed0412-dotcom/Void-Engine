use std::any::TypeId;
use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use glam::{Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ComponentOrder, PrefabLink, SceneView};
use crate::assets::{AssetLibrary, SCENE_EXTENSION, SCENE_FOLDER, moved_key};
use crate::audio::AudioSource;
use crate::camera::{CameraOutput, ECamera, Projection, ViewCamera};
use crate::component::{
    Component, ComponentRegistry, Material, Mesh, MeshRender, MeshSource, Parent, Transform,
};
use crate::ecs::{Background, EngineObject, Scene};
use crate::geometry::{Geometry, Primitive};
use crate::lamp::Lamp;
use crate::light::{GlobalLight, Light, looking_along};
use crate::particle::ParticleSystem;
use crate::physics::{Collider, Collider2D, Rigidbody, Rigidbody2D};
use crate::reflect::FieldValue;
use crate::render::{Effects, ReflectionProbe, ScreenEffect};
use crate::scripting::{FileScript, FileScripts};
use crate::shader::UniformValue;
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiButton, UiImage, UiLayout, UiText};
use crate::vfx::{EffectPart, EffectPlayer};
use crate::view::Portal;
use crate::{EngineContext, EngineError};

/// 2 added physics, 3 has a view of the editor next to the camera of the game, 4 added UI,
/// 5 has scripts that point to objects, 6 chooses the projection, the background and the light,
/// 7 added sprites, 8 added scripts in Lua, 9 added shadows,
/// 10 added the effects, 11 added lamps, 12 added layers, more cameras and portals,
/// 13 has the camera and the light as objects, a global light and 2D physics,
/// 14 added particles, 15 added effects with parts, 16 added layouts, 17 added sounds,
/// 18 added reflection probes and prefabs, 19 chooses the sky.
pub(super) const VERSION: u32 = 19;

/// `level2` is the short name of `Scenes/level2.scene`.
pub fn short_scene_name(key: &str) -> Option<&str> {
    let name = key.strip_prefix(SCENE_FOLDER)?.strip_prefix('/')?;
    name.strip_suffix(SCENE_EXTENSION)?.strip_suffix('.')
}

/// Changes all texts that name the file. True when there was one.
pub(super) fn move_keys(value: &mut Value, from: &str, to: &str) -> bool {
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

/// A copy of the objects and the world of a scene. Save, undo, Play and duplicate all use it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneData {
    /// Only in the files of version 12 and before, see `upgrade`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera: Option<CameraData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    light: Option<LightData>,
    #[serde(default)]
    global_light: GlobalLight,
    #[serde(default)]
    background: Background,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    sky: String,
    /// None in the files of version 9 and before.
    #[serde(default)]
    effects: Option<Effects>,
    /// A parent is always before its children. The undo steps share the ones that are the same.
    pub(super) objects: Vec<Rc<ObjectData>>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particles: Option<Saved<ParticleSystem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_source: Option<Saved<AudioSource>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_player: Option<Saved<EffectPlayer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_part: Option<Saved<EffectPart>>,
    #[serde(default)]
    pub camera: Option<Saved<ViewCamera>>,
    #[serde(default)]
    pub portal: Option<Saved<Portal>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_effect: Option<Saved<ScreenEffect>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflection_probe: Option<Saved<ReflectionProbe>>,
    pub scripts: Vec<ScriptData>,
    /// The name is the key of the file. There are only the fields that were changed.
    #[serde(default)]
    pub lua: Vec<ScriptData>,
    #[serde(default)]
    pub rigidbody: Option<Saved<Rigidbody>>,
    #[serde(default)]
    pub collider: Option<Saved<Collider>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rigidbody_2d: Option<Saved<Rigidbody2D>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collider_2d: Option<Saved<Collider2D>>,
    #[serde(default)]
    pub ui: UiData,
    /// Of the components in the Inspector. Empty is the normal order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// The key of the prefab that this object is a copy of, with everything below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefab: Option<String>,
}

impl ObjectData {
    /// An active object without components.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            active: true,
            layer: 0,
            parent: ParentData::None,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            mesh: None,
            render: None,
            cast_shadows: true,
            material: None,
            sprite: None,
            lamp: None,
            particles: None,
            audio_source: None,
            effect_player: None,
            effect_part: None,
            camera: None,
            portal: None,
            screen_effect: None,
            reflection_probe: None,
            scripts: Vec::new(),
            lua: Vec::new(),
            rigidbody: None,
            collider: None,
            rigidbody_2d: None,
            collider_2d: None,
            ui: UiData::default(),
            order: Vec::new(),
            prefab: None,
        }
    }

    fn turned(mut self, rotation: Quat) -> Self {
        let mut transform = Transform::default();
        transform.set_local_rotation(rotation);
        self.rotation = transform.rotation;
        self
    }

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
        if !is("ParticleSystem") {
            self.particles = None;
        }
        if !is("AudioSource") {
            self.audio_source = None;
        }
        if !is("EffectPlayer") {
            self.effect_player = None;
        }
        if !is("EffectPart") {
            self.effect_part = None;
        }
        if !is("ViewCamera") {
            self.camera = None;
        }
        if !is("Portal") {
            self.portal = None;
        }
        if !is("ScreenEffect") {
            self.screen_effect = None;
        }
        if !is("ReflectionProbe") {
            self.reflection_probe = None;
        }
        if !is("Rigidbody") {
            self.rigidbody = None;
        }
        if !is("Collider") {
            self.collider = None;
        }
        if !is("Rigidbody2D") {
            self.rigidbody_2d = None;
        }
        if !is("Collider2D") {
            self.collider_2d = None;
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
        if !is("UiLayout") {
            self.ui.layout = None;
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
            || self.particles.is_some()
            || self.audio_source.is_some()
            || self.effect_player.is_some()
            || self.effect_part.is_some()
            || self.camera.is_some()
            || self.portal.is_some()
            || self.screen_effect.is_some()
            || self.reflection_probe.is_some()
            || self.rigidbody.is_some()
            || self.collider.is_some()
            || self.rigidbody_2d.is_some()
            || self.collider_2d.is_some()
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
    pub layout: Option<Saved<UiLayout>>,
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
    /// Where the camera was before the files had one.
    fn first() -> Self {
        let camera = ECamera::new(1.0);
        Self {
            position: Vec3::new(0.0, 0.0, -5.0),
            rotation: Vec3::ZERO,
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

    fn to_object(&self) -> ObjectData {
        let camera = ViewCamera {
            projection: self.projection,
            fov: self.fov,
            size: self.size,
            output: self.output,
            fly: self.enabled,
            speed: self.speed,
            sensitivity: self.sensitivity,
            ..ViewCamera::main()
        };
        let camera = Some(Saved { active: self.shown, value: camera });
        ObjectData { position: self.position, camera, ..ObjectData::new("Main Camera") }
            .turned(ECamera::turned(self.rotation))
    }
}

impl LightData {
    fn to_object(&self) -> ObjectData {
        let sun = Lamp {
            color: self.color,
            intensity: self.intensity,
            shadow_strength: self.shadow_strength,
            // it shone from its place
            from_position: true,
            ..Lamp::sun()
        };
        ObjectData {
            position: self.position,
            rotation: self.rotation,
            scale: self.scale,
            lamp: Some(Saved { active: self.enabled, value: sun }),
            ..ObjectData::new("Scene Light")
        }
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

// files

pub(super) fn read_text(path: &Path) -> Result<String, EngineError> {
    std::fs::read_to_string(path)
        .map_err(|source| EngineError::File { path: path.to_path_buf(), source })
}

/// The old file stays whole if the disk is full.
pub(super) fn write_whole(path: &Path, text: &str) -> Result<(), EngineError> {
    let temporary = path.with_extension("tmp");
    let write = || {
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, path)
    };
    write().map_err(|source| EngineError::File { path: path.to_path_buf(), source })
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
        particles: capture_component(scene, object),
        audio_source: capture_component(scene, object),
        effect_player: capture_component(scene, object),
        effect_part: capture_component(scene, object),
        camera: capture_component(scene, object),
        portal: capture_component(scene, object),
        screen_effect: capture_component(scene, object),
        reflection_probe: capture_component(scene, object),
        scripts,
        lua: capture_lua(scene, object),
        rigidbody: capture_component(scene, object),
        collider: capture_component(scene, object),
        rigidbody_2d: capture_component(scene, object),
        collider_2d: capture_component(scene, object),
        ui: UiData {
            rect: capture_component(scene, object),
            image: capture_component(scene, object),
            text: capture_component(scene, object),
            button: capture_component(scene, object),
            layout: capture_component(scene, object),
        },
        order,
        prefab: scene.get_component::<PrefabLink>(object).map(|link| link.key.clone()),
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
        add_saved(scene, object, &data.particles);
        add_saved(scene, object, &data.audio_source);
        add_saved(scene, object, &data.effect_player);
        add_saved(scene, object, &data.effect_part);
        add_saved(scene, object, &data.camera);
        add_saved(scene, object, &data.portal);
        add_saved(scene, object, &data.screen_effect);
        add_saved(scene, object, &data.reflection_probe);
        add_saved(scene, object, &data.rigidbody);
        add_saved(scene, object, &data.collider);
        add_saved(scene, object, &data.rigidbody_2d);
        add_saved(scene, object, &data.collider_2d);
        add_saved(scene, object, &data.ui.rect);
        add_saved(scene, object, &data.ui.image);
        add_saved(scene, object, &data.ui.text);
        add_saved(scene, object, &data.ui.button);
        add_saved(scene, object, &data.ui.layout);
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
            if let Some(key) = &data.prefab {
                scene.add_component(object, PrefabLink { key: key.clone() });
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
        objects: &[impl Borrow<ObjectData>],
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
        scene.make_main_objects();
        let (mut objects, mut ids) = (Vec::new(), Vec::new());
        for object in scene.root_objects() {
            let parent = match scene.transform(object).parent() {
                Some(Parent::Light) => ParentData::Light,
                _ => ParentData::None,
            };
            capture_tree(scene, registry, assets, object, parent, &mut objects, &mut ids);
        }
        link_objects(&mut objects, &ids);
        Self {
            camera: None,
            light: None,
            global_light: scene.global_light,
            background: scene.background,
            sky: scene.sky.clone(),
            effects: Some(scene.effects),
            objects: objects.into_iter().map(Rc::new).collect(),
        }
    }

    /// Replaces the objects and the world of the scene. The objects get new ids.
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

        scene.clear_main_objects();
        scene.global_light = self.global_light;
        scene.background = self.background;
        scene.sky.clone_from(&self.sky);
        scene.effects = self.effects.unwrap_or_else(|| self.first_effects());

        let mut builder = Builder { engine, registry, assets };
        builder.build(scene, &self.objects, None, &mut known);
        scene.sync_main_objects();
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
        write_whole(path, &text)
    }

    /// Reads a scene file. The scene changes with `apply`.
    pub fn load(path: &Path) -> Result<(Self, Option<SceneView>), EngineError> {
        let text = read_text(path)?;
        let failed = |reason: String| EngineError::Scene { path: path.to_path_buf(), reason };
        let file: SceneFile = serde_json::from_str(&text).map_err(|e| failed(e.to_string()))?;
        if file.version > VERSION {
            return Err(failed("it was saved by a newer version of the engine".into()));
        }
        let mut scene = file.scene;
        if file.version < 13 {
            scene.camera = scene.camera.or(file.camera).or(Some(CameraData::first()));
        }
        scene.upgrade();
        Ok((scene, file.view))
    }

    /// Turns the camera and the light of an old file into objects. The scene looks the same.
    fn upgrade(&mut self) {
        self.effects = Some(self.effects.unwrap_or_else(|| self.first_effects()));
        let free_name = |name: &str| {
            let names = (1..).map(|number| format!("{name} ({number})"));
            let mut names = std::iter::once(name.to_string()).chain(names);
            // the objects keep their names, scripts can look for them
            names.find(|name| self.index_of(name).is_none()).unwrap_or_default()
        };
        let camera = self.camera.as_ref().map(CameraData::to_object);
        let light = self.light.as_ref().map(LightData::to_object);
        let light_place = usize::from(camera.is_some());
        let mut first: Vec<_> = camera.into_iter().chain(light).collect();
        for object in &mut first {
            object.name = free_name(&object.name);
        }
        let has_light = self.light.take().is_some();
        self.camera = None;
        if first.is_empty() {
            return;
        }

        // all others move back in the list
        let count = first.len();
        for object in self.objects.iter_mut().map(Rc::make_mut) {
            match &mut object.parent {
                ParentData::Object(place) => *place += count,
                ParentData::Light if has_light => object.parent = ParentData::Object(light_place),
                ParentData::Light | ParentData::None => {}
            }
            let scripts = object.scripts.iter_mut().chain(&mut object.lua);
            for field in scripts.flat_map(|script| script.fields.values_mut()) {
                if let FieldData::Object(Some(place)) = field {
                    *place += count;
                }
            }
        }
        self.objects.splice(0..0, first.into_iter().map(Rc::new));
    }

    fn with_objects(objects: impl IntoIterator<Item = ObjectData>, background: Background) -> Self {
        let mut data = Self {
            camera: None,
            light: None,
            global_light: GlobalLight::default(),
            background,
            sky: String::new(),
            effects: None,
            objects: objects.into_iter().map(Rc::new).collect(),
        };
        data.effects = Some(data.first_effects());
        data
    }

    /// A flat camera and a plain background.
    pub fn new_2d() -> Self {
        // the keys are for the player of the game
        let camera = ViewCamera { projection: Projection::Orthographic, ..ViewCamera::main() };
        let camera = ObjectData {
            position: Vec3::Z * 10.0,
            camera: Some(Saved { active: true, value: camera }),
            ..ObjectData::new("Main Camera")
        };
        Self::with_objects([camera], Background::DEFAULT_COLOR)
    }

    /// A camera, a sun and the sky.
    pub fn new_3d() -> Self {
        let camera = ViewCamera { fly: true, ..ViewCamera::main() };
        let camera = ObjectData {
            position: Vec3::new(0.0, 1.0, 8.0),
            camera: Some(Saved { active: true, value: camera }),
            ..ObjectData::new("Main Camera")
        };
        let place = Vec3::new(0.0, 5.0, 3.0);
        let sun = ObjectData {
            position: place,
            lamp: Some(Saved { active: true, value: Lamp::sun() }),
            ..ObjectData::new("Directional Light")
        };
        let sun = sun.turned(looking_along(-place).unwrap_or_default());
        let mut data = Self::with_objects([camera, sun], Background::Sky);
        data.effects = Some(Effects { ambient_occlusion: 1.0, ..Effects::default() });
        data
    }

    fn first_effects(&self) -> Effects {
        if self.is_2d() { Effects::flat() } else { Effects::default() }
    }

    pub fn is_2d(&self) -> bool {
        let old = self.camera.as_ref().map(|camera| camera.projection);
        let mut cameras = self.objects.iter().filter_map(|object| object.camera.as_ref());
        let main = cameras.find(|camera| camera.value.main).map(|camera| camera.value.projection);
        old.or(main) == Some(Projection::Orthographic)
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
        use crate::ui::{ButtonAction, UiLayoutKind};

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
            prefab: Some("Prefabs/Car.prefab".into()),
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
            particles: Some(Saved {
                active: true,
                value: crate::particle::ParticlePreset::Fire.system(),
            }),
            audio_source: Some(Saved {
                active: true,
                value: AudioSource { in_3d: true, ..AudioSource::new("Sounds/a.wav") },
            }),
            effect_player: Some(Saved {
                active: true,
                value: EffectPlayer { looping: true, ..Default::default() },
            }),
            effect_part: Some(Saved {
                active: false,
                value: EffectPart { start: 0.5, ..Default::default() },
            }),
            camera: Some(Saved { active: true, value: ViewCamera::default() }),
            portal: Some(Saved { active: true, value: Portal { exit: "b".into() } }),
            screen_effect: Some(Saved {
                active: false,
                value: ScreenEffect { scale: 0.5, smoothing: 0.9, order: 2 },
            }),
            reflection_probe: Some(Saved {
                active: true,
                value: ReflectionProbe { realtime: true, ..Default::default() },
            }),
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
            rigidbody_2d: Some(Saved { active: true, value: Rigidbody2D::with_mass(3.0) }),
            collider_2d: Some(Saved { active: false, value: Collider2D::default() }),
            ui: UiData {
                rect: Some(Saved { active: true, value: RectTransform::default() }),
                button: Some(Saved {
                    active: false,
                    value: UiButton {
                        action: ButtonAction::LoadScene("Scenes/b.scene".into()),
                        navigation: false,
                    },
                }),
                layout: Some(Saved {
                    active: false,
                    value: UiLayout::new(UiLayoutKind::Grid, 4.0, 5.0),
                }),
                ..Default::default()
            },
            order: vec!["Lamp".into(), "Scripts/Door.lua".into()],
        };
        let objects = vec![object("a", ParentData::None), object("b", ParentData::Object(0))];
        Self {
            camera: Some(CameraData::first()),
            light: Some(light),
            global_light: GlobalLight { intensity: 0.2, ..Default::default() },
            background: Background::Color(Vec3::new(0.1, 0.2, 0.3)),
            sky: "Skies/Night/".into(),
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
        assert_eq!(keep("UiLayout").unwrap().ui.layout, object.ui.layout);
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
        let mut data: SceneData = serde_json::from_value(json).unwrap();
        assert_eq!((data.background, data.effects), (Background::Sky, None));
        data.upgrade();
        assert!(data.effects.unwrap().soft_highlights);
        assert!(!SceneData::new_2d().effects.unwrap().soft_highlights);
        let sun = data.objects[1].lamp.as_ref().unwrap();
        assert!(sun.active && sun.value.shadow_strength == Light::SHADOW_STRENGTH);
        let camera = data.objects[0].camera.as_ref().unwrap();
        assert_eq!((camera.value.projection, camera.value.size), (Projection::Perspective, 5.0));
        assert!(camera.active && camera.value.output == CameraOutput::default());
    }

    #[test]
    fn the_old_camera_and_light_become_objects() {
        let mut data = SceneData::example(5.0);
        Rc::make_mut(&mut data.objects[0]).name = "Main Camera".into();
        Rc::make_mut(&mut data.objects[1]).parent = ParentData::Light;
        let count = data.objects.len();
        let (old_parent, old_target) = (ParentData::Object(0), FieldData::Object(Some(1)));
        assert_eq!(data.objects[0].scripts[0].fields["target"], old_target);
        let mut child = ObjectData::new("child");
        child.parent = old_parent;
        data.objects.push(Rc::new(child));
        data.upgrade();

        let names: Vec<_> = data.objects.iter().map(|object| object.name.as_str()).collect();
        assert_eq!(names[..3], ["Main Camera (1)", "Scene Light", "Main Camera"]);
        assert_eq!(data.objects[3].parent, ParentData::Object(1));
        assert_eq!(data.objects[2 + count].parent, ParentData::Object(2));
        assert_eq!(data.objects[2].scripts[0].fields["target"], FieldData::Object(Some(3)));
        let sun = &data.objects[1].lamp.as_ref().unwrap().value;
        assert!(sun.from_position && sun.intensity == 5.0);
        // once is enough
        let once = data.clone();
        data.upgrade();
        assert_eq!(data, once);
        assert!(!data.is_2d() && SceneData::new_2d().is_2d() && !SceneData::new_3d().is_2d());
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
