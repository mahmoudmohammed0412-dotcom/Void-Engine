//! What scripts of every language do with the objects of a scene.

use std::any::TypeId;

use crate::audio::AudioSource;
use crate::camera::{CameraOutput, ViewCamera};
use crate::component::{Material, Mesh, MeshRender, Parent, ScriptContext, Transform};
use crate::ecs::{EngineObject, Scene};
use crate::geometry::Primitive;
use crate::lamp::Lamp;
use crate::lua::api::Kind;
use crate::particle::ParticleSystem;
use crate::physics::{Collider, Collider2D, Rigidbody, Rigidbody2D};
use crate::render::{ReflectionProbe, ScreenEffect};
use crate::scene_file::PrefabLink;
use crate::scripting::FileScripts;
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiButton, UiImage, UiLayout, UiText};
use crate::vfx::{EffectPart, EffectPlayer};
use crate::view::Portal;

/// An object, and with a shape also everything to see and touch it.
pub(crate) fn create_object(
    ctx: &mut ScriptContext,
    name: &str,
    shape: Option<&str>,
) -> Result<EngineObject, String> {
    let shape = match shape {
        Some(shape) => {
            let same = |other: &Primitive| other.name().eq_ignore_ascii_case(shape);
            let found = Primitive::ALL.into_iter().find(same);
            let error = "the shapes are \"Cube\", \"Sphere\", \"Capsule\" and \"Plane\"";
            Some(found.ok_or(error)?)
        }
        None => None,
    };
    let name = if name.trim().is_empty() { "GameObject" } else { name.trim() };
    let object = ctx.scene.create_engine_object(&ctx.scene.unique_name(name));
    if let Some(shape) = shape {
        let mesh = Mesh::from_primitive(shape);
        let mut material = Material::stander(ctx.engine);
        material.set_uniform("hasColor", false);
        ctx.scene.add_component(object, Collider::fit_mesh(&mesh));
        ctx.scene.add_component(object, mesh);
        ctx.scene.add_component(object, material);
        ctx.scene.add_component(object, MeshRender::default());
    }
    Ok(object)
}

/// Adds a component with its default values, unless the object has one.
pub(crate) fn add_component(scene: &mut Scene, object: EngineObject, kind: Kind) {
    if scene.component_types(object).contains(&kind.type_id()) {
        return;
    }
    match kind {
        // every object has one, and the others need a shape or a shader
        Kind::Transform | Kind::Mesh | Kind::Material => {}
        Kind::MeshRender => scene.add_component(object, MeshRender::default()),
        Kind::SpriteRender => scene.add_component(object, SpriteRender::default()),
        Kind::AudioSource => scene.add_component(object, AudioSource::default()),
        Kind::Lamp => scene.add_component(object, Lamp::default()),
        Kind::ParticleSystem => scene.add_component(object, ParticleSystem::default()),
        Kind::EffectPlayer => scene.add_component(object, EffectPlayer::default()),
        Kind::EffectPart => scene.add_component(object, EffectPart::default()),
        Kind::ViewCamera => scene.add_component(object, ViewCamera::default()),
        Kind::Portal => scene.add_component(object, Portal::default()),
        Kind::ScreenEffect => scene.add_component(object, ScreenEffect::default()),
        Kind::ReflectionProbe => scene.add_component(object, ReflectionProbe::default()),
        Kind::Rigidbody => {
            let is_sprite = scene.get_component::<SpriteRender>(object).is_some();
            let body = if is_sprite { Rigidbody::flat() } else { Rigidbody::default() };
            scene.add_component(object, body);
        }
        Kind::Collider => {
            let sprite =
                scene.get_component::<SpriteRender>(object).map(|sprite| sprite.size / 2.0);
            let collider = match (scene.get_component::<Mesh>(object), sprite) {
                (Some(mesh), _) => Collider::fit_mesh(mesh),
                (None, Some(half)) => Collider::fit_bounds([(-half).extend(0.0), half.extend(0.0)]),
                (None, None) => Collider::default(),
            };
            scene.add_component(object, collider);
        }
        Kind::Rigidbody2D => scene.add_component(object, Rigidbody2D::default()),
        Kind::Collider2D => {
            let collider = match scene.get_component::<SpriteRender>(object) {
                Some(sprite) => Collider2D::fit_bounds(sprite.bounds()),
                None => Collider2D::default(),
            };
            scene.add_component(object, collider);
        }
        Kind::RectTransform => scene.add_component(object, RectTransform::default()),
        Kind::UiText => scene.add_component(object, UiText::default()),
        Kind::UiImage => scene.add_component(object, UiImage::default()),
        Kind::UiButton => scene.add_component(object, UiButton::default()),
        Kind::UiLayout => scene.add_component(object, UiLayout::default()),
    }
}

