//! What scripts can use. The names are the same as in Rust.

mod gamepad;
mod handle;
mod module;
mod network;
mod part;
mod properties;
mod vector;
mod world;

use mlua::{Lua, UserData, Value};

use crate::ecs::EngineObject;

pub(crate) use gamepad::{ask_gamepad, vibrate};
pub(crate) use handle::Handle;
pub(crate) use network::{MOST_PLAYERS, player_of};
pub(crate) use part::{Kind, Part, ask_effect, ask_particles, ask_source, look};
pub(crate) use properties::Prop;
pub(crate) use vector::Vector;

/// `target = Object` and `body = Ref("Rigidbody")`: a field that waits for an object.
pub(super) struct Marker {
    pub needed: Option<String>,
}

impl UserData for Marker {}

pub(super) fn object_of(value: &Value) -> Option<EngineObject> {
    value.as_userdata()?.borrow::<Handle>().ok().map(|handle| handle.0)
}

pub(super) fn register(lua: &Lua) -> mlua::Result<()> {
    vector::register(lua)?;
    world::register(lua)?;
    let globals = lua.globals();
    globals.raw_set("Object", Marker { needed: None })?;
    let reference = |_: &Lua, name: String| Ok(Marker { needed: Some(name) });
    globals.raw_set("Ref", lua.create_function(reference)?)?;
    globals.raw_set("camera", Part::Camera)?;
    globals.raw_set("light", Part::Light)?;
    globals.raw_set("global_light", Part::GlobalLight)?;
    globals.raw_set("effects", Part::Effects)?;
    globals.raw_set("graphics", Part::Graphics)
}
