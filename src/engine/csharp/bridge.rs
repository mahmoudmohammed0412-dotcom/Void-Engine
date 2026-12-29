//! What the C# side can ask the engine. Everything goes through `engine_call`.

use std::cell::{Cell, RefCell};
use std::ptr::{NonNull, null};

use glam::{Vec2, Vec3, Vec4};

use super::csharp_host::CSharpHost;
use crate::audio::AudioSource;
use crate::component::{ScriptContext, Transform, guard};
use crate::core::{KeyCode, MouseCode};
use crate::ecs::{Background, EngineObject};
use crate::log::{self, Level, Place};
use crate::lua::api::{
    Kind, MOST_PLAYERS, Part, Prop, ask_effect, ask_gamepad, ask_particles, ask_source, look,
    player_of, vibrate,
};
use crate::network::Network;
use crate::particle::ParticleSystem;
use crate::physics::{Rigidbody, Rigidbody2D};
use crate::scripting::{add_component, copy_tree, create_object, parent_of, set_layer, spawn};
use crate::vfx::EffectPlayer;

/// The same as in `library/Engine.cs`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct NativeValue {
    kind: i32,
    length: i32,
    id: u32,
    unused: i32,
    vector: [f32; 4],
    number: f64,
    data: *const u8,
}

/// The kinds of `NativeValue`, in the order of `ValueKind` in `library/Engine.cs`.
mod kind {
    pub const NONE: i32 = 0;
    pub const BOOL: i32 = 1;
    pub const NUMBER: i32 = 2;
    pub const WHOLE: i32 = 3;
    pub const TEXT: i32 = 4;
    pub const VEC2: i32 = 5;
    pub const VEC3: i32 = 6;
    pub const VEC4: i32 = 7;
    pub const OBJECT: i32 = 8;
    pub const OBJECTS: i32 = 9;
}

macro_rules! functions {
    ($($name:ident),+ $(,)?) => {
        /// The same order as in `library/Engine.cs`.
        #[derive(Clone, Copy, Debug)]
        pub(super) enum Function { $($name),+ }

        impl Function {
            pub const ALL: &[Self] = &[$(Self::$name),+];
        }
    };
}

functions!(
    Get,
    Set,
    HasComponent,
    AddComponent,
    RemoveComponent,
    IsEnabled,
    SetEnabled,
    Push,
    Particles,
    Effect,
    Source,
    PlaySound,
    Gamepad,
    Vibrate,
    Network,
    LookAt,
    Exists,
    GetName,
    SetName,
    IsActive,
    SetActive,
    GetLayer,
    SetLayer,
    GetParent,
    SetParent,
    Children,
    Destroy,
    Copy,
    FindScript,
    AddScript,
    RemoveScript,
    Find,
    Create,
    Spawn,
    Objects,
    LoadScene,
    Quit,
    SetBackground,
    Sky,
    SetSky,
    SelectedButton,
    SelectButton,
    Raycast,
    Raycast2D,
    Key,
    AnyKey,
    MouseButton,
    MousePlace,
    ShowCursor,
    IsCursorVisible,
    DeltaTime,
    TotalTime,
    RealDeltaTime,
    TimeScale,
    SetTimeScale,
    Log,
    AddType,
    AddField,
    Fail,
    ForgetScript,
);

/// The most values that one call can return.
const RESULTS: usize = 4;

enum Answer {
    One(Prop),
    Objects(Vec<EngineObject>),
    Many([Prop; RESULTS]),
}

impl From<Prop> for Answer {
    fn from(value: Prop) -> Self {
        Self::One(value)
    }
}

type Result<T> = std::result::Result<T, String>;

const NOTHING: NativeValue = NativeValue {
    kind: kind::NONE,
    length: 0,
    id: 0,
    unused: 0,
    vector: [0.0; 4],
    number: 0.0,
    data: null(),
};

