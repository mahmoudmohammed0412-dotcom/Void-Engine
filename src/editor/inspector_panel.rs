use std::any::TypeId;
use std::rc::Rc;

use glam::{Vec2, Vec3};
use imgui::sys::{self, ImVec2};
use imgui::{Drag, Image, StyleColor, TextureId, Ui};

use super::actions::{fit_collider, has_collider};
use super::asset_files::name_in;
use super::code_editor::CodePlace;
use super::component_header::{self, ComponentHeader};
use super::component_list::{Addable, Part, PartKind};
use super::effects;
use super::hierarchy_panel::{self, accept_object};
use super::icons::{self, Icon};
use super::particles;
use super::physics_2d;
use super::prefabs;
use super::project_panel::accept_asset;
use super::script_files::find_script;
use super::sounds;
use super::style::{self, px};
use super::{EditorContext, EditorPanel, Request, Selection, motion, widgets};
use VOID::assets::AssetKind;
use VOID::audio::AudioSource;
use VOID::camera::{CameraOutput, CameraPictures, Layout, Projection, ViewCamera, ViewTarget};
use VOID::component::{Material, Mesh, MeshRender, MeshSource, Parent, ScriptContext, Transform};
use VOID::ecs::{Background, EngineObject, Scene};
use VOID::geometry::Primitive;
use VOID::imgui::{symbols, text_box, visual};
use VOID::lamp::{Lamp, LampKind};
use VOID::particle::ParticleSystem;
use VOID::physics::{Collider, Collider2D, ColliderShape, Rigidbody, Rigidbody2D};
use VOID::reflect::FieldValue;
use VOID::render::{Effects, ReflectionProbe, ScreenEffect};
use VOID::scene_file::{Builder, ComponentCopy};
use VOID::scripting::{FileScript, FileScripts, FileState, has_component, script_name};
use VOID::shader::UniformValue;
use VOID::skybox::{sky_choices, sky_side};
use VOID::sprite::SpriteRender;
use VOID::ui::{
    Align, Anchor, ButtonAction, CrossAlign, LayoutAlign, RectTransform, UiButton, UiImage,
    UiLayout, UiLayoutKind, UiText, is_arranged,
};
use VOID::vfx::{EffectPart, EffectPlayer};
use VOID::view::Portal;

/// Shows and changes everything about the selection.
#[derive(Default)]
pub(super) struct InspectorPanel {
    /// The name being typed. It is applied when the text box is left.
    name: Option<(EngineObject, String)>,
    /// From the menu of a component.
    copied: Option<ComponentCopy>,
    /// In the "Add Component" menu.
    search: String,
}

/// What the menu of a component does, after all components are drawn.
enum Action {
    Reset,
    Copy,
    Paste,
    Move(usize, usize),
    Remove,
}

/// A part of the light or the camera. The widgets are drawn while the result is alive.
fn section<'ui>(ui: &'ui Ui, icon: Icon, name: &str) -> Option<impl Sized + 'ui> {
    ui.dummy([0.0, px(1.0)]);
    let id = ui.push_id(name);
    let header = ComponentHeader { icon, name, enabled: None, has_menu: false, index: None };
    if !header.draw(ui).open {
        component_header::no_body(ui);
        return None;
    }
    Some((component_header::body(ui), id))
}

fn draw_transform(ui: &Ui, transform: &mut Transform) {
    widgets::vec3(ui, "Position", &mut transform.position, 0.0, 0.05);
    widgets::vec3(ui, "Rotation", &mut transform.rotation, 0.0, 0.5);
    widgets::vec3(ui, "Scale", &mut transform.scale, 1.0, 0.02);
}

fn draw_part(ui: &Ui, ctx: &mut EditorContext, object: EngineObject, part: &Part) {
    let type_id = match part.kind {
        PartKind::Type(type_id) => type_id,
        PartKind::File => {
            let scripts = ctx.scene.get_component::<FileScripts>(object);
            if let Some(script) = scripts.and_then(|scripts| scripts.find(&part.key)).cloned() {
                draw_file_script(ui, ctx, object, &script);
            }
            return;
        }
        PartKind::Missing => {
            ui.text_colored(style::get().colors.error.array(), "It is missing, see the Console");
            ui.text_disabled("Its values are kept");
            return;
        }
    };
    if type_id == TypeId::of::<Mesh>() {
        draw_mesh(ui, ctx, object);
    } else if type_id == TypeId::of::<MeshRender>() {
        draw_mesh_render(ui, ctx, object);
    } else if type_id == TypeId::of::<Material>() {
        draw_material(ui, ctx, object);
    } else if type_id == TypeId::of::<SpriteRender>() {
        draw_sprite(ui, ctx, object);
    } else if type_id == TypeId::of::<Lamp>() {
        draw_lamp(ui, ctx, object);
    } else if type_id == TypeId::of::<AudioSource>() {
        sounds::draw_audio_source(ui, ctx, object);
    } else if type_id == TypeId::of::<ParticleSystem>() {
        particles::draw_particle_system(ui, ctx, object);
    } else if type_id == TypeId::of::<EffectPlayer>() {
        effects::draw_effect_player(ui, ctx, object);
    } else if type_id == TypeId::of::<EffectPart>() {
        effects::draw_effect_part(ui, ctx, object);
    } else if type_id == TypeId::of::<ViewCamera>() {
        draw_view_camera(ui, ctx, object);
    } else if type_id == TypeId::of::<Portal>() {
        draw_portal(ui, ctx, object);
    } else if type_id == TypeId::of::<ReflectionProbe>() {
        draw_reflection_probe(ui, ctx, object);
    } else if type_id == TypeId::of::<ScreenEffect>() {
        draw_screen_effect(ui, ctx, object);
    } else if type_id == TypeId::of::<Collider>() {
        draw_collider(ui, ctx, object);
    } else if type_id == TypeId::of::<Rigidbody>() {
        draw_rigidbody(ui, ctx, object);
    } else if type_id == TypeId::of::<Collider2D>() {
        physics_2d::draw_collider(ui, ctx, object);
    } else if type_id == TypeId::of::<Rigidbody2D>() {
        physics_2d::draw_rigidbody(ui, ctx, object);
    } else if type_id == TypeId::of::<RectTransform>() {
        draw_rect(ui, ctx, object);
    } else if type_id == TypeId::of::<UiLayout>() {
        draw_layout(ui, ctx, object);
    } else if type_id == TypeId::of::<UiImage>() {
        draw_image(ui, ctx, object);
    } else if type_id == TypeId::of::<UiText>() {
        draw_text(ui, ctx, object);
    } else if type_id == TypeId::of::<UiButton>() {
        draw_button(ui, ctx, object);
    } else {
        draw_script(ui, ctx, object, type_id);
    }
}

impl InspectorPanel {
    fn draw_object(&mut self, ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
        self.draw_name(ui, ctx, object);
        prefabs::draw_link(ui, ctx, object);
        draw_layer(ui, ctx, object);
        ui.dummy([0.0, px(2.0)]);

        let parts = Part::all_of(ctx, object);
        let mut action = None;
        // an element on the screen has no place in the world
        if ctx.scene.get_component::<RectTransform>(object).is_none() {
            action = self.draw_transform(ui, ctx, object);
        }
        for (index, part) in parts.iter().enumerate() {
            let _id = ui.push_id(&part.key);
            let name = widgets::display_name(part.name());
            let header = ComponentHeader {
                icon: part.icon(),
                name: &name,
                enabled: part.enabled(ctx, object),
                has_menu: true,
                index: Some(index),
            };
            let events = header.draw(ui);
            if let Some(enabled) = events.enabled {
                part.set_enabled(ctx, object, enabled);
            }
            if let Some(from) = events.dropped {
                action = Some((None, Action::Move(from, index)));
            }
            if let Some(picked) = self.draw_menu(ui, ctx, part, index, parts.len()) {
                action = Some((Some(part), picked));
            }
            if events.open {
                let _body = component_header::body(ui);
                draw_part(ui, ctx, object, part);
                ui.dummy([0.0, px(3.0)]);
            } else {
                component_header::no_body(ui);
            }
        }
        ui.dummy([0.0, px(6.0)]);
        self.draw_add_component(ui, ctx, object);

        // the selection or the scene can change while the components are drawn
        if let Some((part, action)) = action
            && ctx.scene.contains(object)
        {
            self.apply(ctx, object, part, action);
        }
    }

