//! Scripts in Lua. The files are in the assets folder, and they work without a compiler.

mod access;
pub(crate) mod api;
mod lua_error;
mod lua_host;
#[cfg(test)]
mod tests;

pub use lua_host::LuaHost;