impl NativeValue {
    /// A text points into the value.
    pub fn new(value: &Prop) -> Self {
        let vector = |kind, vector: Vec4| Self { kind, vector: vector.to_array(), ..NOTHING };
        match value {
            Prop::Nil => NOTHING,
            Prop::Bool(value) => {
                Self { kind: kind::BOOL, number: f64::from(u8::from(*value)), ..NOTHING }
            }
            Prop::Number(value) => Self { kind: kind::NUMBER, number: *value, ..NOTHING },
            Prop::Whole(value) => Self { kind: kind::WHOLE, number: *value as f64, ..NOTHING },
            Prop::Text(text) => {
                Self { kind: kind::TEXT, length: text.len() as i32, data: text.as_ptr(), ..NOTHING }
            }
            Prop::Vector(value) => match (value.as_vec2(), value.as_vec3(), value.as_vec4()) {
                (Some(value), ..) => vector(kind::VEC2, value.extend(0.0).extend(0.0)),
                (_, Some(value), _) => vector(kind::VEC3, value.extend(0.0)),
                (.., value) => vector(kind::VEC4, value.unwrap_or_default()),
            },
            Prop::Object(object) => Self { kind: kind::OBJECT, id: object.id(), ..NOTHING },
        }
    }

    /// # Safety
    /// A text must have its data.
    unsafe fn read(&self) -> Prop {
        let vector = Vec4::from_array(self.vector);
        match self.kind {
            kind::BOOL => Prop::Bool(self.number != 0.0),
            kind::NUMBER => Prop::Number(self.number),
            kind::WHOLE => Prop::Whole(self.number as i64),
            kind::TEXT => {
                let bytes =
                    unsafe { std::slice::from_raw_parts(self.data, self.length.max(0) as usize) };
                Prop::Text(String::from_utf8_lossy(bytes).into_owned())
            }
            kind::VEC2 => Prop::Vector(vector.truncate().truncate().into()),
            kind::VEC3 => Prop::Vector(vector.truncate().into()),
            kind::VEC4 => Prop::Vector(vector.into()),
            kind::OBJECT => Prop::Object(EngineObject::from_id(self.id)),
            _ => Prop::Nil,
        }
    }
}

#[derive(Clone, Copy)]
struct Current {
    host: NonNull<CSharpHost>,
    ctx: Option<NonNull<ScriptContext<'static>>>,
}

thread_local! {
    static CURRENT: Cell<Option<Current>> = const { Cell::new(None) };
    /// The last answer. C# copies it before it calls again.
    static ANSWER: RefCell<([Prop; RESULTS], Vec<u32>)> =
        const { RefCell::new(([Prop::Nil, Prop::Nil, Prop::Nil, Prop::Nil], Vec::new())) };
}

/// Puts the old one back, also after a panic.
pub(super) struct Restore(Option<Current>);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

/// C# can use the host, and the scene when there is one, until the result is dropped.
pub(super) fn open(host: &CSharpHost, ctx: Option<&mut ScriptContext>) -> Restore {
    let ctx = ctx.map(|ctx| NonNull::from(ctx).cast());
    Restore(CURRENT.replace(Some(Current { host: NonNull::from(host), ctx })))
}

fn host<'a>() -> Result<&'a CSharpHost> {
    let current = CURRENT.get().ok_or("the engine can not be used from another thread")?;
    // SAFETY: the host is there for as long as `open` lives, and it is only used shared
    Ok(unsafe { current.host.as_ref() })
}

/// `run` must not call C#.
pub(super) fn with<R>(run: impl FnOnce(&mut ScriptContext) -> R) -> Result<R> {
    let current = CURRENT.get();
    let Some(Current { host, ctx: Some(mut ctx) }) = current else {
        return Err("the scene can only be used inside a method that the engine calls, \
                    such as Start(). Not in a field, a constructor or another thread"
            .into());
    };
    let _closed = Restore(current);
    CURRENT.set(Some(Current { host, ctx: None }));
    // SAFETY: the context is borrowed until `Restore` of `open` is dropped, and the pointer is
    // not in the cell while this reference lives.
    Ok(run(unsafe { ctx.as_mut() }))
}

/// The values that C# gave to a function.
struct Arguments<'a>(&'a [NativeValue]);

impl Arguments<'_> {
    fn get(&self, index: usize) -> Prop {
        // SAFETY: C# keeps the texts until the end of the call
        self.0.get(index).map_or(Prop::Nil, |value| unsafe { value.read() })
    }

    fn text(&self, index: usize) -> Result<String> {
        match self.get(index) {
            Prop::Text(text) => Ok(text),
            _ => Err("a text is needed, not null".into()),
        }
    }

    fn object(&self, index: usize) -> Result<EngineObject> {
        match self.get(index) {
            Prop::Object(object) => Ok(object),
            _ => Err("an object is needed, not null".into()),
        }
    }

    fn vec3(&self, index: usize) -> Result<Vec3> {
        match self.get(index) {
            Prop::Vector(vector) => vector.as_vec3().ok_or("a Vector3 is needed".into()),
            _ => Err("a Vector3 is needed".into()),
        }
    }

    fn vec2(&self, index: usize) -> Result<Vec2> {
        match self.get(index) {
            Prop::Vector(vector) => vector.as_vec2().ok_or("a Vector2 is needed".into()),
            _ => Err("a Vector2 is needed".into()),
        }
    }

    fn number(&self, index: usize) -> f64 {
        self.0.get(index).map_or(0.0, |value| value.number)
    }

    fn is_true(&self, index: usize) -> bool {
        self.number(index) != 0.0
    }
}

