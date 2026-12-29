use glam::{Vec2, Vec3, Vec4};
use mlua::{FromLua, IntoLua, Lua, Value};

use super::vector::kind;
use super::{Handle, Vector, object_of};
use crate::audio::{Audio, AudioSource};
use crate::camera::{CameraOutput, ECamera, Layout, Projection, ViewCamera, ViewTarget};
use crate::component::{Material, Mesh, MeshRender, Transform};
use crate::ecs::EngineObject;
use crate::graphics::{Graphics, Quality};
use crate::graphics_card::GraphicsCard;
use crate::input::Gamepads;
use crate::lamp::{Lamp, LampKind};
use crate::light::{GlobalLight, Light};
use crate::particle::{EmitShape, OverLife, ParticleBlend, ParticleSystem};
use crate::physics::{
    Collider, Collider2D, Collider2DShape, ColliderShape, PhysicsWorld, PhysicsWorld2D, Rigidbody,
    Rigidbody2D,
};
use crate::reflect::FieldValue;
use crate::render::{Effects, ReflectionProbe, ScreenEffect};
use crate::shader::UniformValue;
use crate::sprite::SpriteRender;
use crate::ui::{
    Align, Anchor, CrossAlign, LayoutAlign, RectTransform, UiButton, UiImage, UiLayout,
    UiLayoutKind, UiText,
};
use crate::vfx::{EffectPart, EffectPlayer};
use crate::view::Portal;

/// A value between Lua and the engine.
#[derive(Clone)]
pub(crate) enum Prop {
    Nil,
    Bool(bool),
    Number(f64),
    Whole(i64),
    Text(String),
    Vector(Vector),
    Object(EngineObject),
}

impl IntoLua for Prop {
    fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
        match self {
            Self::Nil => Ok(Value::Nil),
            Self::Bool(value) => value.into_lua(lua),
            Self::Number(value) => value.into_lua(lua),
            Self::Whole(value) => value.into_lua(lua),
            Self::Text(value) => value.into_lua(lua),
            Self::Vector(value) => value.into_lua(lua),
            Self::Object(value) => Handle(value).into_lua(lua),
        }
    }
}

impl FromLua for Prop {
    fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
        Ok(match &value {
            Value::Nil => Self::Nil,
            Value::Boolean(value) => Self::Bool(*value),
            Value::Integer(value) => Self::Whole(*value),
            Value::Number(value) => Self::Number(*value),
            Value::String(value) => Self::Text(value.to_string_lossy()),
            other => {
                if let Some(object) = object_of(other) {
                    return Ok(Self::Object(object));
                }
                let vector = other.as_userdata().and_then(|data| data.borrow::<Vector>().ok());
                let vector = vector.ok_or_else(|| {
                    mlua::Error::runtime(format!("{} can not be used here", kind(other)))
                })?;
                Self::Vector(vector.clone())
            }
        })
    }
}

impl From<FieldValue> for Prop {
    fn from(value: FieldValue) -> Self {
        match value {
            FieldValue::Int(value) => Self::Whole(value.into()),
            FieldValue::Float(value) => Self::Number(value.into()),
            FieldValue::Bool(value) => Self::Bool(value),
            FieldValue::Vec3(value) => Self::Vector(value.into()),
            FieldValue::Text(value) => Self::Text(value),
            FieldValue::Object(value) => value.map_or(Self::Nil, Self::Object),
        }
    }
}

