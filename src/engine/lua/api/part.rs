use std::any::TypeId;

use glam::{Mat3, Quat, Vec2, Vec3};
use mlua::{Error, Lua, MetaMethod, Result, UserData, UserDataMethods};

use super::properties::{Prop, Properties};
use super::{Vector, handle::is_same_part};
use crate::audio::AudioSource;
use crate::camera::ViewCamera;
use crate::component::{Material, Mesh, MeshRender, ScriptContext, Transform};
use crate::ecs::{EngineObject, Scene};
use crate::lamp::Lamp;
use crate::lua::lua_host::shared;
use crate::particle::{ParticlePreset, ParticleSystem};
use crate::physics::{Collider, Collider2D, Rigidbody, Rigidbody2D};
use crate::render::{ReflectionProbe, ScreenEffect};
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiButton, UiImage, UiLayout, UiText};
use crate::vfx::{EffectPart, EffectPlayer};
use crate::view::Portal;

macro_rules! kinds {
    ($($kind:ident),+ $(,)?) => {
        /// The components of the engine that scripts can use.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Kind { $($kind),+ }

        impl Kind {
            pub const ALL: &[Self] = &[$(Self::$kind),+];

            pub fn name(self) -> &'static str {
                match self { $(Self::$kind => stringify!($kind)),+ }
            }

            pub fn type_id(self) -> TypeId {
                match self { $(Self::$kind => TypeId::of::<$kind>()),+ }
            }

            fn read(self, scene: &Scene, object: EngineObject) -> Option<&dyn Properties> {
                match self {
                    $(Self::$kind => {
                        scene.get_component::<$kind>(object).map(|part| part as &dyn Properties)
                    })+
                }
            }

            fn change(self, scene: &mut Scene, object: EngineObject) -> Option<&mut dyn Properties> {
                match self {
                    $(Self::$kind => {
                        scene.get_component_mut::<$kind>(object).map(|part| part as &mut dyn Properties)
                    })+
                }
            }
        }
    };
}

kinds!(
    Transform,
    Mesh,
    MeshRender,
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
);

/// Something with properties: a component, a Rust script, the camera...
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    Component(EngineObject, Kind),
    /// A script in Rust.
    Script(EngineObject, TypeId, &'static str),
    Camera,
    Light,
    Physics,
    Physics2D,
    GlobalLight,
    Effects,
    Graphics,
    Audio,
    Gamepads,
}

fn forward(transform: &Transform, axis: Vec3) -> Prop {
    Prop::Vector((transform.local_rotation() * axis).into())
}

/// The values of a Transform that are calculated.
fn calculated(transform: &Transform, name: &str) -> Option<Prop> {
    match name {
        "forward" => Some(forward(transform, Vec3::NEG_Z)),
        "right" => Some(forward(transform, Vec3::X)),
        "up" => Some(forward(transform, Vec3::Y)),
        "world_position" => Some(Prop::Vector(transform.world_matrix().w_axis.truncate().into())),
        _ => None,
    }
}

impl Part {
    pub fn transform(object: EngineObject) -> Self {
        Self::Component(object, Kind::Transform)
    }

    pub fn find(scene: &mut Scene, object: EngineObject, name: &str) -> Option<Self> {
        if let Some(kind) = Kind::ALL.iter().find(|kind| kind.name() == name) {
            return kind.read(scene, object).map(|_| Self::Component(object, *kind));
        }
        let types = scene.component_types(object);
        types.into_iter().find_map(|type_id| {
            let script = scene.component_dyn_mut(object, type_id)?;
            let its_name = script.name();
            let found = its_name == name && script.as_behaviour().is_some();
            found.then_some(Self::Script(object, type_id, its_name))
        })
    }

    pub fn object(self) -> Option<EngineObject> {
        match self {
            Self::Component(object, _) | Self::Script(object, ..) => Some(object),
            _ => None,
        }
    }

