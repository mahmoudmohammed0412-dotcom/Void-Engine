use std::any::TypeId;

use super::EditorContext;
use super::actions::{default_material, fit_collider, has_collider};
use super::icons::Icon;
use super::physics_2d::{fit_collider_2d, has_2d, has_3d, has_collider_2d};
use VOID::assets::AssetKind;
use VOID::audio::AudioSource;
use VOID::camera::{Layout, ViewCamera};
use VOID::component::{Material, Mesh, MeshRender, Transform};
use VOID::ecs::EngineObject;
use VOID::geometry::Primitive;
use VOID::lamp::Lamp;
use VOID::particle::ParticleSystem;
use VOID::physics::{Collider, Collider2D, Rigidbody, Rigidbody2D};
use VOID::render::{ReflectionProbe, ScreenEffect};
use VOID::scene_file::{ComponentOrder, MissingScripts, PrefabLink};
use VOID::scripting::{FileScript, FileScripts, script_name};
use VOID::sprite::SpriteRender;
use VOID::ui::{RectTransform, UiButton, UiImage, UiLayout, UiText};
use VOID::vfx::{EffectPart, EffectPlayer};
use VOID::view::Portal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PartKind {
    /// A component of the engine or a script in Rust.
    Type(TypeId),
    /// A script in Lua or C#.
    File,
    /// A Rust script that is not compiled.
    Missing,
}

/// One title in the Inspector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub kind: PartKind,
    /// The name in the scene file. For a script in Lua or C# it is the name of its file.
    pub key: String,
}

/// The same order as Unity.
fn known_types() -> [TypeId; 22] {
    [
        TypeId::of::<Mesh>(),
        TypeId::of::<MeshRender>(),
        TypeId::of::<Material>(),
        TypeId::of::<SpriteRender>(),
        TypeId::of::<Lamp>(),
        TypeId::of::<ReflectionProbe>(),
        TypeId::of::<AudioSource>(),
        TypeId::of::<EffectPlayer>(),
        TypeId::of::<EffectPart>(),
        TypeId::of::<ParticleSystem>(),
        TypeId::of::<ViewCamera>(),
        TypeId::of::<Portal>(),
        TypeId::of::<ScreenEffect>(),
        TypeId::of::<Collider>(),
        TypeId::of::<Rigidbody>(),
        TypeId::of::<Collider2D>(),
        TypeId::of::<Rigidbody2D>(),
        TypeId::of::<RectTransform>(),
        TypeId::of::<UiLayout>(),
        TypeId::of::<UiImage>(),
        TypeId::of::<UiText>(),
        TypeId::of::<UiButton>(),
    ]
}

/// The components first that are in `order`, the others stay behind them.
fn sort_parts(parts: &mut [Part], order: &[String]) {
    parts
        .sort_by_key(|part| order.iter().position(|name| *name == part.key).unwrap_or(order.len()));
}

impl Part {
    fn normal_order(ctx: &mut EditorContext, object: EngineObject) -> Vec<Self> {
        let known = known_types();
        let mut types = ctx.scene.component_types(object);
        types.sort_by_key(|id| known.iter().position(|other| other == id).unwrap_or(known.len()));
        let mut parts = Vec::new();
        for type_id in types {
            let hidden = [
                TypeId::of::<Transform>(),
                TypeId::of::<ComponentOrder>(),
                TypeId::of::<PrefabLink>(),
            ];
            if hidden.contains(&type_id) {
                continue;
            }
            if let Some(scripts) = ctx.scene.get_component::<FileScripts>(object)
                && type_id == TypeId::of::<FileScripts>()
            {
                let keys = scripts.scripts.iter().map(|script| script.file.clone());
                parts.extend(keys.map(|key| Self { kind: PartKind::File, key }));
                continue;
            }
            if let Some(missing) = ctx.scene.get_component::<MissingScripts>(object)
                && type_id == TypeId::of::<MissingScripts>()
            {
                let keys = missing.scripts.iter().map(|script| script.name.clone());
                parts.extend(keys.map(|key| Self { kind: PartKind::Missing, key }));
                continue;
            }
            let Some(component) = ctx.scene.component_dyn_mut(object, type_id) else { continue };
            parts.push(Self { kind: PartKind::Type(type_id), key: component.name().to_string() });
        }
        parts
    }

    /// The components of an object in the order that the user gave them.
    pub fn all_of(ctx: &mut EditorContext, object: EngineObject) -> Vec<Self> {
        let mut parts = Self::normal_order(ctx, object);
        if let Some(order) = ctx.scene.get_component::<ComponentOrder>(object) {
            sort_parts(&mut parts, &order.names);
        }
        parts
    }