impl Prop {
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Whole(value) => Some(*value as f64),
            _ => None,
        }
    }

    /// The same kind of value as `old`, for a field of a Rust script.
    pub fn into_field(self, old: &FieldValue) -> Option<FieldValue> {
        Some(match old {
            FieldValue::Int(_) => FieldValue::Int(PropType::from_prop(self)?),
            FieldValue::Float(_) => FieldValue::Float(PropType::from_prop(self)?),
            FieldValue::Bool(_) => FieldValue::Bool(PropType::from_prop(self)?),
            FieldValue::Vec3(_) => FieldValue::Vec3(PropType::from_prop(self)?),
            FieldValue::Text(_) => FieldValue::Text(PropType::from_prop(self)?),
            FieldValue::Object(_) => FieldValue::Object(match self {
                Self::Nil => None,
                Self::Object(object) => Some(object),
                _ => return None,
            }),
        })
    }

    /// The same kind of value as `old`, for a shader.
    pub fn into_uniform(self, old: &UniformValue) -> Option<UniformValue> {
        Some(match old {
            UniformValue::Float(_) => UniformValue::Float(PropType::from_prop(self)?),
            UniformValue::Int(_) => UniformValue::Int(PropType::from_prop(self)?),
            UniformValue::Bool(_) => UniformValue::Bool(PropType::from_prop(self)?),
            UniformValue::Vec2(_) => UniformValue::Vec2(PropType::from_prop(self)?),
            UniformValue::Vec3(_) => UniformValue::Vec3(PropType::from_prop(self)?),
            UniformValue::Vec4(_) => UniformValue::Vec4(PropType::from_prop(self)?),
            UniformValue::Mat4(_) | UniformValue::Texture(_) | UniformValue::Cubemap(_) => {
                return None;
            }
        })
    }

    pub fn of_uniform(value: &UniformValue) -> Option<Self> {
        Some(match value {
            UniformValue::Float(value) => value.to_prop(),
            UniformValue::Int(value) => value.to_prop(),
            UniformValue::Bool(value) => value.to_prop(),
            UniformValue::Vec2(value) => value.to_prop(),
            UniformValue::Vec3(value) => value.to_prop(),
            UniformValue::Vec4(value) => value.to_prop(),
            UniformValue::Mat4(_) | UniformValue::Texture(_) | UniformValue::Cubemap(_) => {
                return None;
            }
        })
    }
}

/// A type that a field of a component can have.
trait PropType: Sized {
    /// For the error message.
    const NEEDS: &str;

    fn to_prop(&self) -> Prop;

    fn from_prop(prop: Prop) -> Option<Self>;
}

impl PropType for f32 {
    const NEEDS: &str = "a number";

    fn to_prop(&self) -> Prop {
        Prop::Number((*self).into())
    }

    fn from_prop(prop: Prop) -> Option<Self> {
        prop.number().map(|number| number as Self)
    }
}

macro_rules! whole_number {
    ($($type:ty),+) => {
        $(impl PropType for $type {
            const NEEDS: &str = "a whole number";

            fn to_prop(&self) -> Prop {
                Prop::Whole((*self).into())
            }

            /// The part after the point is cut, so `frame = time.total() * 8` works.
            fn from_prop(prop: Prop) -> Option<Self> {
                prop.number().map(|number| number as Self)
            }
        })+
    };
}

whole_number!(i32, u32);

impl PropType for bool {
    const NEEDS: &str = "true or false";

    fn to_prop(&self) -> Prop {
        Prop::Bool(*self)
    }

    fn from_prop(prop: Prop) -> Option<Self> {
        let Prop::Bool(value) = prop else { return None };
        Some(value)
    }
}

impl PropType for String {
    const NEEDS: &str = "a text";

    fn to_prop(&self) -> Prop {
        Prop::Text(self.clone())
    }

    fn from_prop(prop: Prop) -> Option<Self> {
        match prop {
            Prop::Text(value) => Some(value),
            // `label.text = score`
            Prop::Whole(value) => Some(value.to_string()),
            Prop::Number(value) => Some(value.to_string()),
            _ => None,
        }
    }
}

impl PropType for Option<String> {
    const NEEDS: &str = "a text or nil";

    fn to_prop(&self) -> Prop {
        self.clone().map_or(Prop::Nil, Prop::Text)
    }

    fn from_prop(prop: Prop) -> Option<Self> {
        match prop {
            Prop::Nil => Some(None),
            Prop::Text(value) => Some(Some(value)),
            _ => None,
        }
    }
}

macro_rules! vector {
    ($($type:ty, $get:ident, $needs:literal);+ $(;)?) => {
        $(impl PropType for $type {
            const NEEDS: &str = $needs;

            fn to_prop(&self) -> Prop {
                Prop::Vector((*self).into())
            }

            fn from_prop(prop: Prop) -> Option<Self> {
                let Prop::Vector(vector) = prop else { return None };
                vector.$get()
            }
        })+
    };
}

vector! {
    Vec2, as_vec2, "a vec2";
    Vec3, as_vec3, "a vec3";
    Vec4, as_vec4, "a vec4";
}