/// Runs something with an object that must exist.
fn with_object<R>(
    object: EngineObject,
    run: impl FnOnce(&mut ScriptContext) -> Result<R>,
) -> Result<R> {
    with(|ctx| {
        if !ctx.scene.contains(object) {
            return Err("this object was destroyed. Ask `if (target)` before you use it".into());
        }
        run(ctx)
    })?
}

/// A component or a script in Rust of an object, or something like the camera.
fn part_of(ctx: &mut ScriptContext, name: &str, object: &Prop) -> Result<Part> {
    match object {
        Prop::Object(object) => {
            if !ctx.scene.contains(*object) {
                return Err("this object was destroyed. Ask `if (target)` before you use it".into());
            }
            let part = Part::find(ctx.scene, *object, name);
            part.ok_or_else(|| format!("{} has no {name}", ctx.scene.name(*object)))
        }
        _ => match name {
            "camera" => Ok(Part::Camera),
            "light" => Ok(Part::Light),
            "global_light" => Ok(Part::GlobalLight),
            "effects" => Ok(Part::Effects),
            "graphics" => Ok(Part::Graphics),
            "audio" => Ok(Part::Audio),
            "gamepad" => Ok(Part::Gamepads),
            "physics2d" => Ok(Part::Physics2D),
            _ => Ok(Part::Physics),
        },
    }
}

/// A force with three numbers is for a Rigidbody, the others are for a Rigidbody2D.
fn push(ctx: &mut ScriptContext, object: EngineObject, how: &str, force: Prop) -> Result<()> {
    let vector = if let Prop::Vector(vector) = &force { Some(vector) } else { None };
    let Some(force) = vector.and_then(|vector| vector.as_vec3()) else {
        let body = ctx.scene.get_component_mut::<Rigidbody2D>(object);
        let body = body.ok_or("the object has no Rigidbody2D any more")?;
        let turn = force.number().unwrap_or_default() as f32;
        let force = vector.and_then(|vector| vector.as_vec2()).unwrap_or_default();
        match how {
            "force" => body.add_force(force),
            "impulse" => body.add_impulse(force),
            "torque" => body.add_torque(turn),
            _ => body.add_torque_impulse(turn),
        }
        return Ok(());
    };
    let body = ctx.scene.get_component_mut::<Rigidbody>(object);
    let body = body.ok_or("the object has no Rigidbody any more")?;
    match how {
        "force" => body.add_force(force),
        "impulse" => body.add_impulse(force),
        "torque" => body.add_torque(force),
        _ => body.add_torque_impulse(force),
    }
    Ok(())
}

fn copy(object: EngineObject, name: Prop) -> Result<EngineObject> {
    if host()?.is_running(object) {
        return Err("an object can not copy itself while its script runs, \
                    let another object do it"
            .into());
    }
    with_object(object, |ctx| {
        let copy = copy_tree(ctx.scene, object, parent_of(ctx.scene, object));
        if let Prop::Text(name) = name {
            let name = ctx.scene.unique_name(&name);
            ctx.scene.rename(copy, &name);
        }
        Ok(copy)
    })
}

fn is_enabled(object: EngineObject, name: &str) -> Result<bool> {
    if let Some(active) = host()?.is_script_active(object, name)? {
        return Ok(active);
    }
    with_object(object, |ctx| {
        let type_id = part_of(ctx, name, &Prop::Object(object))?.type_id();
        Ok(type_id.is_none_or(|type_id| ctx.scene.is_component_active(object, type_id)))
    })
}

fn set_enabled(object: EngineObject, name: &str, active: bool) -> Result<()> {
    if host()?.set_script_active(object, name, active)? {
        return Ok(());
    }
    with_object(object, |ctx| {
        if let Some(type_id) = part_of(ctx, name, &Prop::Object(object))?.type_id() {
            ctx.scene.set_component_active_by_type(object, type_id, active);
        }
        Ok(())
    })
}

