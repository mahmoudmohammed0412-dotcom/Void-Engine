use std::path::{Path, PathBuf};

mod asset_library;

pub(crate) use asset_library::FOLDER;
pub use asset_library::{
    AssetKind, AssetLibrary, CSHARP_EXTENSION, LUA_EXTENSION, PREFAB_EXTENSION, PREFAB_FOLDER,
    RUST_EXTENSION, SCENE_EXTENSION, SCENE_FOLDER, SCRIPT_FOLDER, SHADER_EXTENSION, SHADER_FOLDER,
    material_files, moved_key,
};

/// The settings of a built game. Its folder has all the files of the game.
pub const GAME_FILE: &str = "game.json";

/// The file of a key such as `Textures/hero.png`.
pub(crate) fn asset_file(key: &str) -> PathBuf {
    asset_path(FOLDER).join(key)
}

/// Finds a file such as `ShadersFiles/StanderVertex` from the current folder,
/// or from any folder above the running program (target/debug, target/release...).
/// A built game stays in its own folder.
pub fn asset_path(relative: impl AsRef<Path>) -> PathBuf {
    let relative = relative.as_ref();
    // an asset that is missing in this folder must not come from another project
    let is_asset = relative.starts_with(FOLDER) && Path::new(FOLDER).is_dir();
    if relative.exists() || is_asset {
        return relative.to_path_buf();
    }
    engine_path(relative)
}

/// The file in the folder of the engine, also when the project has one with this name.
pub(crate) fn engine_path(relative: &Path) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    for folder in exe.ancestors().skip(1) {
        let path = folder.join(relative);
        if path.exists() {
            return path;
        }
        if folder.join(GAME_FILE).is_file() {
            break;
        }
    }
    relative.to_path_buf()
}
