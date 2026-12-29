use std::collections::BTreeMap;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use imgui::Ui;

use super::effects::draw_effects_menu;
use super::game_panel::{GameState, Tab};
use super::scene_camera::SceneCamera;
use super::script_files::structs_of;
use super::{EditorContext, Request, Selection};
use VOID::EngineContext;
use VOID::assets::{AssetLibrary, CSHARP_EXTENSION, LUA_EXTENSION};
use VOID::camera::{Camera, Layout, Projection, ViewCamera};
use VOID::component::{Material, Mesh, MeshRender, Parent};
use VOID::ecs::{EngineObject, Scene};
use VOID::geometry::Primitive;
use VOID::lamp::{Lamp, LampKind};
use VOID::model::{Model, ModelMaterial, ModelPart, ModelTexture};
use VOID::physics::Collider;
use VOID::render::ReflectionProbe;
use VOID::scene_file::{
    Builder, MaterialData, MeshData, ObjectData, ParentData, UniformData, capture_object,
};
use VOID::scripting::{FileScript, FileScripts, extension_of};
use VOID::sprite::SpriteRender;
use VOID::ui::{
    Anchor, CrossAlign, RectTransform, UiButton, UiImage, UiLayout, UiLayoutKind, UiText,
};
use VOID::view::Portal;

/// How far in front of the camera a new object appears.
const CREATE_DISTANCE: f32 = 6.0;

/// The items of the UI menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UiKind {
    Text,
    Image,
    Button,
    Panel,
    Layout,
    ProgressBar,
}

impl UiKind {
    const ALL: [Self; 6] =
        [Self::Text, Self::Image, Self::Button, Self::Panel, Self::Layout, Self::ProgressBar];

    fn name(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Image => "Image",
            Self::Button => "Button",
            Self::Panel => "Panel",
            Self::Layout => "Layout",
            Self::ProgressBar => "Progress Bar",
        }
    }

    /// Returns the one that the user picked.
    pub fn draw_menu(ui: &Ui) -> Option<Self> {
        let _menu = ui.begin_menu("UI")?;
        // draw all of them, also after the picked one
        let mut picked = None;
        for kind in Self::ALL {
            if ui.menu_item(kind.name()) {
                picked = Some(kind);
            }
        }
        picked
    }
}

/// The items of the Light menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LightKind {
    Lamp(LampKind),
    Probe,
}

pub(super) fn draw_light_menu(ui: &Ui) -> Option<LightKind> {
    let _menu = ui.begin_menu("Light")?;
    let mut picked = None;
    for (label, kind) in [
        ("Lamp", LightKind::Lamp(LampKind::Point)),
        ("Spotlight", LightKind::Lamp(LampKind::Spot)),
        ("Directional Light", LightKind::Lamp(LampKind::Sun)),
        ("Reflection Probe", LightKind::Probe),
    ] {
        if ui.menu_item(label) {
            picked = Some(kind);
        }
    }
    picked
}

/// The items of the Camera menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CameraKind {
    Camera,
    Portals,
}

pub(super) fn draw_camera_menu(ui: &Ui) -> Option<CameraKind> {
    let _menu = ui.begin_menu("Camera")?;
    let mut picked = None;
    for (label, kind) in [("Camera", CameraKind::Camera), ("Two Portals", CameraKind::Portals)] {
        if ui.menu_item(label) {
            picked = Some(kind);
        }
    }
    picked
}

/// A material that shows its own color, not the colors of the mesh.
pub(super) fn default_material(engine: &EngineContext) -> Material {
    let mut material = Material::stander(engine);
    material.set_uniform("hasColor", false);
    material.set_uniform("color", Vec3::splat(0.8));
    material
}

/// The lowest and the highest corner of what the object shows, before its transform.
pub(super) fn object_bounds(scene: &Scene, object: EngineObject) -> Option<[Vec3; 2]> {
    let mesh = scene.get_component::<Mesh>(object).map(Mesh::bounds);
    mesh.or_else(|| scene.get_component::<SpriteRender>(object).map(SpriteRender::bounds))
}