fn raycast(arguments: &Arguments) -> Result<Answer> {
    let (origin, direction) = (arguments.vec3(0)?, arguments.vec3(1)?);
    let distance = arguments.number(2) as f32;
    let ignore = arguments.object(3).ok();
    let hit = with(|ctx| ctx.scene.physics.raycast(origin, direction, distance, ignore))?;
    Ok(match hit {
        Some(hit) => Answer::Many([
            Prop::Object(hit.object),
            Prop::Vector(hit.point.into()),
            Prop::Vector(hit.normal.into()),
            Prop::Number(hit.distance.into()),
        ]),
        None => Prop::Nil.into(),
    })
}

fn raycast_2d(arguments: &Arguments) -> Result<Answer> {
    let (origin, direction) = (arguments.vec2(0)?, arguments.vec2(1)?);
    let distance = arguments.number(2) as f32;
    let ignore = arguments.object(3).ok();
    let hit = with(|ctx| ctx.scene.physics_2d.raycast(origin, direction, distance, ignore))?;
    Ok(match hit {
        Some(hit) => Answer::Many([
            Prop::Object(hit.object),
            Prop::Vector(hit.point.into()),
            Prop::Vector(hit.normal.into()),
            Prop::Number(hit.distance.into()),
        ]),
        None => Prop::Nil.into(),
    })
}

fn place(file: Prop, line: f64) -> Option<Place> {
    let Prop::Text(file) = file else { return None };
    // the compiler was told to write the project folder as a point
    let file = file.replace('\\', "/").trim_start_matches("./").to_string();
    (!file.is_empty()).then_some(Place { file, line: line as u32, column: 1 })
}