macro_rules! choice {
    ($($type:ty, $needs:literal);+ $(;)?) => {
        $(impl PropType for $type {
            const NEEDS: &str = $needs;

            fn to_prop(&self) -> Prop {
                Prop::Text(self.name().to_string())
            }

            fn from_prop(prop: Prop) -> Option<Self> {
                let Prop::Text(name) = prop else { return None };
                Self::ALL.into_iter().find(|value| same_name(value.name(), &name))
            }
        })+
    };
}

choice! {
    Anchor, "a place such as \"Top Left\", \"Center\" or \"Stretch\"";
    Align, "\"Left\", \"Center\" or \"Right\"";
    UiLayoutKind, "\"Row\", \"Column\" or \"Grid\"";
    LayoutAlign, "\"Start\", \"Center\", \"End\" or \"Space Between\"";
    CrossAlign, "\"Start\", \"Center\", \"End\" or \"Stretch\"";
    Quality, "\"Low\", \"Medium\" or \"High\"";
    GraphicsCard, "\"Automatic\", \"Power Saving\" or \"Fast\"";
    LampKind, "\"Point\", \"Spot\" or \"Directional\"";
    EmitShape, "\"Cone\", \"Sphere\", \"Circle\" or \"Box\"";
    ParticleBlend, "\"Normal\" or \"Add\"";
    Projection, "\"Perspective\" or \"Orthographic\"";
    ViewTarget, "\"Screen\" or \"Texture\"";
    Layout, "a place such as \"Full Screen\", \"Left Half\", \"Top Right\" or \"Corner\"";
}

/// `Top Left` is the same as `topleft`.
fn same_name(a: &str, b: &str) -> bool {
    let letters = |text: &str| -> Vec<char> {
        text.chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
    };
    letters(a) == letters(b)
}

/// What scripts can read and change by name.
pub(crate) trait Properties {
    fn names(&self) -> Vec<String>;

    /// None when there is no such property.
    fn property(&self, name: &str) -> Option<Prop>;

    /// None when there is no such property, and an error when the value does not fit.
    fn set_property(&mut self, name: &str, value: Prop) -> Option<Result<(), String>>;
}

fn put<T: PropType>(place: &mut T, name: &str, value: Prop) -> Result<(), String> {
    *place = T::from_prop(value).ok_or_else(|| format!("{name} must be {}", T::NEEDS))?;
    Ok(())
}

/// A property that is not a plain field.
struct Extra<T> {
    name: &'static str,
    /// None when the component does not have it right now.
    get: fn(&T) -> Option<Prop>,
    set: fn(&mut T, Prop) -> Result<(), String>,
}

/// The names of the fields. `position: transform.position` is a field inside another one.
macro_rules! properties {
    ($type:ty { $($name:ident $(: $($path:ident).+)?),* $(,)? }) => {
        properties!($type { $($name $(: $($path).+)?),* } []);
    };
    ($type:ty { $($name:ident $(: $($path:ident).+)?),* $(,)? } $extras:expr) => {
        impl Properties for $type {
            fn names(&self) -> Vec<String> {
                let extras: &[Extra<Self>] = &$extras;
                let extras = extras.iter().filter(|extra| (extra.get)(self).is_some());
                let names = [$(stringify!($name)),*];
                names.into_iter().chain(extras.map(|extra| extra.name)).map(str::to_string).collect()
            }

            fn property(&self, _name: &str) -> Option<Prop> {
                $(if _name == stringify!($name) {
                    return Some(properties!(@place self $name $($($path).+)?).to_prop());
                })*
                let extras: &[Extra<Self>] = &$extras;
                extras.iter().find(|extra| extra.name == _name).and_then(|extra| (extra.get)(self))
            }

            fn set_property(&mut self, _name: &str, _value: Prop) -> Option<Result<(), String>> {
                $(if _name == stringify!($name) {
                    return Some(put(
                        &mut properties!(@place self $name $($($path).+)?), _name, _value,
                    ));
                })*
                let extras: &[Extra<Self>] = &$extras;
                let extra = extras.iter().find(|extra| extra.name == _name)?;
                (extra.get)(self).is_some().then(|| (extra.set)(self, _value))
            }
        }
    };
    (@place $self:ident $name:ident) => { $self.$name };
    (@place $self:ident $name:ident $($path:ident).+) => { $self.$($path).+ };
}