fn copy_components(scene: &mut Scene, from: EngineObject, to: EngineObject) {
    macro_rules! copy {
        ($($type:ty),+) => {
            $(if let Some(part) = scene.get_component::<$type>(from).cloned() {
                let active = scene.is_component_active(from, TypeId::of::<$type>());
                scene.add_component(to, part);
                scene.set_component_active::<$type>(to, active);
            })+
        };
    }
    copy!(
        Mesh,
        Material,
        SpriteRender,
        Lamp,
        AudioSource,
        ParticleSystem,
        EffectPlayer,
        EffectPart,
        ViewCamera,
        Portal,
        ScreenEffect,
        ReflectionProbe,
        Rigidbody,
        Collider,
        Rigidbody2D,
        Collider2D,
        RectTransform,
        UiText,
        UiImage,
        UiButton,
        UiLayout,
        FileScripts,
        PrefabLink
    );
    if let Some(render) = scene.get_component::<MeshRender>(from).cloned() {
        let active = scene.is_component_active(from, TypeId::of::<MeshRender>());
        scene.add_component(to, render);
        scene.set_component_active::<MeshRender>(to, active);
    }
    let &Transform { position, rotation, scale, .. } = scene.transform(from);
    let transform = scene.transform_mut(to);
    (transform.position, transform.rotation, transform.scale) = (position, rotation, scale);
}

/// A copy of the object and everything below it. Scripts in Rust are left out.
pub(crate) fn copy_tree(
    scene: &mut Scene,
    from: EngineObject,
    parent: Option<EngineObject>,
) -> EngineObject {
    let to = scene.create_engine_object(&scene.unique_name(scene.name(from)));
    if parent.is_some() {
        scene.set_parent(to, parent);
    }
    copy_components(scene, from, to);
    scene.set_active(to, scene.is_active(from));
    scene.set_layer(to, scene.layer(from));
    for child in scene.children(from) {
        copy_tree(scene, child, Some(to));
    }
    to
}

impl Scene {
    /// Another object like this one, with everything below it and the same parent. Its scripts in
    /// Lua and C# are copied too, the ones in Rust are left out.
    pub fn copy_object(&mut self, object: EngineObject) -> EngineObject {
        let parent = parent_of(self, object);
        copy_tree(self, object, parent)
    }
}

/// A wrong number is a mistake in the script.
pub(crate) fn set_layer(scene: &mut Scene, object: EngineObject, layer: f64) -> Result<(), String> {
    let last = CameraOutput::LAYERS - 1;
    if !(0.0..=f64::from(last)).contains(&layer) || layer.fract() != 0.0 {
        return Err(format!("a layer is a whole number from 0 to {last}, not {layer}"));
    }
    scene.set_layer(object, layer as u8);
    Ok(())
}

pub(crate) fn parent_of(scene: &Scene, object: EngineObject) -> Option<EngineObject> {
    match scene.transform(object).parent() {
        Some(Parent::Object(parent)) => Some(parent),
        _ => None,
    }
}