fn run(function: Function, arguments: &Arguments) -> Result<Answer> {
    let object = || arguments.object(0);
    let text = |index| arguments.text(index);
    let number = |index| arguments.number(index);
    let is_true = |index| arguments.is_true(index);
    let done = |()| Answer::One(Prop::Nil);
    let yes = |value| Answer::One(Prop::Bool(value));
    let maybe = |value: Option<EngineObject>| Answer::One(value.map_or(Prop::Nil, Prop::Object));
    match function {
        Function::Get => {
            let (name, property) = (text(0)?, text(2)?);
            with(|ctx| part_of(ctx, &name, &arguments.get(1))?.get(ctx, &property))?
                .map(Answer::One)
        }
        Function::Set => {
            let (name, property) = (text(0)?, text(2)?);
            let value = arguments.get(3);
            with(|ctx| part_of(ctx, &name, &arguments.get(1))?.set(ctx, &property, value))?
                .map(done)
        }
        Function::HasComponent => {
            let (Ok(object), name) = (object(), text(1)?) else { return Ok(yes(false)) };
            with(|ctx| ctx.scene.contains(object) && Part::find(ctx.scene, object, &name).is_some())
                .map(yes)
        }
        Function::AddComponent => {
            let (object, name) = (object()?, text(1)?);
            let kind = Kind::ALL.iter().find(|kind| kind.name() == name);
            let kind = kind.ok_or_else(|| format!("{name} can not be added"))?;
            with_object(object, |ctx| {
                add_component(ctx.scene, object, *kind);
                Ok(())
            })
            .map(done)
        }
        Function::RemoveComponent => {
            let (object, name) = (object()?, text(1)?);
            if name == Kind::Transform.name() {
                return Err("every object needs its Transform".into());
            }
            with_object(object, |ctx| {
                let part = Part::find(ctx.scene, object, &name);
                if let Some(type_id) = part.and_then(Part::type_id) {
                    ctx.scene.remove_component_by_type(object, type_id);
                }
                Ok(())
            })
            .map(done)
        }
        Function::IsEnabled => is_enabled(object()?, &text(1)?).map(yes),
        Function::SetEnabled => set_enabled(object()?, &text(1)?, is_true(2)).map(done),
        Function::Push => {
            let (object, how, force) = (object()?, text(1)?, arguments.get(2));
            with_object(object, |ctx| push(ctx, object, &how, force)).map(done)
        }
        Function::Particles => {
            let (object, what, value) = (object()?, text(1)?, arguments.get(2));
            with_object(object, |ctx| {
                let system = ctx.scene.get_component_mut::<ParticleSystem>(object);
                let system = system.ok_or("the object has no ParticleSystem any more")?;
                ask_particles(system, &what, value)
            })
            .map(done)
        }
        Function::Effect => {
            let (object, what) = (object()?, text(1)?);
            with_object(object, |ctx| {
                let player = ctx.scene.get_component_mut::<EffectPlayer>(object);
                ask_effect(player.ok_or("the object has no EffectPlayer any more")?, &what)
            })
            .map(done)
        }
        Function::Source => {
            let (object, what) = (object()?, text(1)?);
            with_object(object, |ctx| {
                let source = ctx.scene.get_component_mut::<AudioSource>(object);
                ask_source(source.ok_or("the object has no AudioSource any more")?, &what)
            })
            .map(done)
        }
        Function::PlaySound => {
            let (key, volume, pitch) = (text(0)?, number(1) as f32, number(2) as f32);
            let place = match arguments.get(3) {
                Prop::Nil => None,
                _ => Some(arguments.vec3(3)?),
            };
            with(|ctx| match place {
                Some(place) => ctx.engine.audio.play_at(&key, place, volume, pitch),
                None => ctx.engine.audio.play_with(&key, volume, pitch),
            })
            .map(done)
        }
        Function::Gamepad => {
            let (what, player, button) = (text(0)?, number(1).max(0.0) as usize, text(2)?);
            with(|ctx| match what.as_str() {
                "count" => Ok(Prop::Number(ctx.engine.gamepads.count() as f64)),
                _ => ask_gamepad(&ctx.engine.gamepads, &what, player, &button),
            })?
            .map(Answer::One)
        }
        Function::Vibrate => {
            let player = number(0).max(0.0) as usize;
            let shake = [number(1) as f32, number(2) as f32, number(3) as f32];
            with(|ctx| vibrate(&mut ctx.engine.gamepads, player, shake))?.map(done)
        }
        Function::Network => ask_network(arguments),
        Function::SelectedButton => with(|ctx| ctx.scene.selected_button()).map(maybe),
        Function::SelectButton => {
            let button = object().ok();
            with(|ctx| ctx.scene.select_button(button)).map(done)
        }
        Function::LookAt => {
            let (object, target) = (object()?, arguments.vec3(1)?);
            with_object(object, |ctx| {
                let transform: &mut Transform = ctx.scene.transform_mut(object);
                if let Some(rotation) = look(transform.position, target) {
                    transform.set_local_rotation(rotation);
                }
                Ok(())
            })
            .map(done)
        }

        Function::Exists => {
            let Ok(object) = object() else { return Ok(yes(false)) };
            with(|ctx| ctx.scene.contains(object)).map(yes)
        }
        Function::GetName => {
            let object = object()?;
            with_object(object, |ctx| Ok(Prop::Text(ctx.scene.name(object).to_string())))
                .map(Answer::One)
        }
        Function::SetName => {
            let (object, name) = (object()?, text(1)?);
            with_object(object, |ctx| {
                if ctx.scene.rename(object, &name) {
                    return Ok(());
                }
                Err(format!("the name '{name}' is empty or used by another object"))
            })
            .map(done)
        }
        Function::IsActive => {
            let object = object()?;
            with_object(object, |ctx| Ok(ctx.scene.is_active(object))).map(yes)
        }
        Function::SetActive => {
            let object = object()?;
            with_object(object, |ctx| {
                ctx.scene.set_active(object, is_true(1));
                Ok(())
            })
            .map(done)
        }
        Function::GetLayer => {
            let object = object()?;
            with_object(object, |ctx| Ok(Prop::Whole(ctx.scene.layer(object).into()).into()))
        }
        Function::SetLayer => {
            let (object, layer) = (object()?, number(1));
            with_object(object, |ctx| set_layer(ctx.scene, object, layer)).map(done)
        }
        Function::GetParent => {
            let object = object()?;
            with_object(object, |ctx| Ok(parent_of(ctx.scene, object))).map(maybe)
        }
        Function::SetParent => {
            let (object, parent) = (object()?, arguments.object(1).ok());
            with_object(object, |ctx| {
                if parent.is_some_and(|parent| !ctx.scene.contains(parent)) {
                    return Err("the parent was destroyed".into());
                }
                ctx.scene.set_parent(object, parent);
                Ok(())
            })
            .map(done)
        }
        Function::Children => {
            let object = object()?;
            with_object(object, |ctx| Ok(ctx.scene.children(object))).map(Answer::Objects)
        }
        Function::Destroy => {
            let object = object()?;
            with(|ctx| ctx.scene.destroy_engine_object(object)).map(done)
        }
        Function::Copy => copy(object()?, arguments.get(1)).map(|copy| maybe(Some(copy))),

        Function::FindScript => host()?.find_script(object()?, &text(1)?).map(done),
        Function::AddScript => host()?.add_script(object()?, &text(1)?).map(done),
        Function::RemoveScript => host()?.remove_script(object()?, &text(1)?).map(done),

        Function::Find => {
            let name = text(0)?;
            with(|ctx| ctx.scene.find_engine_object(&name)).map(maybe)
        }
        Function::Create => {
            let (name, shape) = (text(0)?, text(1).ok());
            with(|ctx| create_object(ctx, &name, shape.as_deref()))?
                .map(|object| maybe(Some(object)))
        }
        Function::Spawn => {
            let (name, position) = (text(0)?, arguments.vec3(1).ok());
            with(|ctx| spawn(ctx, &name, position))?.map(|object| maybe(Some(object)))
        }
        Function::Objects => with(|ctx| ctx.scene.objects()).map(Answer::Objects),
        Function::LoadScene => {
            let name = text(0)?;
            with(|ctx| ctx.engine.load_scene(&name)).map(done)
        }
        Function::Quit => with(|ctx| ctx.engine.quit_game()).map(done),
        Function::SetBackground => {
            let background = arguments.vec3(0).map_or(Background::Sky, Background::Color);
            with(|ctx| ctx.scene.background = background).map(done)
        }
        Function::Sky => with(|ctx| ctx.scene.sky.clone()).map(|sky| Answer::One(Prop::Text(sky))),
        Function::SetSky => {
            let sky = text(0)?;
            with(|ctx| {
                ctx.scene.background = Background::Sky;
                ctx.scene.sky = sky;
            })
            .map(done)
        }
        Function::Raycast => raycast(arguments),
        Function::Raycast2D => raycast_2d(arguments),

        Function::Key => {
            let code = number(1) as i32;
            let key = KeyCode::ALL.into_iter().find(|key| *key as i32 == code);
            let key = key.ok_or("there is no such key")?;
            with(|ctx| {
                let input = &ctx.engine.input;
                match number(0) as i32 {
                    0 => input.is_key_down(key),
                    1 => input.is_key_pressed(key),
                    _ => input.is_key_released(key),
                }
            })
            .map(yes)
        }
        Function::AnyKey => with(|ctx| ctx.engine.input.is_any_key_pressed()).map(yes),
        Function::MouseButton => {
            let button = match number(1) as i32 {
                0 => MouseCode::LEFT,
                1 => MouseCode::RIGHT,
                _ => MouseCode::MIDDLE,
            };
            with(|ctx| {
                let mouse = &ctx.engine.mouse;
                match number(0) as i32 {
                    0 => mouse.is_button_down(button),
                    1 => mouse.is_button_pressed(button),
                    _ => mouse.is_button_released(button),
                }
            })
            .map(yes)
        }
        Function::MousePlace => with(|ctx| {
            let mouse = &ctx.engine.mouse;
            let place = match number(0) as i32 {
                0 => Vec2::new(mouse.x() as f32, mouse.y() as f32),
                _ => Vec2::new(mouse.delta_x(), mouse.delta_y()),
            };
            Prop::Vector(place.into()).into()
        }),
        Function::ShowCursor => with(|ctx| match is_true(0) {
            true => ctx.engine.mouse.show_cursor(),
            false => ctx.engine.mouse.hide_cursor(),
        })
        .map(done),
        Function::IsCursorVisible => with(|ctx| ctx.engine.mouse.is_cursor_visible()).map(yes),
        Function::DeltaTime => with(|ctx| Prop::Number(ctx.engine.time.delta().into()).into()),
        Function::TotalTime => with(|ctx| Prop::Number(ctx.engine.time.total().into()).into()),
        Function::RealDeltaTime => {
            with(|ctx| Prop::Number(ctx.engine.time.real_delta().into()).into())
        }
        Function::TimeScale => with(|ctx| Prop::Number(ctx.engine.time.scale.into()).into()),
        Function::SetTimeScale => with(|ctx| ctx.engine.time.scale = number(0) as f32).map(done),

        // also works in a constructor and in another thread
        Function::Log => {
            let level = match number(0) as i32 {
                0 => Level::Info,
                1 => Level::Warning,
                _ => Level::Error,
            };
            log::write(level, text(1)?, place(arguments.get(2), number(3)));
            Ok(Prop::Nil.into())
        }
        Function::AddType => {
            host()?.add_type(text(0)?);
            Ok(done(()))
        }
        Function::AddField => {
            host()?.add_field(text(0)?, arguments.get(1), text(2).ok());
            Ok(done(()))
        }
        Function::Fail => {
            host()?.fail(text(0)?, place(arguments.get(1), number(2)));
            Ok(done(()))
        }
        Function::ForgetScript => {
            host()?.forget_script(object()?, &text(1)?);
            Ok(done(()))
        }
    }
}