    /// Puts a component at the place of another one.
    pub fn move_to(ctx: &mut EditorContext, object: EngineObject, from: usize, to: usize) {
        let mut parts = Self::all_of(ctx, object);
        if from == to || from >= parts.len() || to >= parts.len() {
            return;
        }
        let part = parts.remove(from);
        parts.insert(to, part);
        if parts == Self::normal_order(ctx, object) {
            ctx.scene.remove_component::<ComponentOrder>(object);
            return;
        }
        let names = parts.into_iter().map(|part| part.key).collect();
        ctx.scene.add_component(object, ComponentOrder { names });
    }

    pub fn is_type<T: 'static>(&self) -> bool {
        self.kind == PartKind::Type(TypeId::of::<T>())
    }

    pub fn is_script(&self) -> bool {
        match self.kind {
            PartKind::Type(type_id) => !known_types().contains(&type_id),
            PartKind::File | PartKind::Missing => true,
        }
    }

    pub fn name(&self) -> &str {
        match self.kind {
            PartKind::File => script_name(&self.key),
            _ => &self.key,
        }
    }

    pub fn icon(&self) -> Icon {
        let PartKind::Type(type_id) = self.kind else { return Icon::Script };
        let icons = [
            Icon::Mesh,
            Icon::Render,
            Icon::Material,
            Icon::Texture,
            Icon::Lamp,
            Icon::ReflectionProbe,
            Icon::Sound,
            Icon::Effect,
            Icon::EffectPart,
            Icon::Particles,
            Icon::Camera,
            Icon::Camera,
            Icon::Render,
            Icon::Collider,
            Icon::Rigidbody,
            Icon::Collider2D,
            Icon::Rigidbody2D,
            Icon::Rect,
            Icon::UiLayout,
            Icon::Texture,
            Icon::UiText,
            Icon::UiButton,
        ];
        let known: [(TypeId, Icon); 22] = std::array::from_fn(|i| (known_types()[i], icons[i]));
        known.into_iter().find(|(other, _)| *other == type_id).map_or(Icon::Script, |(_, i)| i)
    }

    /// Its switch, when it can be switched off.
    pub fn enabled(&self, ctx: &EditorContext, object: EngineObject) -> Option<bool> {
        match self.kind {
            PartKind::Missing => None,
            PartKind::File => {
                let scripts = ctx.scene.get_component::<FileScripts>(object)?;
                scripts.find(&self.key).map(|script| script.active)
            }
            PartKind::Type(type_id) => {
                let always_on = self.is_type::<Mesh>()
                    || self.is_type::<Material>()
                    || self.is_type::<Rigidbody>()
                    || self.is_type::<Rigidbody2D>()
                    || self.is_type::<RectTransform>();
                (!always_on).then(|| ctx.scene.is_component_active(object, type_id))
            }
        }
    }

    pub fn set_enabled(&self, ctx: &mut EditorContext, object: EngineObject, enabled: bool) {
        if let PartKind::Type(type_id) = self.kind {
            ctx.scene.set_component_active_by_type(object, type_id, enabled);
            return;
        }
        let scripts = ctx.scene.get_component_mut::<FileScripts>(object);
        if let Some(script) = scripts.and_then(|scripts| scripts.find_mut(&self.key)) {
            script.active = enabled;
        }
    }

    pub fn remove(&self, ctx: &mut EditorContext, object: EngineObject) {
        match self.kind {
            PartKind::Type(type_id) => ctx.scene.remove_component_by_type(object, type_id),
            PartKind::File => {
                let Some(scripts) = ctx.scene.get_component_mut::<FileScripts>(object) else {
                    return;
                };
                scripts.scripts.retain(|script| script.file != self.key);
                if scripts.scripts.is_empty() {
                    ctx.scene.remove_component::<FileScripts>(object);
                }
            }
            PartKind::Missing => {
                let Some(missing) = ctx.scene.get_component_mut::<MissingScripts>(object) else {
                    return;
                };
                missing.scripts.retain(|script| script.name != self.key);
                if missing.scripts.is_empty() {
                    ctx.scene.remove_component::<MissingScripts>(object);
                }
            }
        }
    }

    /// The values that a new component has.
    pub fn reset(&self, ctx: &mut EditorContext, object: EngineObject) {
        match self.kind {
            PartKind::Type(type_id) => add_new(ctx, object, type_id),
            PartKind::File => {
                let scripts = ctx.scene.get_component_mut::<FileScripts>(object);
                if let Some(script) = scripts.and_then(|scripts| scripts.find_mut(&self.key)) {
                    *script = FileScript::new(&self.key);
                }
            }
            PartKind::Missing => {}
        }
    }
}

