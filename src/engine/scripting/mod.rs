//! Scripts that are files in the assets folder, in Lua and in C#.

mod file_scripts;
mod later;
mod objects;
mod script_hosts;

pub use file_scripts::{
    FileScript, FileScripts, FileState, ScriptField, ScriptHost, ScriptLibrary, extension_of,
    has_component, script_name,
};
pub(crate) use later::Later;
pub(crate) use objects::{add_component, copy_tree, create_object, parent_of, set_layer};
pub use script_hosts::ScriptHosts;