/// The first value says what, as in the functions of `Network` in `library/World.cs`.
fn ask_network(arguments: &Arguments) -> Result<Answer> {
    let what = arguments.text(0)?;
    let done = |()| Prop::Nil.into();
    let port = arguments.number(2) as u16;
    let whole = |value: usize| Prop::Whole(value as i64).into();
    let text = |text: &str| Prop::Text(text.to_string());
    match what.as_str() {
        "host" => {
            let players = arguments.number(1).max(0.0) as usize;
            let players = if players == 0 { MOST_PLAYERS } else { players };
            with(|ctx| ctx.engine.network.host(port, players))?.map(done)
        }
        "join" => {
            let address = arguments.text(1)?;
            with(|ctx| ctx.engine.network.join(&address, port)).map(done)
        }
        "stop" => with(|ctx| ctx.engine.network.stop()).map(done),
        "state" => with(|ctx| text(ctx.engine.network.state().name()).into()),
        "id" => with(|ctx| whole(ctx.engine.network.id().into())),
        "players" => {
            let players = with(|ctx| ctx.engine.network.players())?;
            let players: Vec<_> = players.iter().map(u8::to_string).collect();
            Ok(text(&players.join(" ")).into())
        }
        "addresses" => Ok(text(&Network::addresses().join(" ")).into()),
        "send" | "send_fast" => {
            let message = arguments.text(1)?;
            let player = match arguments.number(2) {
                0.0 => None,
                player => Some(player_of(player)?),
            };
            with(|ctx| match what.as_str() {
                "send" => ctx.engine.network.send(&message, player),
                _ => ctx.engine.network.send_fast(&message, player),
            })?
            .map(done)
        }
        "receive" => with(|ctx| match ctx.engine.network.receive() {
            Some(event) => {
                let player = Prop::Whole(event.player().into());
                Answer::Many([text(event.name()), player, text(event.text()), Prop::Nil])
            }
            None => Prop::Nil.into(),
        }),
        _ => Err(format!("the network has no {what}")),
    }
}

