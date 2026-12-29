//! The engine. Scripts and programs use it as `VOID`.
//! The editor is a library on top of it, in `src/editor`: nothing here can use it.
#![allow(non_snake_case)]

// the macros write `VOID::`, inside this crate too
extern crate self as VOID;

#[macro_use]
pub mod log;

pub mod assets;
pub mod audio;
pub mod camera;
pub mod color;
pub mod component;
pub mod context;
pub mod core;
pub mod csharp;
pub mod ecs;
pub mod error;
pub mod event;
pub mod game;
pub mod geometry;
pub mod graphics;
pub mod graphics_card;
pub mod imgui;
pub mod input;
pub mod lamp;
pub mod light;
pub mod live_scripts;
pub mod lua;
pub mod model;
pub mod network;
pub mod particle;
pub mod physics;
pub mod profiler;
pub mod reflect;
pub mod render;
pub mod scene_file;
pub mod scripting;
pub mod shader;
pub mod skybox;
pub mod sprite;
pub mod texture;
pub mod time;
pub mod ui;
pub mod vfx;
pub mod view;

pub use context::EngineContext;
pub use error::EngineError;

// the tests of the inspector and of saving use real scripts
#[cfg(test)]
#[path = "../scripts/mod.rs"]
#[allow(unused_imports)]
pub mod scripts;