properties!(Transform { position, rotation, scale });
properties!(Mesh {});
properties!(MeshRender { cast_shadows });
properties!(UiButton { navigation });
properties!(SpriteRender {
    texture,
    color,
    size,
    layer,
    flip_x,
    flip_y,
    pixel_art,
    columns,
    rows,
    frame,
});
properties!(Lamp {
    kind,
    color,
    intensity,
    range,
    angle,
    softness,
    shadow_strength,
    from_position,
});
properties!(GlobalLight { color, intensity });
properties!(RectTransform { anchor, position, size, grow, fit });
properties!(UiLayout { kind, columns, spacing, padding, align, cross_align });
properties!(UiText { text, size, color, align, shadow });
properties!(UiImage { texture, color, fill, rounding });
properties!(Audio { volume });
properties!(Gamepads { dead_zone, vibration });
properties!(PhysicsWorld { gravity });
properties!(PhysicsWorld2D { gravity });
properties!(Effects {
    exposure,
    glow,
    glow_threshold,
    soft_highlights,
    contrast,
    saturation,
    tint,
    vignette,
    sun_shafts,
    lens_flare,
    speed_blur,
    fringe,
    grain,
    ambient_occlusion,
    ambient_occlusion_radius,
});
properties!(Light {
    position: transform.position,
    rotation: transform.rotation,
    color,
    intensity,
    enabled,
    shadow_strength,
});

/// `get` and `set` are functions of the type.
macro_rules! extra {
    ($name:literal, $get:expr, $set:expr) => {
        Extra { name: $name, get: |this| Some($get(this)?.to_prop()), set: $set }
    };
}

/// The first or the last key of a value over the life of a particle.
fn end_key<T: Copy>(keys: &OverLife<T>, last: bool) -> Option<T> {
    let key = if last { keys.keys.last() } else { keys.keys.first() };
    key.map(|key| key.value)
}

fn set_end_key<T>(keys: &mut OverLife<T>, last: bool, name: &str, value: Prop) -> Result<(), String>
where
    T: PropType + Copy + std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>,
{
    let value = T::from_prop(value).ok_or_else(|| format!("{name} must be {}", T::NEEDS))?;
    if keys.keys.len() < 2 {
        let old = end_key(keys, false).unwrap_or(value);
        *keys = OverLife::line(old, old);
    }
    let key = if last { keys.keys.last_mut() } else { keys.keys.first_mut() };
    if let Some(key) = key {
        key.value = value;
    }
    Ok(())
}

fn particle_count(_: &mut ParticleSystem, _: Prop) -> Result<(), String> {
    Err("it can not be changed, use emit, play, stop or clear".into())
}

properties!(ParticleSystem {
    play_on_start,
    looping,
    duration,
    rate,
    burst,
    max_particles,
    destroy_on_end,
    shape,
    radius,
    angle,
    box_size,
    flat,
    follow: local,
    lifetime,
    lifetime_random,
    speed,
    speed_random,
    size,
    size_random,
    gravity,
    drag,
    spin,
    random_rotation,
    texture,
    pixel_art,
    columns,
    rows,
    random_frame,
    blend,
    color,
    brightness,
    stretch,
    layer,
} [
    extra!(
        "start_color",
        |this: &Self| Some(end_key(&this.colors, false).unwrap_or(Vec4::ONE)),
        |this, value| set_end_key(&mut this.colors, false, "start_color", value)
    ),
    extra!(
        "end_color",
        |this: &Self| Some(end_key(&this.colors, true).unwrap_or(Vec4::ONE)),
        |this, value| set_end_key(&mut this.colors, true, "end_color", value)
    ),
    extra!(
        "start_size",
        |this: &Self| Some(end_key(&this.sizes, false).unwrap_or(1.0)),
        |this, value| set_end_key(&mut this.sizes, false, "start_size", value)
    ),
    extra!(
        "end_size",
        |this: &Self| Some(end_key(&this.sizes, true).unwrap_or(1.0)),
        |this, value| set_end_key(&mut this.sizes, true, "end_size", value)
    ),
    extra!("count", |this: &Self| Some(this.count() as u32), particle_count),
    extra!("is_playing", |this: &Self| Some(this.is_playing()), particle_count),
]);

fn source_state(_: &mut AudioSource, _: Prop) -> Result<(), String> {
    Err("it can not be changed, use play, pause or stop".into())
}