/// The lowest and the highest corner of an object with its children. `space` changes the world
/// positions first.
fn find_corners(scene: &Scene, object: EngineObject, space: Mat4) -> Option<[Vec3; 2]> {
    let mut corners: Option<[Vec3; 2]> = None;
    let mut objects = vec![object];
    while let Some(object) = objects.pop() {
        objects.extend(scene.children(object));
        let Some(bounds) = object_bounds(scene, object) else { continue };
        let world = space * scene.transform(object).world_matrix();
        for index in 0..8 {
            let side = |axis: usize| bounds[index >> axis & 1][axis];
            let corner = world.transform_point3(Vec3::new(side(0), side(1), side(2)));
            let [low, high] = corners.unwrap_or([corner; 2]);
            corners = Some([low.min(corner), high.max(corner)]);
        }
    }
    corners
}

/// An element on the screen is in the Game tab, everything else in the middle of the view.
pub(super) fn focus(
    scene: &Scene,
    camera: &mut SceneCamera,
    game: &mut GameState,
    object: EngineObject,
) {
    if scene.get_component::<RectTransform>(object).is_some() {
        game.open = Some(Tab::Game);
        return;
    }
    let place = || (scene.transform(object).world_matrix().w_axis.truncate(), 0.0);
    let (target, radius) = find_bounds(scene, object).unwrap_or_else(place);
    camera.focus(target, CREATE_DISTANCE.max(radius * 2.5));
}

/// The middle and the size of an object with its children, in the world.
fn find_bounds(scene: &Scene, object: EngineObject) -> Option<(Vec3, f32)> {
    let [low, high] = find_corners(scene, object, Mat4::IDENTITY)?;
    Some(((low + high) * 0.5, (high - low).length() * 0.5))
}

/// A collider that covers the mesh or the sprite of the object, or the meshes of its children.
pub(super) fn fit_collider(scene: &Scene, object: EngineObject) -> Collider {
    if let Some(mesh) = scene.get_component::<Mesh>(object) {
        return Collider::fit_mesh(mesh);
    }
    if let Some(sprite) = scene.get_component::<SpriteRender>(object) {
        return Collider::fit_bounds(sprite.bounds());
    }
    find_local_bounds(scene, object).map_or_else(Collider::default, Collider::fit_bounds)
}

/// What the object and its children show, as the object sees it.
pub(super) fn find_local_bounds(scene: &Scene, object: EngineObject) -> Option<[Vec3; 2]> {
    if let Some(bounds) = object_bounds(scene, object) {
        return Some(bounds);
    }
    let world = scene.transform(object).world_matrix();
    if world.determinant() == 0.0 {
        return None;
    }
    find_corners(scene, object, world.inverse())
}

/// True when the object or something below it has a collider.
pub(super) fn has_collider(scene: &Scene, object: EngineObject) -> bool {
    scene.get_component::<Collider>(object).is_some()
        || scene.children(object).into_iter().any(|child| has_collider(scene, child))
}