    fn draw_transform<'a>(
        &mut self,
        ui: &Ui,
        ctx: &mut EditorContext,
        object: EngineObject,
    ) -> Option<(Option<&'a Part>, Action)> {
        const NAME: &str = "Transform";
        let _id = ui.push_id(NAME);
        let header = ComponentHeader {
            icon: Icon::Transform,
            name: NAME,
            enabled: None,
            has_menu: true,
            index: None,
        };
        let open = header.draw(ui).open;
        let mut action = None;
        let fade = motion::popup(ui, component_header::MENU);
        if let Some(_popup) = ui.begin_popup(component_header::MENU) {
            if ui.menu_item("Reset") {
                action = Some(Action::Reset);
            }
            ui.separator();
            if ui.menu_item("Copy") {
                action = Some(Action::Copy);
            }
            if let Some(name) = self.paste_name(ctx, NAME, object)
                && ui.menu_item(name)
            {
                action = Some(Action::Paste);
            }
        }
        fade.pop();
        if open {
            let _body = component_header::body(ui);
            draw_transform(ui, ctx.scene.transform_mut(object));
            ui.dummy([0.0, px(3.0)]);
        } else {
            component_header::no_body(ui);
        }
        action.map(|action| (None, action))
    }

    /// What pasting does here. None when nothing can be pasted.
    fn paste_name(&self, ctx: &EditorContext, key: &str, object: EngineObject) -> Option<String> {
        let copied = self.copied.as_ref()?;
        let name = widgets::display_name(script_name(copied.name()));
        if copied.name() == key {
            return Some("Paste Values".to_string());
        }
        let scripts = ctx.scene.get_component::<FileScripts>(object);
        let exists = copied.name() == "Transform"
            || ctx.scene.component_names(object).contains(&copied.name())
            || scripts.is_some_and(|scripts| scripts.find(copied.name()).is_some());
        (!exists).then(|| format!("Paste {name} as New"))
    }

    fn draw_menu(
        &self,
        ui: &Ui,
        ctx: &EditorContext,
        part: &Part,
        index: usize,
        count: usize,
    ) -> Option<Action> {
        let _fade = motion::popup(ui, component_header::MENU);
        let object = ctx.selection.object()?;
        let _popup = ui.begin_popup(component_header::MENU)?;
        let mut action = None;
        // a running script keeps its own values
        let can_change = !(part.is_script() && ctx.scene.is_playing());
        let is_missing = part.kind == PartKind::Missing;
        if ui.menu_item_config("Reset").enabled(can_change && !is_missing).build() {
            action = Some(Action::Reset);
        }
        ui.separator();
        if ui.menu_item("Copy") {
            action = Some(Action::Copy);
        }
        match self.paste_name(ctx, &part.key, object) {
            Some(name) => {
                if ui.menu_item_config(name).enabled(can_change).build() {
                    action = Some(Action::Paste);
                }
            }
            None => _ = ui.menu_item_config("Paste").enabled(false).build(),
        }
        ui.separator();
        if ui.menu_item_config("Move Up").enabled(index > 0).build() {
            action = Some(Action::Move(index, index - 1));
        }
        if ui.menu_item_config("Move Down").enabled(index + 1 < count).build() {
            action = Some(Action::Move(index, index + 1));
        }
        ui.separator();
        if ui.menu_item("Remove") {
            action = Some(Action::Remove);
        }
        action
    }

    /// Without a `part` it is about the Transform.
    fn apply(
        &mut self,
        ctx: &mut EditorContext,
        object: EngineObject,
        part: Option<&Part>,
        action: Action,
    ) {
        match (action, part) {
            (Action::Reset, Some(part)) => part.reset(ctx, object),
            (Action::Reset, None) => {
                let transform = ctx.scene.transform_mut(object);
                transform.position = Vec3::ZERO;
                transform.rotation = Vec3::ZERO;
                transform.scale = Vec3::ONE;
            }
            (Action::Copy, part) => {
                let name = part.map_or("Transform", |part| &part.key);
                self.copied = ComponentCopy::new(ctx.scene, ctx.registry, ctx.assets, object, name);
            }
            (Action::Paste, _) => {
                let Some(copied) = &self.copied else { return };
                let mut builder =
                    Builder { engine: ctx.engine, registry: ctx.registry, assets: ctx.assets };
                copied.paste(&mut builder, ctx.scene, object);
            }
            (Action::Move(from, to), _) => Part::move_to(ctx, object, from, to),
            (Action::Remove, Some(part)) => part.remove(ctx, object),
            (Action::Remove, None) => {}
        }
    }

    /// Everything that can be added. Typing searches in all of it.
    fn draw_add_component(&mut self, ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
        const MENU: &str = "add component";
        let width = ui.content_region_avail()[0];
        let button = (width - px(24.0)).min(px(230.0));
        let x = ui.cursor_pos()[0] + ((width - button) / 2.0).floor();
        ui.set_cursor_pos([x, ui.cursor_pos()[1]]);
        let [left, _] = ui.cursor_screen_pos();
        if ui.button_with_size(format!("{}  Add Component", symbols::ADD), [button, px(26.0)]) {
            self.search.clear();
            ui.open_popup(MENU);
        }
        let (top, bottom) = (ui.item_rect_min()[1] - px(2.0), ui.item_rect_max()[1] + px(2.0));
        let _fade = motion::popup(ui, MENU);
        // it opens to the side with more space
        let is_above = bottom > ui.io().display_size[1] / 2.0;
        let (y, pivot) = if is_above { (top, 1.0) } else { (bottom, 0.0) };
        unsafe {
            let (place, pivot) = (ImVec2::new(left, y), ImVec2::new(0.0, pivot));
            sys::igSetNextWindowPos(place, sys::ImGuiCond_Always as i32, pivot);
        }
        let Some(_popup) = ui.begin_popup(MENU) else { return };
        if ui.is_window_appearing() {
            ui.set_keyboard_focus_here();
        }
        ui.set_next_item_width(button - px(16.0));
        let enter = text_box(ui, &mut self.search, |ui, search| {
            let hint = format!("{}  Search", symbols::SEARCH);
            ui.input_text("##search", search).hint(hint).enter_returns_true(true).build()
        });
        ui.separator();

        let all = Addable::all_for(ctx, object);
        let item = |addable: &Addable| {
            let start = ui.cursor_screen_pos()[0];
            let name = widgets::display_name(addable.part.name());
            let label = icons::label(ui, &name, &addable.part.key);
            let enabled = addable.can_add();
            let picked = ui.menu_item_config(label).enabled(enabled).build();
            if let Some(reason) = addable.blocked
                && ui.is_item_hovered_with_flags(imgui::ItemHoveredFlags::ALLOW_WHEN_DISABLED)
            {
                ui.tooltip_text(reason);
            }
            let alpha = if enabled { 1.0 } else { 0.4 };
            icons::draw_at(ui, addable.part.icon(), start, alpha);
            picked
        };
        let search = self.search.to_lowercase().replace(' ', "");
        let mut picked = None;
        if search.is_empty() {
            for addable in all.iter().filter(|addable| addable.group.is_empty()) {
                if item(addable) {
                    picked = Some(addable);
                }
            }
            ui.separator();
            for group in ["UI", "Scripts"] {
                let Some(_menu) = ui.begin_menu(group) else { continue };
                for addable in all.iter().filter(|addable| addable.group == group) {
                    if item(addable) {
                        picked = Some(addable);
                    }
                }
            }
        } else {
            let found: Vec<_> = all
                .iter()
                .filter(|addable| addable.part.name().to_lowercase().contains(&search))
                .collect();
            for addable in &found {
                if item(addable) {
                    picked = Some(addable);
                }
            }
            if found.is_empty() {
                ui.text_disabled("Nothing has this name");
            }
            // Enter takes the first one
            if enter && picked.is_none() {
                picked = found.into_iter().find(|addable| addable.can_add());
            }
        }
        if let Some(picked) = picked {
            picked.add(ctx, object);
            ui.close_current_popup();
        }
    }

    fn draw_name(&mut self, ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
        let mut active = ctx.scene.is_active(object);
        if ui.checkbox("##active", &mut active) {
            ctx.scene.set_active(object, active);
        }
        widgets::help(ui, "Show or hide this object");
        ui.same_line();
        ui.set_next_item_width(-1.0);

        // an edit of another object is finished
        if self.name.as_ref().is_some_and(|(other, _)| *other != object) {
            self.name = None;
        }
        let mut name =
            self.name.take().map_or_else(|| ctx.scene.name(object).to_string(), |(_, name)| name);
        // the id has the object, so a new selection does not reuse the text box
        text_box(ui, &mut name, |ui, name| {
            ui.input_text(format!("##name{}", object.id()), name).build()
        });
        if ui.is_item_active() {
            self.name = Some((object, name));
        } else if ui.is_item_deactivated_after_edit() {
            ctx.scene.rename(object, &name);
        }
    }
}

