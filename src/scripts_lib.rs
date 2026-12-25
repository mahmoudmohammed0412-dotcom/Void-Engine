//! The scripts are a library of their own, so the editor can load them again while it is open.

// `use super::*` is in every new script, also when it needs no other one
#![allow(unused_imports)]

// every script can use `log!`, `warn!` and `error!`
#[macro_use]
extern crate VOID;

pub mod scripts;

VOID::export_scripts!(scripts::register_all);