    /// None for the camera and the others that are not on an object.
    pub fn type_id(self) -> Option<TypeId> {
        match self {
            Self::Component(_, kind) => Some(kind.type_id()),
            Self::Script(_, type_id, _) => Some(type_id),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Component(_, kind) => kind.name(),
            Self::Script(_, _, name) => name,
            Self::Camera => "camera",
            Self::Light => "light",
            Self::Physics => "physics",
            Self::Physics2D => "physics2d",
            Self::GlobalLight => "global_light",
            Self::Effects => "effects",
            Self::Graphics => "graphics",
            Self::Audio => "audio",
            Self::Gamepads => "gamepad",
        }
    }

    fn gone(self) -> String {
        format!("this {} is gone, it was removed or its object was destroyed", self.name())
    }

    fn unknown(self, name: &str, names: &[String]) -> String {
        let names = if names.is_empty() { "nothing to change".into() } else { names.join(", ") };
        format!("{} has no '{name}'. It has: {names}", self.name())
    }

    fn properties<'a>(self, ctx: &'a ScriptContext) -> Option<&'a dyn Properties> {
        let scene = &*ctx.scene;
        match self {
            Self::Component(object, kind) => kind.read(scene, object),
            Self::Camera => Some(&scene.camera),
            Self::Light => Some(&scene.light),
            Self::Physics => Some(&scene.physics),
            Self::Physics2D => Some(&scene.physics_2d),
            Self::GlobalLight => Some(&scene.global_light),
            Self::Effects => Some(&scene.effects),
            Self::Graphics => Some(&ctx.engine.graphics),
            Self::Audio => Some(&ctx.engine.audio),
            Self::Gamepads => Some(&ctx.engine.gamepads),
            Self::Script(..) => None,
        }
    }

    pub fn get(self, ctx: &mut ScriptContext, name: &str) -> std::result::Result<Prop, String> {
        if let Self::Script(object, type_id, _) = self {
            let script = ctx.scene.component_dyn_mut(object, type_id).ok_or_else(|| self.gone())?;
            let fields = script.as_reflect().map(|script| script.fields()).unwrap_or_default();
            let names: Vec<_> = fields.iter().map(|field| field.name.to_string()).collect();
            let field = fields.into_iter().find(|field| field.name == name);
            return field.map(|f| f.value.into()).ok_or_else(|| self.unknown(name, &names));
        }
        let part = self.properties(ctx).ok_or_else(|| self.gone())?;
        if let Some(value) = part.property(name) {
            return Ok(value);
        }
        if let Self::Component(object, Kind::Transform) = self
            && let Some(value) = calculated(ctx.scene.transform(object), name)
        {
            return Ok(value);
        }
        Err(self.unknown(name, &part.names()))
    }

    pub fn set(
        self,
        ctx: &mut ScriptContext,
        name: &str,
        value: Prop,
    ) -> std::result::Result<(), String> {
        let scene = &mut *ctx.scene;
        let part: &mut dyn Properties = match self {
            Self::Script(object, type_id, _) => {
                let script = scene.component_dyn_mut(object, type_id).ok_or_else(|| self.gone())?;
                let script = script.as_reflect().ok_or_else(|| self.unknown(name, &[]))?;
                let fields = script.fields();
                let Some(field) = fields.iter().find(|field| field.name == name) else {
                    let names: Vec<_> = fields.iter().map(|f| f.name.to_string()).collect();
                    return Err(self.unknown(name, &names));
                };
                let value = value.into_field(&field.value);
                let value = value.ok_or_else(|| format!("{name} has another type"))?;
                script.set_field(name, value);
                return Ok(());
            }
            Self::Component(object, kind) => {
                kind.change(scene, object).ok_or_else(|| self.gone())?
            }
            Self::Camera => &mut scene.camera,
            Self::Light => &mut scene.light,
            Self::Physics => &mut scene.physics,
            Self::Physics2D => &mut scene.physics_2d,
            Self::GlobalLight => &mut scene.global_light,
            Self::Effects => &mut scene.effects,
            Self::Graphics => &mut ctx.engine.graphics,
            Self::Audio => &mut ctx.engine.audio,
            Self::Gamepads => &mut ctx.engine.gamepads,
        };
        match part.set_property(name, value) {
            Some(result) => result,
            None => Err(self.unknown(name, &part.names())),
        }
    }
}