fn draw_layer(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let names: Vec<_> = (0..CameraOutput::LAYERS).map(|layer| format!("Layer {layer}")).collect();
    let options: Vec<_> = names.iter().map(String::as_str).collect();
    let current = options[usize::from(ctx.scene.layer(object))];
    let picked = widgets::combo(ui, "Layer", current, &options);
    widgets::help(ui, "Each camera chooses the layers it sees. The children change too");
    if let Some(layer) = picked {
        ctx.scene.set_layer_of_all(object, layer as u8);
    }
}

/// The keys of the pictures that the cameras of the scene draw.
fn camera_textures(scene: &Scene) -> Vec<String> {
    let cameras = scene.components_of::<ViewCamera>();
    let names = cameras.filter(|(_, camera)| camera.target == ViewTarget::Texture);
    let mut keys: Vec<_> = names.map(|(_, camera)| CameraPictures::key(&camera.texture)).collect();
    keys.sort();
    keys.dedup();
    keys
}

/// `Models/car/car.fbx` and `Body` become `car.fbx: Body`.
fn model_mesh_name(path: &str, mesh: &str) -> String {
    format!("{}: {mesh}", path.rsplit('/').next().unwrap_or(path))
}

/// The bool that says if a texture is used, such as `hasBaseMap` for `baseMap`.
fn texture_switch(name: &str) -> String {
    if name == "texture_diffuse1" {
        return "hasTexture".to_string();
    }
    let (first, rest) = name.split_at(name.chars().next().map_or(0, char::len_utf8));
    format!("has{}{rest}", first.to_uppercase())
}

fn draw_mesh(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(mesh) = ctx.scene.get_component::<Mesh>(object) else { return };
    let current = mesh.primitive();
    let source = mesh.source().clone();
    let vertices = mesh.geometry().vertex.len();
    let triangles = mesh.indices().len() / 3;

    // the shapes, then the meshes of the models that were used
    let mut names: Vec<_> = Primitive::ALL.iter().map(|shape| shape.name().to_string()).collect();
    let mut models = Vec::new();
    for (key, model) in ctx.assets.loaded_models() {
        for (index, mesh) in model.meshes.iter().enumerate() {
            names.push(model_mesh_name(key, &mesh.name));
            models.push((key.to_string(), model.clone(), index));
        }
    }
    let shown = match &source {
        MeshSource::Custom => "Custom".to_string(),
        MeshSource::Primitive(primitive) => primitive.name().to_string(),
        MeshSource::Model { path, mesh } => model_mesh_name(path, mesh),
    };
    let options: Vec<_> = names.iter().map(String::as_str).collect();
    let mut changed = None;
    // the same shape again would lose its settings
    if let Some(index) =
        widgets::combo(ui, "Mesh", &shown, &options).filter(|index| names[*index] != shown)
    {
        match Primitive::ALL.get(index) {
            Some(primitive) => changed = Some(*primitive),
            None => {
                let (key, model, mesh) = &models[index - Primitive::ALL.len()];
                let mesh = Mesh::from_model(key, &model.meshes[*mesh]);
                ctx.scene.add_component(object, mesh);
                return;
            }
        }
    }

    if changed.is_none()
        && let Some(mut primitive) = current
    {
        const MAX: f32 = 1000.0;
        let edited = match &mut primitive {
            Primitive::Cube => false,
            Primitive::Sphere { radius, segments, rings } => {
                widgets::float(ui, "Radius", radius, 0.01, MAX, 0.01)
                    | widgets::count(ui, "Segments", segments, 3, 200)
                    | widgets::count(ui, "Rings", rings, 2, 200)
            }
            Primitive::Capsule { radius, height, segments, rings } => {
                widgets::float(ui, "Radius", radius, 0.01, MAX, 0.01)
                    | widgets::float(ui, "Height", height, 0.0, MAX, 0.01)
                    | widgets::count(ui, "Segments", segments, 3, 200)
                    | widgets::count(ui, "Rings", rings, 1, 100)
            }
            Primitive::Plane { size, segments } => {
                widgets::float(ui, "Size", size, 0.01, MAX, 0.05)
                    | widgets::count(ui, "Segments", segments, 1, 200)
            }
        };
        changed = edited.then_some(primitive);
    }
    if let Some(primitive) = changed {
        ctx.scene.add_component(object, Mesh::from_primitive(primitive));
    }
    ui.text_disabled(format!("{vertices} vertices, {triangles} triangles"));
}

fn draw_material(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let shaders: Vec<_> = ctx.engine.shaders.iter().cloned().collect();
    let names: Vec<_> = shaders.iter().map(|shader| shader.name()).collect();
    let cameras = camera_textures(ctx.scene);
    let Some(material) = ctx.scene.get_component_mut::<Material>(object) else { return };

    let current = material.shader().name().to_string();
    if let Some(index) = widgets::combo(ui, "Shader", &current, &names) {
        material.set_shader(shaders[index].clone());
    }
    if let Some((key, AssetKind::Shader)) = accept_asset(ui, ctx.assets)
        && let Some(shader) = shaders.iter().find(|shader| shader.name() == key)
    {
        material.set_shader(shader.clone());
    }
    if let Some(error) = material.shader().error() {
        let _red = ui.push_style_color(StyleColor::Text, style::get().colors.error.array());
        ui.text_wrapped(error.trim_end());
    }
    if ctx.assets.path_of(&current).is_file() && ui.button_with_size("Edit Shader", [-1.0, 0.0]) {
        let place = CodePlace::start_of(ctx.assets.path_of(&current));
        ctx.requests.push(Request::Edit(place));
    }

    let properties: Vec<_> = material
        .properties()
        // the compiler removes the uniforms that the shader does not use
        .filter(|(name, _)| material.shader().has_uniform(name))
        .filter(|(name, _)| !ctx.engine.globals.provides(name))
        // picking a texture sets these
        .filter(|(name, _)| !(name.starts_with("has") && name.ends_with("Map")))
        .map(|(name, value)| (name.to_string(), value.cloned()))
        .collect();
    for (name, value) in properties {
        let changed = match value {
            None | Some(UniformValue::Texture(_)) => {
                let texture = match value {
                    Some(UniformValue::Texture(texture)) => Some(texture),
                    _ => None,
                };
                let picked = draw_texture(ui, ctx.assets, &cameras, &name, texture.as_ref());
                picked.map(|(texture, is_set)| {
                    let switch = texture_switch(&name);
                    if matches!(material.get_uniform(&switch), Some(UniformValue::Bool(_))) {
                        material.set_uniform(&switch, is_set);
                    }
                    UniformValue::Texture(texture)
                })
            }
            Some(value) => draw_uniform(ui, &name, value),
        };
        if let Some(value) = changed {
            material.set_uniform(&name, value);
        }
    }
}

