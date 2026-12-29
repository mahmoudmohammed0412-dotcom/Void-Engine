use std::sync::OnceLock;

use mlua::{Error, Lua, Result, Table, Value, Variadic};

use super::module::Module;
use super::properties::Prop;
use super::vector::kind;
use super::{Handle, Part, Vector, gamepad, network, object_of};
use crate::component::ScriptContext;
use crate::core::{KeyCode, MouseCode};
use crate::ecs::Background;
use crate::input::{Input, Mouse};
use crate::log::{self, Level, Place};
use crate::lua::lua_host::shared;
use crate::scripting::{create_object, spawn};

fn with<R>(lua: &Lua, run: impl FnOnce(&mut ScriptContext) -> R) -> Result<R> {
    shared(lua).access.with(run)
}

/// `"W"`, `"Space"`, `"LeftShift"`: the names of `KeyCode`, big or small letters.
fn key(name: &str) -> Result<KeyCode> {
    static NAMES: OnceLock<Vec<(String, KeyCode)>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        KeyCode::ALL.iter().map(|key| (format!("{key:?}").to_lowercase(), *key)).collect()
    });
    let digits = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    let name = name.to_lowercase();
    let digit = name.parse::<usize>().ok().and_then(|digit| digits.get(digit));
    let wanted = digit.map_or(name.as_str(), |digit| digit);
    let found = names.iter().find(|(other, _)| other == wanted).map(|(_, key)| *key);
    found.ok_or_else(|| {
        Error::runtime(format!("there is no key '{name}'. Use a name such as \"W\" or \"Space\""))
    })
}

fn button(name: &str) -> Result<MouseCode> {
    match name.to_lowercase().as_str() {
        "left" => Ok(MouseCode::LEFT),
        "right" => Ok(MouseCode::RIGHT),
        "middle" => Ok(MouseCode::MIDDLE),
        _ => Err(Error::runtime("the mouse buttons are \"Left\", \"Right\" and \"Middle\"")),
    }
}