/// C# calls it for everything. Returns 0 and the reason as a text when it did not work.
pub(super) extern "C" fn engine_call(
    function: i32,
    arguments: *const NativeValue,
    count: i32,
    results: *mut NativeValue,
) -> i32 {
    // SAFETY: C# has room for `count` arguments and `RESULTS` results
    let (arguments, results) = unsafe {
        (
            Arguments(std::slice::from_raw_parts(arguments, count.max(0) as usize)),
            std::slice::from_raw_parts_mut(results, RESULTS),
        )
    };
    // a panic must not go through C#
    let answer = guard(|| match Function::ALL.get(function as usize) {
        Some(function) => run(*function, &arguments),
        None => Err("the C# part of the engine is another version".into()),
    });
    let (answer, worked) = match answer.map_err(|panic| panic.text).flatten() {
        Ok(answer) => (answer, true),
        Err(text) => (Prop::Text(text).into(), false),
    };
    ANSWER.with_borrow_mut(|(values, ids)| {
        results.fill(NOTHING);
        match answer {
            Answer::One(value) => values[0] = value,
            Answer::Many(many) => *values = many,
            Answer::Objects(objects) => {
                ids.clear();
                ids.extend(objects.iter().map(|object| object.id()));
                let (length, data) = (ids.len() as i32, ids.as_ptr().cast());
                results[0] = NativeValue { kind: kind::OBJECTS, length, data, ..NOTHING };
                return;
            }
        }
        for (result, value) in results.iter_mut().zip(values.iter()) {
            *result = NativeValue::new(value);
        }
    });
    i32::from(worked)
}