fn get(lua: &Lua, part: Part, name: &str) -> Result<Prop> {
    let value = shared(lua).access.with(|ctx| part.get(ctx, name))?.map_err(Error::runtime)?;
    Ok(match value {
        Prop::Vector(vector) => Prop::Vector(vector.with_home(part, name)),
        other => other,
    })
}

fn set(lua: &Lua, part: Part, name: &str, value: Prop) -> Result<()> {
    shared(lua).access.with(|ctx| part.set(ctx, name, value))?.map_err(Error::runtime)
}

/// What a script pushes a body with.
#[derive(Clone, Copy)]
enum Push {
    Move(fn(&mut Rigidbody, Vec3), fn(&mut Rigidbody2D, Vec2)),
    /// In 2D there is only one way to turn, so it is a number.
    Turn(fn(&mut Rigidbody, Vec3), fn(&mut Rigidbody2D, f32)),
}

/// Adds a function that only works on a Rigidbody or a Rigidbody2D.
fn add_push<M: UserDataMethods<Part>>(methods: &mut M, name: &'static str, push: Push) {
    methods.add_method(name, move |lua, this, force: Prop| {
        let needs = |what: &str| Error::runtime(format!("{name} needs {what}"));
        let vector = if let Prop::Vector(vector) = &force { Some(vector) } else { None };
        shared(lua).access.with(|ctx| match *this {
            Part::Component(object, Kind::Rigidbody) => {
                let force = vector.and_then(Vector::as_vec3).ok_or_else(|| needs("a vec3"))?;
                let body = ctx.scene.get_component_mut::<Rigidbody>(object);
                let body = body.ok_or_else(|| Error::runtime(this.gone()))?;
                let (Push::Move(run, _) | Push::Turn(run, _)) = push;
                run(body, force);
                Ok(())
            }
            Part::Component(object, Kind::Rigidbody2D) => {
                let body = ctx.scene.get_component_mut::<Rigidbody2D>(object);
                let body = body.ok_or_else(|| Error::runtime(this.gone()))?;
                match push {
                    Push::Move(_, run) => {
                        let force = vector.and_then(Vector::as_vec2);
                        run(body, force.ok_or_else(|| needs("a vec2"))?);
                    }
                    Push::Turn(_, run) => {
                        let force = force.number().ok_or_else(|| needs("a number in 2D"))?;
                        run(body, force as f32);
                    }
                }
                Ok(())
            }
            _ => Err(needs(&format!("a Rigidbody, not {}", this.name()))),
        })?
    });
}

/// What scripts of every language ask a ParticleSystem.
pub(crate) fn ask_particles(
    system: &mut ParticleSystem,
    what: &str,
    value: Prop,
) -> std::result::Result<(), String> {
    match what {
        "play" => system.play(),
        "stop" => system.stop(),
        "clear" => system.clear(),
        "emit" => {
            let count = value.number().ok_or("emit needs how many particles")?;
            system.emit(count.max(0.0) as u32);
        }
        _ => {
            let Prop::Text(name) = value else {
                return Err("the name of a preset is needed".into());
            };
            let preset = ParticlePreset::find(&name).ok_or_else(|| {
                let names = ParticlePreset::ALL.map(ParticlePreset::name).join(", ");
                format!("there is no preset \"{name}\". There are: {names}")
            })?;
            *system = preset.system();
        }
    }
    Ok(())
}

/// What scripts of every language ask an EffectPlayer.
pub(crate) fn ask_effect(player: &mut EffectPlayer, what: &str) -> std::result::Result<(), String> {
    match what {
        "play" => player.play(),
        "stop" => player.stop(),
        _ => return Err(format!("{what} needs a ParticleSystem, not an EffectPlayer")),
    }
    Ok(())
}

/// What scripts of every language ask an AudioSource.
pub(crate) fn ask_source(source: &mut AudioSource, what: &str) -> std::result::Result<(), String> {
    match what {
        "play" => source.play(),
        "pause" => source.pause(),
        "stop" => source.stop(),
        _ => return Err(format!("{what} needs a ParticleSystem, not an AudioSource")),
    }
    Ok(())
}