/// Returns the new value when the user changed it.
fn draw_uniform(ui: &Ui, name: &str, value: UniformValue) -> Option<UniformValue> {
    let lower = name.to_lowercase();
    let is_color = lower.contains("color") || lower == "emission";
    let array = |values: &mut [f32]| {
        widgets::label(ui, name);
        Drag::new(format!("##{name}")).speed(0.01).build_array(ui, values)
    };
    match value {
        UniformValue::Float(mut value) => {
            let changed = if ["metallic", "roughness", "alphacutoff"].contains(&lower.as_str()) {
                widgets::slider(ui, name, &mut value)
            } else {
                widgets::number(ui, name, &mut value, 0.01)
            };
            changed.then_some(value.into())
        }
        UniformValue::Int(mut value) => widgets::int(ui, name, &mut value).then_some(value.into()),
        UniformValue::Bool(mut value) => {
            widgets::checkbox(ui, name, &mut value).then_some(value.into())
        }
        UniformValue::Vec2(mut value) => {
            widgets::vec2(ui, name, &mut value, 0.01).then_some(value.into())
        }
        UniformValue::Vec4(mut value) if is_color => {
            widgets::color4(ui, name, &mut value).then_some(value.into())
        }
        UniformValue::Vec3(mut value) if is_color => {
            widgets::color(ui, name, &mut value).then_some(value.into())
        }
        UniformValue::Vec3(mut value) => {
            widgets::vec3(ui, name, &mut value, 0.0, 0.05).then_some(value.into())
        }
        UniformValue::Vec4(mut value) => array(value.as_mut()).then_some(value.into()),
        UniformValue::Mat4(_) | UniformValue::Texture(_) | UniformValue::Cubemap(_) => None,
    }
}

type SharedTexture = Rc<VOID::texture::Texture>;

/// Returns the picked texture, and false when it is "None".
fn draw_texture(
    ui: &Ui,
    assets: &mut VOID::assets::AssetLibrary,
    cameras: &[String],
    name: &str,
    texture: Option<&SharedTexture>,
) -> Option<(SharedTexture, bool)> {
    let shown = texture.filter(|texture| !assets.is_white(texture));
    let current = match shown {
        Some(texture) => assets.key_of_texture(texture).unwrap_or("Custom").to_string(),
        None => "None".to_string(),
    };
    let mut files = assets.files_of(AssetKind::Texture);
    files.extend_from_slice(cameras);
    let options: Vec<_> = std::iter::once("None").chain(files.iter().map(String::as_str)).collect();
    let picked = widgets::combo(ui, name, &current, &options);
    let mut dropped = accept_asset(ui, assets);
    if let Some(texture) = shown {
        widgets::label(ui, "");
        // pictures are loaded upside down for OpenGL
        Image::new(TextureId::new(texture.id() as usize), [px(64.0); 2])
            .uv0([0.0, 1.0])
            .uv1([1.0, 0.0])
            .build(ui);
        dropped = dropped.or_else(|| accept_asset(ui, assets));
    }
    let dropped = dropped
        .filter(|(_, kind)| *kind == AssetKind::Texture)
        .and_then(|(key, _)| options.iter().position(|option| *option == key));
    match dropped.or(picked)? {
        0 => Some((assets.white(), false)),
        index => match assets.texture(options[index]) {
            Ok(texture) => Some((texture, true)),
            Err(e) => {
                report!(Error, "{e}");
                None
            }
        },
    }
}

fn draw_collider(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    const MAX: f32 = 1000.0;
    let fitted = fit_collider(ctx.scene, object);
    let has_mesh = ctx.scene.get_component::<Mesh>(object).is_some();
    let Some(collider) = ctx.scene.get_component_mut::<Collider>(object) else { return };

    let names = ColliderShape::ALL.map(ColliderShape::name);
    let current = collider.shape.name();
    if let Some(index) = widgets::combo(ui, "Shape", current, &names)
        && names[index] != current
    {
        collider.shape = ColliderShape::ALL[index];
        // the best size is known when it is the natural shape of the mesh
        if fitted.shape.name() == names[index] {
            (collider.shape, collider.center) = (fitted.shape, fitted.center);
        }
    }
    match &mut collider.shape {
        ColliderShape::Box { size } => {
            widgets::vec3(ui, "Size", size, 1.0, 0.02);
        }
        ColliderShape::Sphere { radius } => {
            widgets::float(ui, "Radius", radius, 0.01, MAX, 0.01);
        }
        ColliderShape::Capsule { radius, height } => {
            widgets::float(ui, "Radius", radius, 0.01, MAX, 0.01);
            widgets::float(ui, "Height", height, 0.0, MAX, 0.01);
        }
        ColliderShape::Mesh if !has_mesh => ui.text_disabled("this object has no Mesh"),
        ColliderShape::Mesh => {}
    }
    if collider.shape != ColliderShape::Mesh {
        widgets::vec3(ui, "Center", &mut collider.center, 0.0, 0.02);
    }
    widgets::checkbox(ui, "Is Trigger", &mut collider.is_trigger);
    widgets::float(ui, "Friction", &mut collider.friction, 0.0, 10.0, 0.01);
    widgets::float(ui, "Bounciness", &mut collider.bounciness, 0.0, 1.0, 0.01);
    let fit = if has_mesh { "Fit to mesh" } else { "Fit to object" };
    if ui.button_with_size(fit, [-1.0, 0.0]) {
        (collider.shape, collider.center) = (fitted.shape, fitted.center);
    }
    physics_2d::draw_convert(ui, ctx, object);
}

fn draw_rigidbody(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let collides = has_collider(ctx.scene, object);
    let Some(body) = ctx.scene.get_component_mut::<Rigidbody>(object) else { return };
    widgets::float(ui, "Mass", &mut body.mass, 0.001, 100_000.0, 0.02);
    widgets::float(ui, "Drag", &mut body.drag, 0.0, 100.0, 0.01);
    widgets::float(ui, "Angular Drag", &mut body.angular_drag, 0.0, 100.0, 0.01);
    widgets::checkbox(ui, "Use Gravity", &mut body.use_gravity);
    widgets::checkbox(ui, "Is Kinematic", &mut body.is_kinematic);
    widgets::checkbox(ui, "Continuous", &mut body.continuous);
    let mut flat = body.is_flat();
    if widgets::checkbox(ui, "2D", &mut flat) {
        body.set_flat(flat);
    }
    widgets::help(ui, "Stays at its z position and only turns around z");
    widgets::axes(ui, "Freeze Move", &mut body.freeze_position);
    widgets::axes(ui, "Freeze Turn", &mut body.freeze_rotation);
    widgets::vec3(ui, "Velocity", &mut body.velocity, 0.0, 0.05);
    if !collides {
        ui.text_colored(
            style::get().colors.warning.array(),
            "add a Collider, or it falls through all",
        );
    }
    // the collider has the same button
    if ctx.scene.get_component::<Collider>(object).is_none() {
        physics_2d::draw_convert(ui, ctx, object);
    }
}