/// A component with its first values. It replaces the one that the object has.
fn add_new(ctx: &mut EditorContext, object: EngineObject, type_id: TypeId) {
    let is = |other: TypeId| type_id == other;
    if is(TypeId::of::<Mesh>()) {
        ctx.scene.add_component(object, Mesh::from_primitive(Primitive::Cube));
    } else if is(TypeId::of::<MeshRender>()) {
        ctx.scene.add_component(object, MeshRender::default());
    } else if is(TypeId::of::<Material>()) {
        let material = default_material(ctx.engine);
        ctx.scene.add_component(object, material);
    } else if is(TypeId::of::<SpriteRender>()) {
        ctx.scene.add_component(object, SpriteRender::default());
    } else if is(TypeId::of::<Lamp>()) {
        ctx.scene.add_component(object, Lamp::default());
    } else if is(TypeId::of::<AudioSource>()) {
        ctx.scene.add_component(object, AudioSource::default());
    } else if is(TypeId::of::<ParticleSystem>()) {
        ctx.scene.add_component(object, ParticleSystem::default());
    } else if is(TypeId::of::<EffectPlayer>()) {
        ctx.scene.add_component(object, EffectPlayer::default());
    } else if is(TypeId::of::<EffectPart>()) {
        ctx.scene.add_component(object, EffectPart::default());
    } else if is(TypeId::of::<ViewCamera>()) {
        let mut camera = ViewCamera::default();
        camera.output.set_layout(Layout::Corner);
        ctx.scene.add_component(object, camera);
    } else if is(TypeId::of::<Portal>()) {
        ctx.scene.add_component(object, Portal::default());
    } else if is(TypeId::of::<ReflectionProbe>()) {
        ctx.scene.add_component(object, ReflectionProbe::default());
    } else if is(TypeId::of::<ScreenEffect>()) {
        ctx.scene.add_component(object, ScreenEffect::default());
    } else if is(TypeId::of::<Collider>()) {
        let collider = fit_collider(ctx.scene, object);
        ctx.scene.add_component(object, collider);
    } else if is(TypeId::of::<Rigidbody>()) {
        let is_sprite = ctx.scene.get_component::<SpriteRender>(object).is_some();
        let body = if is_sprite { Rigidbody::flat() } else { Rigidbody::default() };
        ctx.scene.add_component(object, body);
    } else if is(TypeId::of::<Collider2D>()) {
        let collider = fit_collider_2d(ctx.scene, object);
        ctx.scene.add_component(object, collider);
    } else if is(TypeId::of::<Rigidbody2D>()) {
        ctx.scene.add_component(object, Rigidbody2D::default());
    } else if is(TypeId::of::<RectTransform>()) {
        ctx.scene.add_component(object, RectTransform::default());
    } else if is(TypeId::of::<UiText>()) {
        ctx.scene.add_component(object, UiText::default());
    } else if is(TypeId::of::<UiImage>()) {
        ctx.scene.add_component(object, UiImage::default());
    } else if is(TypeId::of::<UiButton>()) {
        ctx.scene.add_component(object, UiButton::default());
    } else if is(TypeId::of::<UiLayout>()) {
        ctx.scene.add_component(object, UiLayout::default());
    } else if let Some(script) = ctx.registry.find(type_id) {
        (script.add)(ctx.scene, object);
    }
}

/// A line of the "Add Component" menu.
pub(super) struct Addable {
    /// Empty for the main list.
    pub group: &'static str,
    pub part: Part,
    /// An object has one component of each type.
    pub is_new: bool,
    /// Why it does not go together with the others.
    pub blocked: Option<&'static str>,
}