/// The name of a function that asks about a key or a button.
type Question<T, K> = (&'static str, fn(&T, K) -> bool);

fn register_input(lua: &Lua) -> Result<()> {
    let input = Module::new(lua, "input")?;
    let questions: [Question<Input, KeyCode>; 3] = [
        ("is_key_down", Input::is_key_down),
        ("is_key_pressed", Input::is_key_pressed),
        ("is_key_released", Input::is_key_released),
    ];
    for (name, ask) in questions {
        input.add(name, move |lua, name: String| {
            let key = key(&name)?;
            with(lua, |ctx| ask(&ctx.engine.input, key))
        })?;
    }
    input.add("is_any_key_pressed", |lua, ()| {
        with(lua, |ctx| ctx.engine.input.is_any_key_pressed())
    })?;

    let mouse = Module::new(lua, "mouse")?;
    let questions: [Question<Mouse, MouseCode>; 3] = [
        ("is_button_down", Mouse::is_button_down),
        ("is_button_pressed", Mouse::is_button_pressed),
        ("is_button_released", Mouse::is_button_released),
    ];
    for (name, ask) in questions {
        mouse.add(name, move |lua, name: String| {
            let button = button(&name)?;
            with(lua, |ctx| ask(&ctx.engine.mouse, button))
        })?;
    }
    mouse.add("x", |lua, ()| with(lua, |ctx| ctx.engine.mouse.x()))?;
    mouse.add("y", |lua, ()| with(lua, |ctx| ctx.engine.mouse.y()))?;
    mouse.add("delta_x", |lua, ()| with(lua, |ctx| ctx.engine.mouse.delta_x()))?;
    mouse.add("delta_y", |lua, ()| with(lua, |ctx| ctx.engine.mouse.delta_y()))?;
    mouse.add("show_cursor", |lua, ()| with(lua, |ctx| ctx.engine.mouse.show_cursor()))?;
    mouse.add("hide_cursor", |lua, ()| with(lua, |ctx| ctx.engine.mouse.hide_cursor()))?;
    mouse.add("is_cursor_visible", |lua, ()| {
        with(lua, |ctx| ctx.engine.mouse.is_cursor_visible())
    })?;

    let time = Module::new(lua, "time")?;
    time.add("delta", |lua, ()| with(lua, |ctx| ctx.engine.time.delta()))?;
    time.add("total", |lua, ()| with(lua, |ctx| ctx.engine.time.total()))?;
    time.add("real_delta", |lua, ()| with(lua, |ctx| ctx.engine.time.real_delta()))?;
    time.add("scale", |lua, ()| with(lua, |ctx| ctx.engine.time.scale))?;
    time.add("set_scale", |lua, scale: f32| with(lua, |ctx| ctx.engine.time.scale = scale))
}

fn register_audio(lua: &Lua) -> Result<()> {
    let audio = Module::new(lua, "audio")?;
    audio.add("play", |lua, (key, volume, pitch): (String, Option<f32>, Option<f32>)| {
        let (volume, pitch) = (volume.unwrap_or(1.0), pitch.unwrap_or(1.0));
        with(lua, |ctx| ctx.engine.audio.play_with(&key, volume, pitch))
    })?;
    type Shot = (String, Vector, Option<f32>, Option<f32>);
    audio.add("play_at", |lua, (key, place, volume, pitch): Shot| {
        let place = place.as_vec3().ok_or_else(|| Error::runtime("play_at needs a vec3"))?;
        let (volume, pitch) = (volume.unwrap_or(1.0), pitch.unwrap_or(1.0));
        with(lua, |ctx| ctx.engine.audio.play_at(&key, place, volume, pitch))
    })?;
    audio.add("volume", |lua, ()| with(lua, |ctx| ctx.engine.audio.volume))?;
    audio.add("set_volume", |lua, volume: f32| with(lua, |ctx| ctx.engine.audio.volume = volume))
}

fn background(value: Prop) -> Result<Background> {
    match &value {
        Prop::Text(name) if name.eq_ignore_ascii_case("sky") => return Ok(Background::Sky),
        Prop::Vector(color) => {
            if let Some(color) = color.as_vec3() {
                return Ok(Background::Color(color));
            }
        }
        _ => {}
    }
    Err(Error::runtime("the background is \"Sky\" or a color such as vec3(0.1, 0.2, 0.3)"))
}

fn register_scene(lua: &Lua) -> Result<()> {
    let scene = Module::new(lua, "scene")?;
    scene.add("find", |lua, name: String| {
        with(lua, |ctx| ctx.scene.find_engine_object(&name).map(Handle))
    })?;
    scene.add("create", |lua, (name, shape): (String, Option<String>)| {
        let object = with(lua, |ctx| create_object(ctx, &name, shape.as_deref()))?;
        object.map(Handle).map_err(Error::runtime)
    })?;
    scene.add("spawn", |lua, (name, position): (String, Option<Vector>)| {
        let position = match position {
            Some(place) => {
                let error = || Error::runtime("the position is not a vec3");
                Some(place.as_vec3().ok_or_else(error)?)
            }
            None => None,
        };
        let object = with(lua, |ctx| spawn(ctx, &name, position))?;
        object.map(Handle).map_err(Error::runtime)
    })?;
    scene.add("objects", |lua, ()| -> Result<Table> {
        let objects = with(lua, |ctx| ctx.scene.objects())?;
        lua.create_sequence_from(objects.into_iter().map(Handle))
    })?;
    scene.add("selected_button", |lua, ()| {
        with(lua, |ctx| ctx.scene.selected_button().map(Handle))
    })?;
    scene.add("select_button", |lua, button: Value| {
        let button = object_of(&button);
        with(lua, |ctx| ctx.scene.select_button(button))
    })?;
    scene.add("load", |lua, name: String| with(lua, |ctx| ctx.engine.load_scene(&name)))?;
    scene.add("quit", |lua, ()| with(lua, |ctx| ctx.engine.quit_game()))?;
    scene.add("set_background", |lua, value: Prop| {
        let background = background(value)?;
        with(lua, |ctx| ctx.scene.background = background)
    })?;
    scene.add("sky", |lua, ()| with(lua, |ctx| ctx.scene.sky.clone()))?;
    scene.add("set_sky", |lua, sky: Option<String>| {
        with(lua, |ctx| {
            ctx.scene.background = Background::Sky;
            ctx.scene.sky = sky.unwrap_or_default();
        })
    })
}

type Ray = (Vector, Vector, Option<f32>, Value);

fn raycast(lua: &Lua, (origin, direction, distance, ignore): Ray) -> Result<Value> {
    let (Some(origin), Some(direction)) = (origin.as_vec3(), direction.as_vec3()) else {
        return Err(Error::runtime("raycast needs two vec3"));
    };
    let ignore = object_of(&ignore);
    let distance = distance.unwrap_or(1000.0);
    let hit = with(lua, |ctx| ctx.scene.physics.raycast(origin, direction, distance, ignore))?;
    let Some(hit) = hit else { return Ok(Value::Nil) };
    let table = lua.create_table()?;
    table.raw_set("object", Handle(hit.object))?;
    table.raw_set("point", Vector::from(hit.point))?;
    table.raw_set("normal", Vector::from(hit.normal))?;
    table.raw_set("distance", hit.distance)?;
    Ok(Value::Table(table))
}

fn raycast_2d(lua: &Lua, (origin, direction, distance, ignore): Ray) -> Result<Value> {
    let (Some(origin), Some(direction)) = (origin.as_vec2(), direction.as_vec2()) else {
        return Err(Error::runtime("physics2d.raycast needs two vec2"));
    };
    let ignore = object_of(&ignore);
    let distance = distance.unwrap_or(1000.0);
    let hit = with(lua, |ctx| ctx.scene.physics_2d.raycast(origin, direction, distance, ignore))?;
    let Some(hit) = hit else { return Ok(Value::Nil) };
    let table = lua.create_table()?;
    table.raw_set("object", Handle(hit.object))?;
    table.raw_set("point", Vector::from(hit.point))?;
    table.raw_set("normal", Vector::from(hit.normal))?;
    table.raw_set("distance", hit.distance)?;
    Ok(Value::Table(table))
}

fn register_physics_2d(lua: &Lua) -> Result<()> {
    let physics = Module::new(lua, "physics2d")?;
    physics.add("raycast", raycast_2d)?;
    physics.add("gravity", |lua, ()| {
        with(lua, |ctx| Part::Physics2D.get(ctx, "gravity"))?.map_err(Error::runtime)
    })?;
    physics.add("set_gravity", |lua, gravity: Prop| {
        with(lua, |ctx| Part::Physics2D.set(ctx, "gravity", gravity))?.map_err(Error::runtime)
    })
}

fn register_physics(lua: &Lua) -> Result<()> {
    let physics = Module::new(lua, "physics")?;
    physics.add("raycast", raycast)?;
    physics.add("gravity", |lua, ()| {
        with(lua, |ctx| Part::Physics.get(ctx, "gravity"))?.map_err(Error::runtime)
    })?;
    physics.add("set_gravity", |lua, gravity: Prop| {
        with(lua, |ctx| Part::Physics.set(ctx, "gravity", gravity))?.map_err(Error::runtime)
    })
}

/// The line of the script that called the function.
fn place(lua: &Lua) -> Option<Place> {
    lua.inspect_stack(1, |frame| {
        let source = frame.source().source?.trim_start_matches('@').to_string();
        Some(Place { file: source, line: frame.current_line()? as u32, column: 1 })
    })?
}

fn register_log(lua: &Lua) -> Result<()> {
    let names = [
        ("print", Level::Info),
        ("log", Level::Info),
        ("warn", Level::Warning),
        ("log_error", Level::Error),
    ];
    for (name, level) in names {
        let write = move |lua: &Lua, values: Variadic<Value>| {
            let texts: Result<Vec<_>> = values.iter().map(text_of).collect();
            log::write(level, texts?.join(" "), place(lua));
            Ok(())
        };
        lua.globals().raw_set(name, lua.create_function(write)?)?;
    }
    Ok(())
}

fn text_of(value: &Value) -> Result<String> {
    match value {
        Value::Function(_) | Value::Thread(_) => Ok(kind(value).to_string()),
        other => other.to_string(),
    }
}

pub(super) fn register(lua: &Lua) -> Result<()> {
    register_input(lua)?;
    gamepad::register(lua)?;
    network::register(lua)?;
    register_audio(lua)?;
    register_scene(lua)?;
    register_physics(lua)?;
    register_physics_2d(lua)?;
    register_log(lua)
}