fn ask(lua: &Lua, part: Part, what: &str, value: Prop) -> Result<()> {
    if let Part::Component(object, Kind::EffectPlayer) = part {
        return shared(lua).access.with(|ctx| {
            let player = ctx.scene.get_component_mut::<EffectPlayer>(object);
            let player = player.ok_or_else(|| Error::runtime(part.gone()))?;
            ask_effect(player, what).map_err(Error::runtime)
        })?;
    }
    if let Part::Component(object, Kind::AudioSource) = part {
        return shared(lua).access.with(|ctx| {
            let source = ctx.scene.get_component_mut::<AudioSource>(object);
            let source = source.ok_or_else(|| Error::runtime(part.gone()))?;
            ask_source(source, what).map_err(Error::runtime)
        })?;
    }
    let Part::Component(object, Kind::ParticleSystem) = part else {
        return Err(Error::runtime(format!("{what} needs a ParticleSystem, not {}", part.name())));
    };
    shared(lua).access.with(|ctx| {
        let system = ctx.scene.get_component_mut::<ParticleSystem>(object);
        let system = system.ok_or_else(|| Error::runtime(part.gone()))?;
        ask_particles(system, what, value).map_err(Error::runtime)
    })?
}

impl UserData for Part {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        // for the names that Lua can not write after a point
        methods.add_method("get", |lua, this, name: String| get(lua, *this, &name));
        methods.add_method("set", |lua, this, (name, value): (String, Prop)| {
            set(lua, *this, &name, value)
        });
        methods
            .add_meta_method(MetaMethod::Index, |lua, this, name: String| get(lua, *this, &name));
        methods.add_meta_method(MetaMethod::NewIndex, |lua, this, args: (String, Prop)| {
            set(lua, *this, &args.0, args.1)
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(this.name()));
        methods.add_meta_function(MetaMethod::Eq, is_same_part);

        for (name, push) in [
            ("add_force", Push::Move(Rigidbody::add_force, Rigidbody2D::add_force)),
            ("add_impulse", Push::Move(Rigidbody::add_impulse, Rigidbody2D::add_impulse)),
            ("add_torque", Push::Turn(Rigidbody::add_torque, Rigidbody2D::add_torque)),
            (
                "add_torque_impulse",
                Push::Turn(Rigidbody::add_torque_impulse, Rigidbody2D::add_torque_impulse),
            ),
        ] {
            add_push(methods, name, push);
        }

        for name in ["play", "pause", "stop", "clear"] {
            methods.add_method(name, move |lua, this, ()| ask(lua, *this, name, Prop::Nil));
        }
        methods.add_method("emit", |lua, this, count: Prop| ask(lua, *this, "emit", count));
        methods.add_method("use_preset", |lua, this, preset: Prop| {
            ask(lua, *this, "use_preset", preset)
        });

        methods.add_method("look_at", |lua, this, target: Vector| {
            let target = target.as_vec3().ok_or_else(|| Error::runtime("a vec3 is needed"))?;
            let Part::Component(object, Kind::Transform) = *this else {
                return Err(Error::runtime("look_at needs a transform"));
            };
            shared(lua).access.with(|ctx| {
                let transform = ctx.scene.get_component_mut::<Transform>(object);
                let transform = transform.ok_or_else(|| Error::runtime(this.gone()))?;
                if let Some(rotation) = look(transform.position, target) {
                    transform.set_local_rotation(rotation);
                }
                Ok(())
            })?
        });
    }
}

/// None when the target is at the same place.
pub(crate) fn look(from: Vec3, to: Vec3) -> Option<Quat> {
    let direction = (to - from).try_normalize()?;
    // straight up or down, any side can be the upper one
    let up = if direction.y.abs() > 0.999 { Vec3::Z } else { Vec3::Y };
    let right = direction.cross(up).normalize();
    let axes = Mat3::from_cols(right, right.cross(direction), -direction);
    Some(Quat::from_mat3(&axes))
}