fn draw_rect(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let arranged = is_arranged(ctx.scene, object);
    let in_grid = match ctx.scene.transform(object).parent() {
        Some(Parent::Object(parent)) => {
            let layout = ctx.scene.get_component::<UiLayout>(parent);
            layout.is_some_and(|layout| layout.kind == UiLayoutKind::Grid)
        }
        _ => false,
    };
    let has_layout = ctx.scene.get_component::<UiLayout>(object).is_some();
    let can_fit = has_layout || ctx.scene.get_component::<UiText>(object).is_some();
    let Some(rect) = ctx.scene.get_component_mut::<RectTransform>(object) else { return };
    let names = Anchor::ALL.map(Anchor::name);
    if let Some(index) = widgets::combo(ui, "Anchor", rect.anchor.name(), &names) {
        rect.anchor = Anchor::ALL[index];
    }
    widgets::help(ui, "The side it stays at when the window has another size");
    if rect.anchor == Anchor::Stretch {
        ui.text_disabled("fills its parent");
        return;
    }
    if arranged {
        ui.text_disabled("the layout above it gives the position");
        if !in_grid {
            widgets::float(ui, "Grow", &mut rect.grow, 0.0, 100.0, 0.02);
            widgets::help(ui, "Its part of the free space. 0 keeps the size");
        }
    } else {
        widgets::vec2(ui, "Position", &mut rect.position, 1.0);
    }
    if can_fit {
        widgets::checkbox(ui, "Fit", &mut rect.fit);
        let content = if has_layout { "what is in it" } else { "its text" };
        widgets::help(ui, &format!("As big as {content}"));
    }
    if !(can_fit && rect.fit) {
        widgets::vec2(ui, "Size", &mut rect.size, 1.0);
    }
}

fn draw_layout(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(layout) = ctx.scene.get_component_mut::<UiLayout>(object) else { return };
    let kinds = UiLayoutKind::ALL.map(UiLayoutKind::name);
    if let Some(index) = widgets::combo(ui, "Kind", layout.kind.name(), &kinds) {
        layout.kind = UiLayoutKind::ALL[index];
    }
    if layout.kind == UiLayoutKind::Grid {
        widgets::count(ui, "Columns", &mut layout.columns, 1, UiLayout::MAX_COLUMNS);
    }
    widgets::float(ui, "Spacing", &mut layout.spacing, 0.0, 1000.0, 0.5);
    widgets::float(ui, "Padding", &mut layout.padding, 0.0, 1000.0, 0.5);
    let aligns = LayoutAlign::ALL.map(LayoutAlign::name);
    if let Some(index) = widgets::combo(ui, "Align", layout.align.name(), &aligns) {
        layout.align = LayoutAlign::ALL[index];
    }
    widgets::help(ui, "Along the layout: a row goes to the right, a column goes down");
    let aligns = CrossAlign::ALL.map(CrossAlign::name);
    if let Some(index) = widgets::combo(ui, "Cross Align", layout.cross_align.name(), &aligns) {
        layout.cross_align = CrossAlign::ALL[index];
    }
    widgets::help(ui, "Across the layout. Stretch makes the elements as big as the layout");
}

/// A box for a picture file. Returns the new one, when it changed.
pub(super) fn draw_picture(
    ui: &Ui,
    ctx: &mut EditorContext,
    current: Option<&str>,
) -> Option<Option<String>> {
    let mut files = ctx.assets.files_of(AssetKind::Texture);
    files.extend(camera_textures(ctx.scene));
    let options: Vec<_> = std::iter::once("None").chain(files.iter().map(String::as_str)).collect();
    let picked = widgets::combo(ui, "Texture", current.unwrap_or("None"), &options);
    if let Some((key, AssetKind::Texture)) = accept_asset(ui, ctx.assets) {
        return Some(Some(key));
    }
    picked.map(|index| (index > 0).then(|| options[index].to_string()))
}

fn draw_lamp(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(lamp) = ctx.scene.get_component_mut::<Lamp>(object) else { return };
    let kinds = LampKind::ALL.map(LampKind::name);
    if let Some(index) = widgets::combo(ui, "Kind", lamp.kind.name(), &kinds) {
        lamp.kind = LampKind::ALL[index];
    }
    widgets::color(ui, "Color", &mut lamp.color);
    widgets::float(ui, "Intensity", &mut lamp.intensity, 0.0, 100.0, 0.02);
    if lamp.kind == LampKind::Sun {
        widgets::float(ui, "Shadows", &mut lamp.shadow_strength, 0.0, 1.0, 0.01);
        widgets::help(ui, "How dark the shadows are, 0 is none");
        widgets::checkbox(ui, "From Position", &mut lamp.from_position);
        widgets::help(
            ui,
            "On: it shines from its place to the middle of the world.\n\
                 Off: it shines where it looks, so rotate it",
        );
        if ctx.scene.sun().is_some_and(|sun| sun != object) {
            ui.text_disabled("another directional light is on,\nonly the first one works");
        }
        return;
    }
    widgets::float(ui, "Range", &mut lamp.range, 0.0, 10_000.0, 0.05);
    widgets::help(ui, "Nothing farther away gets light");
    if lamp.kind == LampKind::Spot {
        widgets::float(ui, "Angle", &mut lamp.angle, 1.0, Lamp::MAX_ANGLE, 0.5);
        widgets::float(ui, "Softness", &mut lamp.softness, 0.0, 1.0, 0.01);
        widgets::help(ui, "How much of the cone fades out to its edge");
        widgets::float(ui, "Shadows", &mut lamp.shadow_strength, 0.0, 1.0, 0.01);
        widgets::help(
            ui,
            "How dark the shadows are, 0 is none.\n\
                 The 8 spotlights nearest to the camera have shadows",
        );
    }
}

fn draw_projection(ui: &Ui, projection: &mut Projection, fov: &mut f32, size: &mut f32) {
    let names = Projection::ALL.map(Projection::name);
    if let Some(index) = widgets::combo(ui, "Projection", projection.name(), &names) {
        *projection = Projection::ALL[index];
    }
    if *projection == Projection::Orthographic {
        if widgets::float(ui, "Size", size, 0.01, 1000.0, 0.02) {
            *size = size.clamp(0.01, 1000.0);
        }
    } else if widgets::float(ui, "Field of view", fov, 10.0, 150.0, 0.2) {
        *fov = fov.clamp(10.0, 150.0);
    }
}

/// Where the picture is on the screen, and the UI on top of it.
fn draw_area(ui: &Ui, output: &mut CameraOutput) {
    let explain = |text: &str| widgets::help(ui, text);
    let names = Layout::ALL.map(Layout::name);
    let current = output.layout().map_or("Custom", Layout::name);
    if let Some(index) = widgets::combo(ui, "Layout", current, &names) {
        output.set_layout(Layout::ALL[index]);
    }
    widgets::part(ui, "Area Position", &mut output.area_position);
    explain("The lower left corner. The whole screen goes from 0 to 1");
    widgets::part(ui, "Area Size", &mut output.area_size);
    explain("The width and the height. 1 is the whole screen");
    widgets::int(ui, "Order", &mut output.order);
    explain("A camera with a higher order is on top");
    widgets::checkbox(ui, "Show UI", &mut output.show_ui);
    explain("Shows the UI elements that are on the layers of this camera");
    if output.show_ui {
        widgets::float(ui, "UI Scale", &mut output.ui_scale, 0.05, 20.0, 0.01);
        explain("The UI already fits the size of the area. This makes it bigger or smaller");
    }
}

