//! Gives the engine an id that changes with its code. The editor only loads scripts
//! that were compiled with the same engine, because anything else would crash.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let mut hasher = DefaultHasher::new();
    let mut paths: Vec<PathBuf> =
        ["../../src/engine", "../../macros/src", "../../Cargo.lock"].map(PathBuf::from).into();
    for path in &paths {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut files = Vec::new();
    while let Some(path) = paths.pop() {
        if path.is_dir() {
            let inside = std::fs::read_dir(&path).expect("a folder of the engine");
            paths.extend(inside.map(|file| file.expect("a file of the engine").path()));
        } else {
            files.push(path);
        }
    }
    files.sort();
    for file in files {
        std::fs::read(&file).expect("a file of the engine").hash(&mut hasher);
        file.hash(&mut hasher);
    }
    for name in ["TARGET", "PROFILE", "OPT_LEVEL", "DEBUG", "CARGO_CFG_TARGET_FEATURE"] {
        println!("cargo:rerun-if-env-changed={name}");
        std::env::var(name).unwrap_or_default().hash(&mut hasher);
    }
    let rustc = std::env::var("RUSTC").expect("cargo sets it");
    let version = Command::new(rustc).arg("-vV").output().expect("rustc runs");
    version.stdout.hash(&mut hasher);
    println!("cargo:rustc-env=ENGINE_BUILD_ID={:016x}", hasher.finish());
}