properties!(AudioSource { sound, play_on_start, looping, volume, pitch, in_3d, near, far } [
    extra!("time", |this: &Self| Some(this.time()), source_state),
    extra!("is_playing", |this: &Self| Some(this.is_playing()), source_state),
]);
fn effect_state(_: &mut EffectPlayer, _: Prop) -> Result<(), String> {
    Err("it can not be changed, use play or stop".into())
}

properties!(EffectPlayer { play_on_start, looping, loop_delay, destroy_on_end } [
    extra!("time", |this: &Self| Some(this.time()), effect_state),
    extra!("is_playing", |this: &Self| Some(this.is_playing()), effect_state),
]);
properties!(EffectPart { start, length, fade_in, fade_out, start_scale, end_scale });

properties!(Graphics { anti_aliasing, texture_sharpness, shadows, shadow_distance, hdr, render_scale, ambient_occlusion, vsync, fps_limit, card } [
    extra!(
        "quality",
        |this: &Self| Some(this.quality().map_or("Custom", Quality::name).to_string()),
        |this, value| {
            let mut quality = Quality::High;
            put(&mut quality, "quality", value)?;
            this.set_quality(quality);
            Ok(())
        }
    ),
]);

fn layout_name(output: &CameraOutput) -> String {
    output.layout().map_or("Custom", Layout::name).to_string()
}

fn set_layout(output: &mut CameraOutput, value: Prop) -> Result<(), String> {
    let mut layout = Layout::FullScreen;
    put(&mut layout, "layout", value)?;
    output.set_layout(layout);
    Ok(())
}

/// `~(1 << 3)` is a negative number, and it means all layers without layer 3.
fn set_layers(output: &mut CameraOutput, value: Prop) -> Result<(), String> {
    let layers = value.number().ok_or("layers must be a whole number")?;
    output.layers = layers as i64 as u32 & CameraOutput::ALL_LAYERS;
    Ok(())
}

properties!(Portal { exit });
properties!(ScreenEffect { scale, smoothing, order });
properties!(ReflectionProbe { size, intensity, blend, box_projection, resolution, realtime });
properties!(ViewCamera {
    projection,
    fov,
    near,
    far,
    size,
    target,
    texture,
    texture_width,
    texture_height,
    main,
    fly,
    speed,
    sensitivity,
    area_position: output.area_position,
    area_size: output.area_size,
    order: output.order,
    show_ui: output.show_ui,
    ui_scale: output.ui_scale,
} [
    extra!("layout", |this: &Self| Some(layout_name(&this.output)), |this, value| {
        set_layout(&mut this.output, value)
    }),
    extra!("layers", |this: &Self| Some(this.output.layers), |this, value| {
        set_layers(&mut this.output, value)
    }),
]);

fn read_only(_: &mut ECamera, _: Prop) -> Result<(), String> {
    Err("it can not be changed, turn the camera with rotation".into())
}

properties!(ECamera {
    position: transform.position,
    rotation: transform.rotation,
    projection,
    size,
    near,
    far,
    speed,
    sensitivity,
    enabled,
    shown,
    area_position: output.area_position,
    area_size: output.area_size,
    order: output.order,
    show_ui: output.show_ui,
    ui_scale: output.ui_scale,
} [
    extra!("layout", |this: &Self| Some(layout_name(&this.output)), |this, value| {
        set_layout(&mut this.output, value)
    }),
    extra!("layers", |this: &Self| Some(this.output.layers), |this, value| {
        set_layers(&mut this.output, value)
    }),
    extra!("fov", |this: &Self| Some(this.fov()), |this, value| {
        let mut fov = this.fov();
        put(&mut fov, "fov", value)?;
        this.set_fov(fov);
        Ok(())
    }),
    extra!("forward", |this: &Self| Some(this.front()), read_only),
    extra!("right", |this: &Self| Some(this.right()), read_only),
    extra!("up", |this: &Self| Some(this.up()), read_only),
]);

properties!(
    Rigidbody {
        mass,
        drag,
        angular_drag,
        use_gravity,
        is_kinematic,
        continuous,
        velocity,
        angular_velocity,
    }[extra!("flat", |this: &Self| Some(this.is_flat()), |this, value| {
        let mut flat = this.is_flat();
        put(&mut flat, "flat", value)?;
        this.set_flat(flat);
        Ok(())
    })]
);