fn draw_view_camera(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let shown_main = ctx.scene.main_camera();
    let Some(camera) = ctx.scene.get_component_mut::<ViewCamera>(object) else { return };
    let made_main = widgets::checkbox(ui, "Main Camera", &mut camera.main) && camera.main;
    widgets::help(ui, "The one that scripts know as the camera of the scene");
    if camera.main && !made_main && shown_main != Some(object) {
        ui.text_disabled("another main camera is on, it comes first");
    }
    draw_projection(ui, &mut camera.projection, &mut camera.fov, &mut camera.size);
    widgets::float(ui, "Near", &mut camera.near, 0.001, 1000.0, 0.01);
    widgets::help(ui, "Nothing closer is drawn. For a big world take a higher one, such as 0.5");
    widgets::float(ui, "Far", &mut camera.far, 1.0, 1_000_000.0, 10.0);
    widgets::help(ui, "Nothing farther away is drawn");
    widgets::layers(ui, "Layers", &mut camera.output.layers);
    let names = ViewTarget::ALL.map(ViewTarget::name);
    if let Some(index) = widgets::combo(ui, "Show On", camera.target.name(), &names) {
        camera.target = ViewTarget::ALL[index];
    }
    if camera.main {
        widgets::checkbox(ui, "Free Fly", &mut camera.fly);
        widgets::help(
            ui,
            "W A S D and the mouse move it while playing. Turn it off when a script moves it.",
        );
        if camera.fly {
            widgets::float(ui, "Speed", &mut camera.speed, 0.1, 100.0, 0.05);
            widgets::float(ui, "Sensitivity", &mut camera.sensitivity, 0.01, 1.0, 0.005);
        }
    }
    if camera.target == ViewTarget::Screen {
        draw_area(ui, &mut camera.output);
    } else {
        draw_camera_texture(ui, camera);
    }
    if made_main {
        // there is one main camera
        let others: Vec<_> = ctx.scene.components_of::<ViewCamera>().map(|(o, _)| o).collect();
        for other in others.into_iter().filter(|other| *other != object) {
            if let Some(camera) = ctx.scene.get_component_mut::<ViewCamera>(other) {
                camera.main = false;
            }
        }
    }
}

fn draw_camera_texture(ui: &Ui, camera: &mut ViewCamera) {
    widgets::label(ui, "Name");
    text_box(ui, &mut camera.texture, |ui, name| ui.input_text("##name", name).build());
    widgets::count(ui, "Width", &mut camera.texture_width, 1, ViewCamera::MAX_TEXTURE);
    widgets::count(ui, "Height", &mut camera.texture_height, 1, ViewCamera::MAX_TEXTURE);
    ui.text_wrapped(format!(
        "Choose {} as the texture of a material, a sprite or a UI image",
        CameraPictures::key(&camera.texture)
    ));
}

fn draw_portal(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(portal) = ctx.scene.get_component::<Portal>(object) else { return };
    let exit = ctx.scene.find_engine_object(&portal.exit);
    if let Some(exit) = draw_object_field(ui, ctx, "Exit", exit, None) {
        let exit = exit.map_or(String::new(), |exit| ctx.scene.name(exit).to_string());
        if let Some(portal) = ctx.scene.get_component_mut::<Portal>(object) {
            portal.exit = exit;
        }
    }
    let warning = style::get().colors.warning.array();
    if exit == Some(object) {
        ui.text_colored(warning, "the exit must be another object");
    } else if ctx.scene.get_component::<Mesh>(object).is_none() {
        ui.text_colored(warning, "add a Mesh, it is the window you look through");
    }
}

fn draw_reflection_probe(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(probe) = ctx.scene.get_component_mut::<ReflectionProbe>(object) else { return };
    widgets::vec3(ui, "Size", &mut probe.size, 10.0, 0.05);
    probe.size = probe.size.max(Vec3::splat(0.01));
    widgets::help(ui, "The box in which shiny things reflect what is around the probe");
    widgets::float(ui, "Intensity", &mut probe.intensity, 0.0, 20.0, 0.01);
    widgets::float(ui, "Blend", &mut probe.blend, 0.0, 1.0, 0.005);
    widgets::help(ui, "How soft it changes to the sky at the sides of the box");
    widgets::checkbox(ui, "Box Projection", &mut probe.box_projection);
    widgets::help(ui, "For a room. Put the sides of the box on its walls");
    let sizes = ReflectionProbe::RESOLUTIONS.map(|size| size.to_string());
    let names = sizes.each_ref().map(String::as_str);
    let current = probe.resolution.to_string();
    if let Some(index) = widgets::combo(ui, "Resolution", &current, &names) {
        probe.resolution = ReflectionProbe::RESOLUTIONS[index];
    }
    widgets::checkbox(ui, "Realtime", &mut probe.realtime);
    widgets::help(
        ui,
        "Takes the picture again and again while playing, for things that move.\n\
         Off: it is taken once, which costs nothing later",
    );
    ui.text_disabled("Materials with the shader Lit show it");
}

fn draw_screen_effect(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let has_material = ctx.scene.get_component::<Material>(object).is_some();
    let Some(effect) = ctx.scene.get_component_mut::<ScreenEffect>(object) else { return };
    if widgets::float(ui, "Scale", &mut effect.scale, 0.1, 1.0, 0.005) {
        effect.scale = effect.scale.clamp(0.1, 1.0);
    }
    widgets::help(ui, "The size of its own picture. 0.5 is four times faster and less sharp");
    if widgets::float(ui, "Smoothing", &mut effect.smoothing, 0.0, 1.0, 0.005) {
        effect.smoothing = effect.smoothing.clamp(0.0, ScreenEffect::MOST_SMOOTHING);
    }
    widgets::help(ui, "How much of the last picture stays. It hides the noise of a fast shader");
    widgets::int(ui, "Order", &mut effect.order);
    widgets::help(ui, "A higher one is drawn on top");
    if !has_material {
        let warning = style::get().colors.warning.array();
        ui.text_colored(warning, "add a Material, its shader draws the effect");
    }
}

fn draw_sprite(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(mut sprite) = ctx.scene.get_component::<SpriteRender>(object).cloned() else { return };
    let mut fit = false;
    if let Some(picture) = draw_picture(ui, ctx, sprite.texture.as_deref()) {
        sprite.texture = picture;
        fit = true;
    }
    widgets::color4(ui, "Color", &mut sprite.color);
    if widgets::vec2(ui, "Size", &mut sprite.size, 0.01) {
        sprite.size = sprite.size.clamp(Vec2::ZERO, Vec2::splat(10_000.0));
    }
    widgets::int(ui, "Layer", &mut sprite.layer);
    widgets::help(ui, "A higher layer is in front");
    widgets::checkbox(ui, "Flip X", &mut sprite.flip_x);
    widgets::checkbox(ui, "Flip Y", &mut sprite.flip_y);
    if sprite.texture.is_some() {
        widgets::checkbox(ui, "Pixel Art", &mut sprite.pixel_art);
        fit |= widgets::count(ui, "Columns", &mut sprite.columns, 1, 256);
        fit |= widgets::count(ui, "Rows", &mut sprite.rows, 1, 256);
        let last = (sprite.columns.max(1) * sprite.rows.max(1)).saturating_sub(1);
        if last > 0 {
            widgets::count(ui, "Frame", &mut sprite.frame, 0, last);
        }
        fit |= ui.button_with_size("Fit to picture", [-1.0, 0.0]);
    }
    if fit {
        ctx.fit_sprite(&mut sprite);
    }
    if let Some(old) = ctx.scene.get_component_mut::<SpriteRender>(object) {
        *old = sprite;
    }
}

fn draw_image(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(image) = ctx.scene.get_component_mut::<UiImage>(object) else { return };
    widgets::color4(ui, "Color", &mut image.color);
    let current = image.texture.clone();
    let picked = draw_picture(ui, ctx, current.as_deref());
    let Some(image) = ctx.scene.get_component_mut::<UiImage>(object) else { return };
    if let Some(picture) = picked {
        image.texture = picture;
    }
    widgets::slider(ui, "Fill", &mut image.fill);
    widgets::float(ui, "Rounding", &mut image.rounding, 0.0, 500.0, 0.2);
}