impl EditorContext<'_> {
    /// None makes an empty object.
    pub fn create_object(&mut self, primitive: Option<Primitive>, parent: Option<EngineObject>) {
        let name = primitive.map_or("GameObject", Primitive::name);
        let name = self.scene.unique_name(name);
        let object = self.scene.create_engine_object(&name);
        if let Some(primitive) = primitive {
            let mesh = Mesh::from_primitive(primitive);
            self.scene.add_component(object, Collider::fit_mesh(&mesh));
            self.scene.add_component(object, mesh);
            self.scene.add_component(object, default_material(self.engine));
            self.scene.add_component(object, MeshRender::default());
        }
        self.place_new(object, parent);
        *self.selection = Selection::Object(object);
    }

    /// Below its parent, or in the middle of the view.
    pub(super) fn place_new(&mut self, object: EngineObject, parent: Option<EngineObject>) {
        match parent {
            Some(parent) => {
                self.scene.set_parent(object, Some(parent));
                // a child starts at the place of its parent
                let transform = self.scene.transform_mut(object);
                transform.position = Vec3::ZERO;
                transform.rotation = Vec3::ZERO;
                transform.scale = Vec3::ONE;
            }
            None => {
                let position = self.place_in_view(CREATE_DISTANCE);
                self.scene.transform_mut(object).position = position;
            }
        }
    }

    /// In the middle of the view. 2D objects are all at z 0.
    fn place_in_view(&self, distance: f32) -> Vec3 {
        let camera = &self.camera.view;
        if self.camera.is_flat() {
            return camera.transform.position.with_z(0.0);
        }
        camera.transform.position + camera.front() * distance
    }

    /// Moves the new object to the mouse.
    pub fn place_selection(&mut self, [near, far]: [Vec3; 2]) {
        let Some(object) = self.selection.object() else { return };
        self.scene.transform_mut(object).position = if self.camera.is_flat() {
            near.with_z(0.0)
        } else {
            near + (far - near).normalize_or_zero() * CREATE_DISTANCE
        };
    }

    /// `picture` is the key of a texture. None makes a white square.
    pub fn create_sprite(&mut self, picture: Option<&str>, parent: Option<EngineObject>) {
        let mut sprite = SpriteRender::default();
        let mut name = "Sprite";
        if let Some(key) = picture {
            let file = key.rsplit('/').next().unwrap_or(key);
            name = file.rsplit_once('.').map_or(file, |(name, _)| name);
            sprite.texture = Some(key.to_string());
            self.fit_sprite(&mut sprite);
        }
        let object = self.scene.create_engine_object(&self.scene.unique_name(name));
        self.scene.add_component(object, sprite);
        self.place_new(object, parent);
        *self.selection = Selection::Object(object);
    }

    pub fn create_light(&mut self, kind: LightKind, parent: Option<EngineObject>) {
        match kind {
            LightKind::Lamp(kind) => self.create_lamp(kind, parent),
            LightKind::Probe => {
                let name = self.scene.unique_name("Reflection Probe");
                let object = self.scene.create_engine_object(&name);
                self.scene.add_component(object, ReflectionProbe::default());
                self.place_new(object, parent);
                *self.selection = Selection::Object(object);
            }
        }
    }

    pub fn create_lamp(&mut self, kind: LampKind, parent: Option<EngineObject>) {
        let (name, lamp) = match kind {
            LampKind::Point => ("Lamp", Lamp::default()),
            LampKind::Spot => ("Spotlight", Lamp::spot()),
            LampKind::Sun => ("Directional Light", Lamp::sun()),
        };
        let object = self.scene.create_engine_object(&self.scene.unique_name(name));
        self.scene.add_component(object, lamp);
        self.place_new(object, parent);
        match kind {
            LampKind::Point => {}
            // it shines down
            LampKind::Spot => self.scene.transform_mut(object).rotation.x = -90.0,
            LampKind::Sun => {
                self.scene.transform_mut(object).rotation = Vec3::new(-50.0, -30.0, 0.0);
            }
        }
        *self.selection = Selection::Object(object);
    }

    pub fn create_camera(&mut self, kind: CameraKind, parent: Option<EngineObject>) {
        match kind {
            CameraKind::Camera => self.create_view_camera(parent),
            CameraKind::Portals => self.create_portals(parent),
        }
    }

    /// Sees the same as the Scene tab. The first one is the main camera, and the others are in
    /// a corner of the screen.
    fn create_view_camera(&mut self, parent: Option<EngineObject>) {
        self.scene.make_main_objects();
        let is_first = self.scene.main_camera().is_none();
        let mut camera = if is_first { ViewCamera::main() } else { ViewCamera::default() };
        if !is_first {
            camera.output.set_layout(Layout::Corner);
        }
        if self.camera.is_flat() {
            camera.projection = Projection::Orthographic;
            camera.size = self.camera.view.size;
        }
        let name = if is_first { "Main Camera" } else { "Camera" };
        let object = self.scene.create_engine_object(&self.scene.unique_name(name));
        self.scene.add_component(object, camera);
        self.place_new(object, parent);
        if parent.is_none() {
            let view = self.camera.view.view_matrix().inverse();
            let transform = self.scene.transform_mut(object);
            transform.position = view.w_axis.truncate();
            transform.set_local_rotation(Quat::from_mat4(&view));
        }
        *self.selection = Selection::Object(object);
    }

    /// Two windows side by side. Each one shows what is in front of the other one.
    fn create_portals(&mut self, parent: Option<EngineObject>) {
        let mut portals = Vec::new();
        for side in [-2.0, 2.0] {
            self.create_object(Some(Primitive::Cube), parent);
            let Some(object) = self.selection.object() else { return };
            self.scene.remove_component::<Collider>(object);
            let name = self.scene.unique_name("Portal");
            self.scene.rename(object, &name);
            let transform = self.scene.transform_mut(object);
            transform.position.x += side;
            transform.scale = Vec3::new(2.0, 3.0, 0.05);
            portals.push((object, name));
        }
        let names: Vec<_> = portals.iter().rev().map(|(_, name)| name.clone()).collect();
        for ((object, _), exit) in portals.into_iter().zip(names) {
            self.scene.add_component(object, Portal { exit });
        }
    }

    /// Gives the sprite the natural size of its picture.
    pub fn fit_sprite(&mut self, sprite: &mut SpriteRender) {
        let Some(key) = &sprite.texture else { return };
        match self.assets.texture(key) {
            Ok(texture) => sprite.fit_picture(texture.width(), texture.height()),
            Err(e) => self.requests.push(Request::Message(e.to_string())),
        }
    }

    /// Changes the order of the children, which is also their order in a UiLayout.
    pub fn move_child(&mut self, object: EngineObject, step: i32) {
        let Some(Parent::Object(parent)) = self.scene.transform(object).parent() else { return };
        let children = self.scene.children(parent);
        let Some(index) = children.iter().position(|child| *child == object) else { return };
        self.scene.set_child_index(object, index.saturating_add_signed(step as isize));
    }

    pub fn create_ui(&mut self, kind: UiKind, parent: Option<EngineObject>) {
        let blue = Vec4::new(0.20, 0.47, 0.90, 1.0);
        let dark = Vec4::new(0.06, 0.07, 0.09, 0.75);
        let size = match kind {
            UiKind::Text => Vec2::new(400.0, 50.0),
            UiKind::Image => Vec2::splat(128.0),
            UiKind::Button => Vec2::new(220.0, 56.0),
            UiKind::Panel => Vec2::new(480.0, 360.0),
            UiKind::Layout => Vec2::new(300.0, 360.0),
            UiKind::ProgressBar => Vec2::new(300.0, 24.0),
        };
        let object = self.scene.create_engine_object(&self.scene.unique_name(kind.name()));
        self.scene.set_parent(object, parent);
        let rect = RectTransform::new(Anchor::Center, Vec2::ZERO, size);
        self.scene.add_component(object, rect);
        let image = |color, rounding| UiImage { color, rounding, ..Default::default() };
        match kind {
            UiKind::Text => self.scene.add_component(object, UiText::default()),
            UiKind::Image => self.scene.add_component(object, UiImage::default()),
            UiKind::Button => {
                self.scene.add_component(object, image(blue, 8.0));
                let text = UiText { text: "Button".into(), size: 24.0, ..Default::default() };
                self.scene.add_component(object, text);
                self.scene.add_component(object, UiButton::default());
            }
            UiKind::Panel => self.scene.add_component(object, image(dark, 12.0)),
            UiKind::Layout => {
                self.scene.add_component(object, image(dark, 12.0));
                let layout = UiLayout {
                    cross_align: CrossAlign::Stretch,
                    ..UiLayout::new(UiLayoutKind::Column, 10.0, 20.0)
                };
                self.scene.add_component(object, layout);
            }
            UiKind::ProgressBar => {
                self.scene.add_component(object, image(dark, 6.0));
                let fill = self.scene.create_engine_object(&self.scene.unique_name("Fill"));
                self.scene.set_parent(fill, Some(object));
                let rect = RectTransform { anchor: Anchor::Stretch, ..Default::default() };
                self.scene.add_component(fill, rect);
                let green = Vec4::new(0.30, 0.78, 0.38, 1.0);
                self.scene.add_component(fill, UiImage { fill: 0.7, ..image(green, 6.0) });
            }
        }
        *self.selection = Selection::Object(object);
        // it does not show in the Scene tab
        self.game.open = Some(Tab::Game);
    }

    pub(super) fn add_objects(
        &mut self,
        objects: &[ObjectData],
        parent: Option<Parent>,
    ) -> Option<EngineObject> {
        let mut builder =
            Builder { engine: self.engine, registry: self.registry, assets: self.assets };
        builder.add(self.scene, objects, parent)
    }

    /// Adds a model file with its children and materials.
    pub fn add_model(&mut self, key: &str, parent: Option<EngineObject>) {
        let model = match self.assets.model(key) {
            Ok(model) => model,
            Err(e) => {
                self.requests.push(Request::Message(e.to_string()));
                return;
            }
        };
        let objects = model_objects(key, &model, self.assets);
        let Some(object) = self.add_objects(&objects, parent.map(Parent::Object)) else { return };
        *self.selection = Selection::Object(object);
        if parent.is_some() {
            return;
        }
        // the whole model must fit in the view
        self.scene.update_transforms();
        if let Some((middle, radius)) = find_bounds(self.scene, object) {
            let target = self.place_in_view(CREATE_DISTANCE.max(radius * 2.5));
            self.scene.transform_mut(object).position += target - middle;
        }
    }

    pub fn set_shader(&mut self, object: EngineObject, name: &str) {
        let shader = self.engine.shaders.iter().find(|shader| shader.name() == name).cloned();
        let material = self.scene.get_component_mut::<Material>(object);
        if let (Some(shader), Some(material)) = (shader, material) {
            material.set_shader(shader);
            *self.selection = Selection::Object(object);
        }
    }

    /// Adds the script of a file to an object.
    pub fn add_script(&mut self, object: EngineObject, key: &str) {
        if [LUA_EXTENSION, CSHARP_EXTENSION].contains(&extension_of(key)) {
            FileScripts::add_to(self.scene, object, FileScript::new(key));
            *self.selection = Selection::Object(object);
            return;
        }
        let names = structs_of(&self.assets.path_of(key));
        let script = self.registry.scripts().iter().find(|script| names.contains(&script.name));
        let Some(script) = script else {
            let text = format!("{key} has no script that is ready. See the Console");
            self.requests.push(Request::Message(text));
            return;
        };
        if !self.scene.component_types(object).contains(&script.type_id) {
            (script.add)(self.scene, object);
        }
        *self.selection = Selection::Object(object);
    }

    /// Copies an object with its components and its children.
    pub fn duplicate(&mut self, object: EngineObject) {
        let parent = self.scene.transform(object).parent();
        let objects = capture_object(self.scene, self.registry, self.assets, object);
        if let Some(copy) = self.add_objects(&objects, parent) {
            // there is one main camera
            if let Some(camera) = self.scene.get_component_mut::<ViewCamera>(copy) {
                camera.main = false;
            }
            *self.selection = Selection::Object(copy);
        }
    }

    pub fn delete(&mut self, object: EngineObject) {
        self.scene.destroy_engine_object(object);
        if self.selection.object().is_some_and(|selected| !self.scene.contains(selected)) {
            *self.selection = Selection::None;
        }
    }

    /// Moves the camera until the selection is in the middle of the view.
    pub fn focus_selection(&mut self) {
        if let Some(object) = self.selection.object() {
            focus(self.scene, self.camera, self.game, object);
        }
    }

    /// The selected camera, or the main one, then shows what the Scene tab shows.
    pub fn align_camera_with_view(&mut self) {
        let is_camera =
            |object: &EngineObject| self.scene.get_component::<ViewCamera>(*object).is_some();
        let selected = self.selection.object().filter(is_camera);
        let Some(object) = selected.or_else(|| self.scene.main_camera()) else {
            // the new one sees the same
            self.create_view_camera(None);
            return;
        };
        let view = &self.camera.view;
        let mut place = view.view_matrix().inverse();
        if self.camera.is_flat() {
            place.w_axis.z = self.scene.transform(object).world_matrix().w_axis.z;
            if let Some(camera) = self.scene.get_component_mut::<ViewCamera>(object) {
                camera.size = view.size;
            }
        }
        let parent = match self.scene.transform(object).parent() {
            Some(Parent::Object(parent)) => self.scene.transform(parent).world_matrix(),
            _ => Mat4::IDENTITY,
        };
        if parent.determinant() == 0.0 {
            return;
        }
        let (_, turn, _) = parent.to_scale_rotation_translation();
        let transform = self.scene.transform_mut(object);
        transform.position = parent.inverse().transform_point3(place.w_axis.truncate());
        transform.set_local_rotation(turn.inverse() * Quat::from_mat4(&place));
        *self.selection = Selection::Object(object);
    }

    /// The items of the GameObject menu and of the right click menus.
    pub fn draw_create_menu(&mut self, ui: &Ui, parent: Option<EngineObject>) {
        if ui.menu_item("Create Empty") {
            self.create_object(None, parent);
        }
        if let Some(_menu) = ui.begin_menu("3D Object") {
            for primitive in Primitive::ALL {
                if ui.menu_item(primitive.name()) {
                    self.create_object(Some(primitive), parent);
                }
            }
        }
        if let Some(_menu) = ui.begin_menu("2D Object")
            && ui.menu_item("Sprite")
        {
            self.create_sprite(None, parent);
        }
        if let Some(kind) = draw_light_menu(ui) {
            self.create_light(kind, parent);
        }
        if ui.menu_item("Audio Source") {
            self.create_sound(None, parent);
        }
        if let Some(effect) = draw_effects_menu(ui) {
            self.create_effect(effect, parent);
        }
        if let Some(kind) = draw_camera_menu(ui) {
            self.create_camera(kind, parent);
        }
        if let Some(kind) = UiKind::draw_menu(ui) {
            self.create_ui(kind, parent);
        }
    }
}

