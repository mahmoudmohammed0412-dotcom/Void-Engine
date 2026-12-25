use std::any::TypeId;

use glam::{Mat3, Quat, Vec3};
use mlua::{Error, Lua, MetaMethod, Result, UserData, UserDataMethods};

use super::properties::{Prop, Properties};
use super::{Vector, handle::is_same_part};
use crate::camera::ViewCamera;
use crate::component::{Material, Mesh, MeshRender, ScriptContext, Transform};
use crate::ecs::{EngineObject, Scene};
use crate::lamp::Lamp;
use crate::lua::lua_host::shared;
use crate::physics::{Collider, Rigidbody};
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiButton, UiImage, UiText};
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
    ViewCamera,
    Portal,
    Rigidbody,
    Collider,
    RectTransform,
    UiText,
    UiImage,
    UiButton,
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
    Effects,
    Graphics,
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
            Self::Camera | Self::Light | Self::Physics | Self::Effects | Self::Graphics => None,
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
            Self::Effects => "effects",
            Self::Graphics => "graphics",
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
            Self::Effects => Some(&scene.effects),
            Self::Graphics => Some(&ctx.engine.graphics),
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
            Self::Effects => &mut scene.effects,
            Self::Graphics => &mut ctx.engine.graphics,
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

/// Adds a function that only works on a Rigidbody.
fn add_push<M: UserDataMethods<Part>>(
    methods: &mut M,
    name: &'static str,
    push: fn(&mut Rigidbody, Vec3),
) {
    methods.add_method(name, move |lua, this, force: Vector| {
        let force = force.as_vec3().ok_or_else(|| Error::runtime("a vec3 is needed"))?;
        let Part::Component(object, Kind::Rigidbody) = *this else {
            return Err(Error::runtime(format!("{name} needs a Rigidbody, not {}", this.name())));
        };
        shared(lua).access.with(|ctx| {
            let body = ctx.scene.get_component_mut::<Rigidbody>(object);
            body.map(|body| push(body, force)).ok_or_else(|| Error::runtime(this.gone()))
        })?
    });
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

        add_push(methods, "add_force", Rigidbody::add_force);
        add_push(methods, "add_impulse", Rigidbody::add_impulse);
        add_push(methods, "add_torque", Rigidbody::add_torque);
        add_push(methods, "add_torque_impulse", Rigidbody::add_torque_impulse);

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
