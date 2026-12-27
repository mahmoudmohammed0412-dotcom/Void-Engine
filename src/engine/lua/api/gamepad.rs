use mlua::{Error, Lua, Result};

use super::Prop;
use super::module::Module;
use crate::input::{Gamepad, GamepadButton, Gamepads};
use crate::lua::lua_host::shared;

const BUTTONS: [&str; 3] = ["is_button_down", "is_button_pressed", "is_button_released"];
const OTHERS: [&str; 7] = [
    "is_connected",
    "name",
    "left_stick",
    "right_stick",
    "left_trigger",
    "right_trigger",
    "can_vibrate",
];

/// What scripts of every language ask the gamepad of a player. The first player is 1.
pub(crate) fn ask_gamepad(
    gamepads: &Gamepads,
    what: &str,
    player: usize,
    button: &str,
) -> std::result::Result<Prop, String> {
    let pad = gamepads.find(player).ok_or("the players are 1 to 4")?;
    let is_button = |ask: fn(&Gamepad, GamepadButton) -> bool| {
        let found = GamepadButton::find(button).ok_or_else(|| {
            let names = GamepadButton::ALL.map(GamepadButton::name).join(", ");
            format!("a gamepad has no '{button}'. It has: {names}")
        });
        found.map(|button| Prop::Bool(ask(pad, button)))
    };
    Ok(match what {
        "is_button_down" => return is_button(Gamepad::is_button_down),
        "is_button_pressed" => return is_button(Gamepad::is_button_pressed),
        "is_button_released" => return is_button(Gamepad::is_button_released),
        "is_connected" => Prop::Bool(pad.is_connected()),
        "can_vibrate" => Prop::Bool(pad.can_vibrate()),
        "name" => Prop::Text(pad.name().to_string()),
        "left_stick" => Prop::Vector(pad.left_stick().into()),
        "right_stick" => Prop::Vector(pad.right_stick().into()),
        "left_trigger" => Prop::Number(pad.left_trigger().into()),
        "right_trigger" => Prop::Number(pad.right_trigger().into()),
        _ => return Err(format!("a gamepad has no {what}")),
    })
}

/// Shakes the gamepad of a player for some seconds.
pub(crate) fn vibrate(
    gamepads: &mut Gamepads,
    player: usize,
    [strong, weak, seconds]: [f32; 3],
) -> std::result::Result<(), String> {
    gamepads.find(player).ok_or("the players are 1 to 4")?;
    gamepads.vibrate(player, strong, weak, seconds);
    Ok(())
}

fn ask(lua: &Lua, what: &str, player: Option<usize>, button: &str) -> Result<Prop> {
    let answer = shared(lua)
        .access
        .with(|ctx| ask_gamepad(&ctx.engine.gamepads, what, player.unwrap_or(1), button))?;
    answer.map_err(Error::runtime)
}

pub(super) fn register(lua: &Lua) -> Result<()> {
    let gamepad = Module::new(lua, "gamepad")?;
    for what in BUTTONS {
        gamepad.add(what, move |lua, (button, player): (String, Option<usize>)| {
            ask(lua, what, player, &button)
        })?;
    }
    for what in OTHERS {
        gamepad.add(what, move |lua, player: Option<usize>| ask(lua, what, player, ""))?;
    }
    gamepad.add("count", |lua, ()| shared(lua).access.with(|ctx| ctx.engine.gamepads.count()))?;
    type Shake = (f32, f32, f32, Option<usize>);
    gamepad.add("vibrate", |lua, (strong, weak, seconds, player): Shake| {
        let shake = [strong, weak, seconds];
        let done = shared(lua)
            .access
            .with(|ctx| vibrate(&mut ctx.engine.gamepads, player.unwrap_or(1), shake))?;
        done.map_err(Error::runtime)
    })?;
    gamepad.add("stop_vibration", |lua, player: Option<usize>| {
        let done = shared(lua)
            .access
            .with(|ctx| vibrate(&mut ctx.engine.gamepads, player.unwrap_or(1), [0.0; 3]))?;
        done.map_err(Error::runtime)
    })?;
    gamepad
        .add("vibration", |lua, ()| shared(lua).access.with(|ctx| ctx.engine.gamepads.vibration))?;
    gamepad.add("set_vibration", |lua, strength: f32| {
        shared(lua).access.with(|ctx| ctx.engine.gamepads.vibration = strength)
    })?;
    gamepad.add("set_dead_zone", |lua, dead_zone: f32| {
        shared(lua).access.with(|ctx| ctx.engine.gamepads.dead_zone = dead_zone)
    })
}