fn draw_text(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(text) = ctx.scene.get_component_mut::<UiText>(object) else { return };
    let width = ui.content_region_avail()[0];
    text_box(ui, &mut text.text, |ui, text| {
        ui.input_text_multiline("##text", text, [width, px(64.0)]).build()
    });
    widgets::float(ui, "Size", &mut text.size, 1.0, 500.0, 0.2);
    widgets::color4(ui, "Color", &mut text.color);
    let names = Align::ALL.map(Align::name);
    if let Some(index) = widgets::combo(ui, "Align", text.align.name(), &names) {
        text.align = Align::ALL[index];
    }
    widgets::checkbox(ui, "Shadow", &mut text.shadow);
}

fn draw_button(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let scenes = ctx.assets.files_of(AssetKind::Scene);
    let Some(button) = ctx.scene.get_component_mut::<UiButton>(object) else { return };
    const NAMES: [&str; 3] = ["Only scripts", "Load Scene", "Quit Game"];
    let current = match button.action {
        ButtonAction::None => 0,
        ButtonAction::LoadScene(_) => 1,
        ButtonAction::Quit => 2,
    };
    if let Some(index) = widgets::combo(ui, "On Click", NAMES[current], &NAMES)
        && index != current
    {
        button.action = match index {
            0 => ButtonAction::None,
            1 => ButtonAction::LoadScene(scenes.first().cloned().unwrap_or_default()),
            _ => ButtonAction::Quit,
        };
    }
    if let ButtonAction::LoadScene(scene) = &mut button.action {
        let options: Vec<_> = scenes.iter().map(String::as_str).collect();
        if let Some(index) = widgets::combo(ui, "Scene", scene, &options) {
            *scene = scenes[index].clone();
        }
    }
    widgets::checkbox(ui, "Navigation", &mut button.navigation);
    widgets::help(ui, "The arrow keys and gamepads can select it");
}

fn draw_mesh_render(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(render) = ctx.scene.get_component::<MeshRender>(object) else { return };
    let mut cast_shadows = render.cast_shadows;
    if widgets::checkbox(ui, "Cast Shadows", &mut cast_shadows)
        && let Some(render) = ctx.scene.get_component_mut::<MeshRender>(object)
    {
        render.cast_shadows = cast_shadows;
    }
}

/// The file of a script. A click opens it in Zed.
fn draw_script_file(ui: &Ui, name: &str) -> bool {
    widgets::label(ui, "Script");
    let width = ui.content_region_avail()[0];
    let clicked = widgets::field_button(ui, "script file", Some(Icon::Script), name, width);
    widgets::help(ui, "Click to edit it in Zed");
    clicked
}

/// A script in Rust: the fields that it shows.
fn draw_script(ui: &Ui, ctx: &mut EditorContext, object: EngineObject, type_id: TypeId) {
    if let Some(script) = ctx.registry.find(type_id)
        && draw_script_file(ui, &script.name)
    {
        ctx.requests.push(match find_script(ctx.assets, &script.name) {
            Some(path) => Request::Edit(CodePlace::start_of(path)),
            None => Request::Message(format!("The file of {} was not found", script.name)),
        });
    }
    let component = ctx.scene.component_dyn_mut(object, type_id);
    let Some(script) = component.and_then(|component| component.as_reflect()) else { return };
    for field in script.fields() {
        let name = field.name;
        let needed = field.needed_component.map(|needed| needed.name);
        let Some(value) = draw_field(ui, ctx, name, field.value, needed) else { continue };
        let component = ctx.scene.component_dyn_mut(object, type_id);
        if let Some(script) = component.and_then(|component| component.as_reflect()) {
            script.set_field(name, value);
        }
    }
}

fn draw_file_script(ui: &Ui, ctx: &mut EditorContext, object: EngineObject, script: &FileScript) {
    let host = ctx.engine.scripts.clone();
    let state = host.state(&script.file);
    if state != FileState::Missing && draw_script_file(ui, name_in(&script.file)) {
        let place = CodePlace::start_of(ctx.assets.path_of(&script.file));
        ctx.requests.push(Request::Edit(place));
    }
    let error = style::get().colors.error.array();
    match state {
        FileState::Ready => {}
        FileState::Broken => {
            ui.text_colored(error, "It is not ready, see the Console");
        }
        FileState::Missing => {
            ui.text_colored(error, format!("{} is missing", visual(&script.file)));
        }
    }
    for field in host.fields(object, script) {
        let needed = field.needed.as_deref();
        let Some(value) = draw_field(ui, ctx, &field.name, field.value, needed) else { continue };
        if ctx.scene.is_playing() {
            let mut ctx = ScriptContext { object, scene: ctx.scene, engine: ctx.engine };
            host.set_field(&mut ctx, &script.file, &field.name, &value);
        }
        change_script(ctx, object, script, |script| {
            script.fields.insert(field.name.clone(), value);
        });
    }
}

fn change_script(
    ctx: &mut EditorContext,
    object: EngineObject,
    script: &FileScript,
    change: impl FnOnce(&mut FileScript),
) {
    let scripts = ctx.scene.get_component_mut::<FileScripts>(object);
    if let Some(script) = scripts.and_then(|scripts| scripts.find_mut(&script.file)) {
        change(script);
    }
}

/// Returns the new value, when it changed. An object must have the component `needed`.
fn draw_field(
    ui: &Ui,
    ctx: &mut EditorContext,
    name: &str,
    value: FieldValue,
    needed: Option<&str>,
) -> Option<FieldValue> {
    match value {
        FieldValue::Int(mut value) => {
            widgets::int(ui, name, &mut value).then_some(FieldValue::Int(value))
        }
        FieldValue::Float(mut value) => {
            widgets::number(ui, name, &mut value, 0.05).then_some(FieldValue::Float(value))
        }
        FieldValue::Bool(mut value) => {
            widgets::checkbox(ui, name, &mut value).then_some(FieldValue::Bool(value))
        }
        FieldValue::Vec3(mut value) => {
            widgets::vec3(ui, name, &mut value, 0.0, 0.05).then_some(FieldValue::Vec3(value))
        }
        FieldValue::Text(mut value) => {
            widgets::label(ui, name);
            let changed = text_box(ui, &mut value, |ui, value| {
                ui.input_text(format!("##{name}"), value).build()
            });
            changed.then_some(FieldValue::Text(value))
        }
        FieldValue::Object(value) => {
            draw_object_field(ui, ctx, name, value, needed).map(FieldValue::Object)
        }
    }
}