/// The objects of a model. The first one has the name of the file.
fn model_objects(key: &str, model: &Model, assets: &AssetLibrary) -> Vec<ObjectData> {
    let file = key.rsplit('/').next().unwrap_or(key);
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    let materials: Vec<_> = model
        .materials
        .iter()
        .map(|material| {
            model_material(material, |texture| assets.key_of_model_texture(key, texture))
        })
        .collect();
    let empty = |name: &str, parent| ObjectData { parent, ..ObjectData::new(name) };
    let set_part = |object: &mut ObjectData, part: ModelPart| {
        let mesh = model.meshes[part.mesh].name.clone();
        object.mesh = Some(MeshData::Model { path: key.to_string(), mesh });
        object.render = Some(true);
        let material = part.material.and_then(|index| materials.get(index)).cloned();
        object.material =
            Some(material.unwrap_or_else(|| MaterialData {
                shader: "Lit".into(),
                uniforms: BTreeMap::new(),
            }));
    };

    let mut objects = Vec::new();
    let one_root = model.nodes.iter().filter(|node| node.parent.is_none()).count() == 1;
    if !one_root {
        objects.push(empty(name, ParentData::None));
    }
    // where each node is in the list
    let mut places: Vec<usize> = Vec::with_capacity(model.nodes.len());
    for node in &model.nodes {
        let place = objects.len();
        let parent = match node.parent {
            Some(parent) => ParentData::Object(places[parent]),
            None if one_root => ParentData::None,
            None => ParentData::Object(0),
        };
        places.push(place);
        let node_name = if place == 0 { name } else { &node.name };
        let mut object = empty(node_name, parent);
        object.position = node.position;
        object.rotation = node.rotation;
        object.scale = node.scale;
        if let [part] = node.parts[..] {
            set_part(&mut object, part);
        }
        objects.push(object);
        // an object has one material, so more of them need children
        if node.parts.len() > 1 {
            for &part in &node.parts {
                let material = part.material.map(|index| model.materials[index].name.as_str());
                let mut child = empty(
                    &format!("{node_name} {}", material.unwrap_or("Part")),
                    ParentData::Object(place),
                );
                set_part(&mut child, part);
                objects.push(child);
            }
        }
    }
    objects
}

fn model_material(
    material: &ModelMaterial,
    key_of: impl Fn(&ModelTexture) -> String,
) -> MaterialData {
    let mut uniforms = BTreeMap::from([
        ("baseColor".to_string(), UniformData::Vec3(material.base_color)),
        ("metallic".to_string(), UniformData::Float(material.metallic)),
        ("roughness".to_string(), UniformData::Float(material.roughness)),
        ("emission".to_string(), UniformData::Vec3(material.emission)),
        ("alphaCutoff".to_string(), UniformData::Float(if material.cutout { 0.5 } else { 0.0 })),
    ]);
    for (name, switch, texture) in [
        ("baseMap", "hasBaseMap", &material.base_map),
        ("normalMap", "hasNormalMap", &material.normal_map),
        ("metallicMap", "hasMetallicMap", &material.metallic_map),
        ("roughnessMap", "hasRoughnessMap", &material.roughness_map),
        ("emissionMap", "hasEmissionMap", &material.emission_map),
    ] {
        if let Some(texture) = texture {
            uniforms.insert(name.to_string(), UniformData::Texture(Some(key_of(texture))));
            uniforms.insert(switch.to_string(), UniformData::Bool(true));
        }
    }
    MaterialData { shader: "Lit".into(), uniforms }
}