properties!(Rigidbody2D {
    mass,
    drag,
    angular_drag,
    gravity_scale,
    is_kinematic,
    continuous,
    freeze_rotation,
    velocity,
    angular_velocity,
});

fn size_of(collider: &mut Collider) -> Option<&mut Vec3> {
    match &mut collider.shape {
        ColliderShape::Box { size } => Some(size),
        _ => None,
    }
}

fn radius_of(collider: &mut Collider) -> Option<&mut f32> {
    match &mut collider.shape {
        ColliderShape::Sphere { radius } | ColliderShape::Capsule { radius, .. } => Some(radius),
        _ => None,
    }
}

fn height_of(collider: &mut Collider) -> Option<&mut f32> {
    match &mut collider.shape {
        ColliderShape::Capsule { height, .. } => Some(height),
        _ => None,
    }
}

/// A part of the shape that only some shapes have.
macro_rules! shape {
    ($name:literal, $place:ident) => {
        Extra {
            name: $name,
            get: |this: &Self| $place(&mut this.clone()).map(|value| value.to_prop()),
            set: |this, value| match $place(this) {
                Some(place) => put(place, $name, value),
                None => Err(concat!("this shape has no ", $name).into()),
            },
        }
    };
}

properties!(Collider { center, is_trigger, friction, bounciness } [
    extra!("shape", |this: &Self| Some(this.shape.name().to_string()), |this, value| {
        let mut name = String::new();
        put(&mut name, "shape", value)?;
        let shape = ColliderShape::ALL.into_iter().find(|shape| same_name(shape.name(), &name));
        this.shape = shape.ok_or("shape must be \"Box\", \"Sphere\", \"Capsule\" or \"Mesh\"")?;
        Ok(())
    }),
    shape!("size", size_of),
    shape!("radius", radius_of),
    shape!("height", height_of),
]);

fn size_2d(collider: &mut Collider2D) -> Option<&mut Vec2> {
    match &mut collider.shape {
        Collider2DShape::Box { size } => Some(size),
        _ => None,
    }
}

fn radius_2d(collider: &mut Collider2D) -> Option<&mut f32> {
    match &mut collider.shape {
        Collider2DShape::Circle { radius } | Collider2DShape::Capsule { radius, .. } => {
            Some(radius)
        }
        _ => None,
    }
}

fn height_2d(collider: &mut Collider2D) -> Option<&mut f32> {
    match &mut collider.shape {
        Collider2DShape::Capsule { height, .. } => Some(height),
        _ => None,
    }
}

properties!(Collider2D { center, is_trigger, one_way, friction, bounciness } [
    extra!("shape", |this: &Self| Some(this.shape.name().to_string()), |this, value| {
        let mut name = String::new();
        put(&mut name, "shape", value)?;
        let shape = Collider2DShape::all().into_iter().find(|s| same_name(s.name(), &name));
        this.shape = shape.ok_or("shape must be \"Box\", \"Circle\", \"Capsule\" or \"Polygon\"")?;
        Ok(())
    }),
    shape!("size", size_2d),
    shape!("radius", radius_2d),
    shape!("height", height_2d),
]);

impl Properties for Material {
    fn names(&self) -> Vec<String> {
        self.properties()
            .filter(|(_, value)| value.is_some_and(|value| Prop::of_uniform(value).is_some()))
            .map(|(name, _)| name.to_string())
            .collect()
    }

    fn property(&self, name: &str) -> Option<Prop> {
        Prop::of_uniform(self.get_uniform(name)?)
    }

    fn set_property(&mut self, name: &str, value: Prop) -> Option<Result<(), String>> {
        let old = self.get_uniform(name)?;
        let glsl_type = old.glsl_type();
        let Some(value) = value.into_uniform(old) else {
            return Some(Err(format!("{name} is a {glsl_type} in the shader")));
        };
        self.set_uniform(name, value);
        if name == "color" {
            // with these two, the default shader shows the mesh colors or the texture
            for name in ["hasColor", "hasTexture"] {
                if matches!(self.get_uniform(name), Some(UniformValue::Bool(true))) {
                    self.set_uniform(name, false);
                }
            }
        }
        Some(Ok(()))
    }
}