impl Addable {
    pub fn all_for(ctx: &EditorContext, object: EngineObject) -> Vec<Self> {
        let existing = ctx.scene.component_types(object);
        let of_type = |group, type_id, key: &str| Self {
            group,
            part: Part { kind: PartKind::Type(type_id), key: key.to_string() },
            is_new: !existing.contains(&type_id),
            blocked: None,
        };
        let mut all = vec![
            of_type("", TypeId::of::<Mesh>(), "Mesh"),
            of_type("", TypeId::of::<MeshRender>(), "MeshRender"),
            of_type("", TypeId::of::<Material>(), "Material"),
            of_type("", TypeId::of::<SpriteRender>(), "SpriteRender"),
            of_type("", TypeId::of::<Lamp>(), "Lamp"),
            of_type("", TypeId::of::<ReflectionProbe>(), "ReflectionProbe"),
            of_type("", TypeId::of::<AudioSource>(), "AudioSource"),
            of_type("", TypeId::of::<ParticleSystem>(), "ParticleSystem"),
            of_type("", TypeId::of::<EffectPlayer>(), "EffectPlayer"),
            of_type("", TypeId::of::<EffectPart>(), "EffectPart"),
            of_type("", TypeId::of::<ViewCamera>(), "ViewCamera"),
            of_type("", TypeId::of::<Portal>(), "Portal"),
            of_type("", TypeId::of::<ScreenEffect>(), "ScreenEffect"),
            of_type("", TypeId::of::<Collider>(), "Collider"),
            of_type("", TypeId::of::<Rigidbody>(), "Rigidbody"),
            of_type("", TypeId::of::<Collider2D>(), "Collider2D"),
            of_type("", TypeId::of::<Rigidbody2D>(), "Rigidbody2D"),
            of_type("UI", TypeId::of::<UiText>(), "UiText"),
            of_type("UI", TypeId::of::<UiImage>(), "UiImage"),
            of_type("UI", TypeId::of::<UiButton>(), "UiButton"),
            of_type("UI", TypeId::of::<UiLayout>(), "UiLayout"),
        ];
        let is_sprite = ctx.scene.get_component::<SpriteRender>(object).is_some();
        if is_sprite {
            // a sprite mostly wants the 2D ones
            all[13..17].rotate_left(2);
        }
        let (has_3d, has_2d) = (has_3d(ctx.scene, object), has_2d(ctx.scene, object));
        for addable in &mut all {
            let part = &addable.part;
            let is_3d = part.is_type::<Collider>() || part.is_type::<Rigidbody>();
            let is_2d = part.is_type::<Collider2D>() || part.is_type::<Rigidbody2D>();
            addable.blocked = if is_2d && has_3d {
                Some("This object has 3D physics, and one object can not have both")
            } else if is_3d && has_2d {
                Some("This object has 2D physics, and one object can not have both")
            } else {
                None
            };
        }
        let rust = ctx.registry.scripts().iter();
        all.extend(rust.map(|script| of_type("Scripts", script.type_id, &script.name)));
        let added = ctx.scene.get_component::<FileScripts>(object);
        let kinds = [AssetKind::LuaScript, AssetKind::CSharpScript];
        for file in kinds.into_iter().flat_map(|kind| ctx.assets.files_of(kind)) {
            let is_new = added.is_none_or(|added| added.find(&file).is_none());
            let part = Part { kind: PartKind::File, key: file };
            all.push(Self { group: "Scripts", part, is_new, blocked: None });
        }
        all
    }

    pub fn can_add(&self) -> bool {
        self.is_new && self.blocked.is_none()
    }

    /// Also adds what the component does not work without.
    pub fn add(&self, ctx: &mut EditorContext, object: EngineObject) {
        let PartKind::Type(type_id) = self.part.kind else {
            FileScripts::add_to(ctx.scene, object, FileScript::new(&self.part.key));
            return;
        };
        let needed = if self.part.is_type::<Mesh>() {
            // a mesh alone is invisible
            vec![TypeId::of::<MeshRender>(), TypeId::of::<Material>()]
        } else if self.part.is_type::<Rigidbody>() && !has_collider(ctx.scene, object) {
            // it would fall through the ground
            vec![TypeId::of::<Collider>()]
        } else if self.part.is_type::<Rigidbody2D>() && !has_collider_2d(ctx.scene, object) {
            vec![TypeId::of::<Collider2D>()]
        } else if self.group == "UI" {
            // it needs a place on the screen
            vec![TypeId::of::<RectTransform>()]
        } else {
            Vec::new()
        };
        add_new(ctx, object, type_id);
        let existing = ctx.scene.component_types(object);
        for needed in needed.into_iter().filter(|needed| !existing.contains(needed)) {
            add_new(ctx, object, needed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_components_come_last() {
        let part = |key: &str| Part { kind: PartKind::File, key: key.to_string() };
        let mut parts = ["Mesh", "Lamp", "New.lua", "Door.lua"].map(part);
        // a name that the object does not have any more changes nothing
        sort_parts(&mut parts, &["Door.lua", "Gone", "Mesh"].map(String::from));
        let keys = parts.each_ref().map(|part| part.key.as_str());
        assert_eq!(keys, ["Door.lua", "Mesh", "Lamp", "New.lua"]);
    }
}
