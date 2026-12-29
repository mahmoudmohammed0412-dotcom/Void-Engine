use mlua::{Error, Lua, Result, Table};

use super::module::Module;
use crate::lua::lua_host::shared;
use crate::network::Network;

/// The largest number of players when a script does not say it.
pub(crate) const MOST_PLAYERS: usize = 8;

/// The number of a player that a script gave.
pub(crate) fn player_of(player: f64) -> std::result::Result<u8, String> {
    if (1.0..=255.0).contains(&player) {
        return Ok(player as u8);
    }
    Err("the players are 1 to 255".into())
}

fn with<R>(lua: &Lua, run: impl FnOnce(&mut Network) -> R) -> Result<R> {
    shared(lua).access.with(|ctx| run(&mut ctx.engine.network))
}

type Send = fn(&mut Network, &str, Option<u8>) -> std::result::Result<(), String>;

pub(super) fn register(lua: &Lua) -> Result<()> {
    let network = Module::new(lua, "network")?;
    // true, or nil and the reason
    network.add("host", |lua, (port, players): (u16, Option<usize>)| {
        let opened = with(lua, |network| network.host(port, players.unwrap_or(MOST_PLAYERS)))?;
        Ok(match opened {
            Ok(()) => (Some(true), None),
            Err(reason) => (None, Some(reason)),
        })
    })?;
    network.add("join", |lua, (address, port): (String, u16)| {
        with(lua, |network| network.join(&address, port))
    })?;
    network.add("stop", |lua, ()| with(lua, Network::stop))?;
    network.add("state", |lua, ()| with(lua, |network| network.state().name()))?;
    network.add("is_host", |lua, ()| with(lua, |network| network.is_host()))?;
    network.add("id", |lua, ()| with(lua, |network| network.id()))?;
    network.add("players", |lua, ()| {
        // a Vec<u8> would be a text
        with(lua, |network| network.players().into_iter().map(u32::from).collect::<Vec<_>>())
    })?;
    network.add("addresses", |_, ()| Ok(Network::addresses()))?;
    let sends: [(&str, Send); 2] = [("send", Network::send), ("send_fast", Network::send_fast)];
    for (name, send) in sends {
        network.add(name, move |lua, (text, player): (String, Option<f64>)| {
            let player = player.map(player_of).transpose().map_err(Error::runtime)?;
            with(lua, |network| send(network, &text, player))?.map_err(Error::runtime)
        })?;
    }
    network.add("receive", |lua, ()| -> Result<Option<Table>> {
        let Some(event) = with(lua, Network::receive)? else { return Ok(None) };
        let table = lua.create_table()?;
        table.raw_set("kind", event.name())?;
        table.raw_set("player", event.player())?;
        table.raw_set("text", event.text())?;
        Ok(Some(table))
    })
}
