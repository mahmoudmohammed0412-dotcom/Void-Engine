//! Makes the engine as an app for others. It builds games without its source code and
//! without installing anything: a ready program of a game, Rust and the parts of .NET are inside.

use std::path::{Path, PathBuf};

use super::project::APP_GAME;
use VOID::csharp::{self, Sdk};

pub(super) const NAME: &str = "Void Engine";
/// What the app gets from the project, besides the programs.
const PROJECT_FILES: [&str; 9] = [
    "Assits",
    "style.json",
    "src/scripts",
    "ShadersFiles",
    "docs/lua",
    "docs/scripting.md",
    "docs/scripting-lua.md",
    "docs/scripting-csharp.md",
    ".luarc.json",
];

/// A file, or a folder with everything in it.
pub(super) fn copy(source: &Path, target: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", source.display());
    if !source.is_dir() {
        std::fs::create_dir_all(target.parent().unwrap_or(target)).map_err(failed)?;
        return std::fs::copy(source, target).map(drop).map_err(failed);
    }
    for file in std::fs::read_dir(source).map_err(failed)? {
        let file = file.map_err(failed)?;
        copy(&file.path(), &target.join(file.file_name()))?;
    }
    Ok(())
}

/// Fills `folder`, which nobody else uses. What it had before is deleted.
pub(super) fn pack(
    project: &Path,
    editor: &Path,
    game: &Path,
    rust: &[(PathBuf, PathBuf)],
    folder: &Path,
) -> Result<(), String> {
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    copy(editor, &folder.join(format!("{NAME}.exe")))?;
    copy(game, &folder.join(APP_GAME))?;
    for name in PROJECT_FILES {
        copy(&project.join(name), &folder.join(name))?;
    }
    for (name, source) in rust {
        copy(source, &folder.join(name))?;
    }
    match Sdk::find() {
        Ok(sdk) => {
            for (name, source) in sdk.files_for_app() {
                copy(&source, &folder.join(csharp::APP_FOLDER).join(name))?;
            }
        }
        Err(reason) => report!(Warning, "[Build] the app can not compile C#: {reason}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_has_its_programs_and_no_source_code() {
        let root = std::env::temp_dir().join(format!("opengl-app-{}", std::process::id()));
        let project = root.join("project");
        for name in ["Assits/a.png", "ShadersFiles/Lit", "docs/lua/engine.lua", "Cargo.toml"]
            .into_iter()
            .chain(["docs/scripting-lua.md", "docs/scripting-csharp.md", ".luarc.json"])
            .chain([
                "docs/scripting.md",
                "editor.exe",
                "game.exe",
                "rustc.exe",
                "src/engine/lib.rs",
            ])
            .chain(["src/scripts/gun.rs", "style.json"])
        {
            let path = project.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, name).unwrap();
        }
        let app = root.join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("old.txt"), "").unwrap();
        let rust = [(PathBuf::from("Rust/bin/rustc.exe"), project.join("rustc.exe"))];
        let program = |name: &str| project.join(name);
        pack(&project, &program("editor.exe"), &program("game.exe"), &rust, &app).unwrap();
        let has = |name: &str| app.join(name).is_file();
        assert!(has("Void Engine.exe") && has(APP_GAME) && has("Assits/a.png"));
        assert!(has("src/scripts/gun.rs") && has("Rust/bin/rustc.exe") && has("style.json"));
        assert!(!has("old.txt") && !has("Cargo.toml") && !app.join("src/engine").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