/// A box for an object: drop one on it, or click it to choose from a list.
/// Returns the new object, when it changed.
fn draw_object_field(
    ui: &Ui,
    ctx: &mut EditorContext,
    name: &str,
    current: Option<EngineObject>,
    needed: Option<&str>,
) -> Option<Option<EngineObject>> {
    let _id = ui.push_id(name);
    widgets::label(ui, name);
    let kind = needed.unwrap_or("Object");
    let shown = current.filter(|object| ctx.scene.contains(*object));
    let text = match (shown, current) {
        (Some(object), _) => ctx.scene.name(object).to_string(),
        (None, Some(_)) => format!("Missing ({kind})"),
        (None, None) => format!("None ({kind})"),
    };

    let mut changed = None;
    let clear = if current.is_some() { ui.frame_height() + px(2.0) } else { 0.0 };
    let width = ui.content_region_avail()[0] - clear;
    let icon = shown.map(|object| hierarchy_panel::icon_of(ctx, object));
    if widgets::field_button(ui, "object", icon, &text, width) {
        ui.open_popup("choose");
    }
    if let Some(dropped) = accept_object(ui) {
        match needed.filter(|needed| !has_component(ctx.scene, dropped, needed)) {
            Some(needed) => {
                let object = ctx.scene.name(dropped);
                let text = format!("{object} has no {needed}");
                ctx.requests.push(Request::Message(text));
            }
            None => changed = Some(Some(dropped)),
        }
    }
    widgets::help(ui, "Drag an object from the Hierarchy here, or click to choose one");
    if clear > 0.0 {
        ui.same_line_with_spacing(0.0, px(2.0));
        if ui.button_with_size(format!("{}##clear", symbols::CLOSE), [ui.frame_height(), 0.0]) {
            changed = Some(None);
        }
    }

    let _fade = motion::popup(ui, "choose");
    if let Some(_popup) = ui.begin_popup("choose") {
        if ui.menu_item("None") {
            changed = Some(None);
        }
        ui.separator();
        for object in ctx.scene.objects() {
            if needed.is_some_and(|needed| !has_component(ctx.scene, object, needed)) {
                continue;
            }
            let selected = current == Some(object);
            if ui.menu_item_config(visual(ctx.scene.name(object))).selected(selected).build() {
                changed = Some(Some(object));
            }
        }
    }
    changed
}

fn draw_title(ui: &Ui, icon: Icon, name: &str) {
    let x = ui.cursor_screen_pos()[0];
    ui.align_text_to_frame_padding();
    ui.text(icons::label_space(ui) + name);
    icons::draw_at(ui, icon, x, 1.0);
    ui.dummy([0.0, px(2.0)]);
}

fn draw_background(
    ui: &Ui,
    background: &mut Background,
    sky: &mut String,
    assets: &VOID::assets::AssetLibrary,
) {
    let current = match background {
        Background::Sky => "Sky",
        Background::Color(_) => "Color",
    };
    match widgets::combo(ui, "Background", current, &["Sky", "Color"]) {
        Some(0) => *background = Background::Sky,
        Some(_) if *background == Background::Sky => {
            *background = Background::DEFAULT_COLOR;
        }
        _ => {}
    }
    if let Background::Color(color) = background {
        widgets::color(ui, "Background color", color);
        return;
    }
    const DEFAULT: &str = "Default";
    let skies = sky_choices(assets);
    let options: Vec<_> =
        std::iter::once(DEFAULT).chain(skies.iter().map(String::as_str)).collect();
    let current = if sky.is_empty() { DEFAULT } else { sky.as_str() };
    let picked = widgets::combo(ui, "Sky", current, &options);
    if let Some((key, AssetKind::Texture)) = accept_asset(ui, assets) {
        // one of six pictures means its folder
        let folder = skies
            .iter()
            .find(|sky| sky.ends_with('/') && key.starts_with(*sky) && sky_side(&key).is_some());
        *sky = folder.cloned().unwrap_or(key);
        return;
    }
    match picked {
        Some(0) => sky.clear(),
        Some(index) => *sky = options[index].to_string(),
        None => {}
    }
    widgets::help(
        ui,
        "A folder with six pictures (right, left, top, bottom, front, back),\n\
             or one picture: a panorama that is 2 times as wide as high, or a cross",
    );
}

/// How the finished picture looks.
fn draw_effects(ui: &Ui, effects: &mut Effects, hdr: bool) {
    let explain = |text: &str| widgets::help(ui, text);
    if !hdr {
        ui.text_disabled("HDR and Glow is off in the Graphics Settings");
    }
    widgets::float(ui, "Exposure", &mut effects.exposure, 0.0, 20.0, 0.01);
    explain("How bright the picture is. 1 changes nothing");
    widgets::float(ui, "Glow", &mut effects.glow, 0.0, 10.0, 0.01);
    explain("The light around bright things. 0 is none");
    widgets::float(ui, "Glow Threshold", &mut effects.glow_threshold, 0.0, 20.0, 0.01);
    explain("How bright a thing must be to glow. 1 is white");
    widgets::checkbox(ui, "Soft Highlights", &mut effects.soft_highlights);
    explain("Keeps the detail in very bright places. Turn it off for exact colors, as in 2D");
    widgets::float(ui, "Contrast", &mut effects.contrast, 0.0, 3.0, 0.005);
    explain("1 changes nothing");
    widgets::float(ui, "Saturation", &mut effects.saturation, 0.0, 3.0, 0.005);
    explain("How strong the colors are. 1 changes nothing, 0 is gray");
    widgets::color(ui, "Tint", &mut effects.tint);
    explain("All colors are multiplied by it");
    widgets::float(ui, "Vignette", &mut effects.vignette, 0.0, 1.0, 0.005);
    explain("Darker corners. 0 is none");
    widgets::float(ui, "Sun Shafts", &mut effects.sun_shafts, 0.0, 10.0, 0.01);
    explain("Rays of light around the sun, where nothing covers it");
    widgets::float(ui, "Lens Flare", &mut effects.lens_flare, 0.0, 10.0, 0.01);
    explain("Spots of light in the lens when the sun is in the picture");
    widgets::float(ui, "Speed Blur", &mut effects.speed_blur, 0.0, 5.0, 0.01);
    explain("Blurs the sides of the picture, as when moving fast");
    widgets::float(ui, "Fringe", &mut effects.fringe, 0.0, 5.0, 0.01);
    explain("Colored edges at the sides, as in a real lens");
    widgets::float(ui, "Grain", &mut effects.grain, 0.0, 5.0, 0.01);
    explain("The noise of film");
    widgets::float(ui, "Dark Corners", &mut effects.ambient_occlusion, 0.0, 4.0, 0.01);
    explain("Less light in corners and under things (SSAO). 0 is none, 1 is natural");
    if effects.ambient_occlusion > 0.0 {
        let radius = &mut effects.ambient_occlusion_radius;
        widgets::float(ui, "Corner Size", radius, 0.01, 100.0, 0.01);
        explain("How far away a thing can be to make a place darker");
    }
}

/// What the scene has without any object.
fn draw_world(ui: &Ui, ctx: &mut EditorContext) {
    let Scene { background, sky, global_light, effects, .. } = &mut *ctx.scene;
    draw_title(ui, Icon::Light, "World");
    if let Some(_body) = section(ui, Icon::Texture, "Background") {
        draw_background(ui, background, sky, ctx.assets);
    }
    if let Some(_body) = section(ui, Icon::Light, "Global Light") {
        widgets::color(ui, "Color", &mut global_light.color);
        widgets::float(ui, "Intensity", &mut global_light.intensity, 0.0, 100.0, 0.01);
        widgets::help(ui, "This light is everywhere, also in the shadows. 0 is none");
    }
    if let Some(_body) = section(ui, Icon::Render, "Effects") {
        draw_effects(ui, effects, ctx.engine.graphics.hdr);
    }
}

impl EditorPanel for InspectorPanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        let Some(_window) = ui.window(icons::title(symbols::INSPECTOR, "Inspector")).begin() else {
            return;
        };
        match *ctx.selection {
            Selection::None => ui.text_disabled("Select an object to see its data"),
            Selection::Object(object) => {
                let _id = ui.push_id_int(object.id() as i32);
                self.draw_object(ui, ctx, object);
            }
            Selection::World => draw_world(ui, ctx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use VOID::component::Component;
    use opengl_scripts::scripts::{MoveCube, Script};

    #[test]
    fn only_scripts_with_listed_fields_show_them() {
        let mut script = Script::default();
        script.position = Vec3::ONE;
        let fields = script.as_reflect().map(|script| script.fields());
        assert_eq!(fields.unwrap()[0].value, FieldValue::Vec3(Vec3::ONE));
        assert!(MoveCube.as_reflect().is_none());
    }
}
