use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// The program of a finished game in the app that others get. It is already compiled.
pub(super) const APP_GAME: &str = "Engine/game.exe";
/// Only the source code of the engine has this file.
const SOURCE_FILE: &str = "crates/engine/Cargo.toml";

static PROJECT: OnceLock<PathBuf> = OnceLock::new();

/// The folder of the running app. None when the editor runs from its source code.
pub(super) fn app_folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    folder.join(APP_GAME).is_file().then(|| folder.to_path_buf())
}

/// The source code of the engine. None in the app.
pub(super) fn source_folder() -> Option<PathBuf> {
    if app_folder().is_some() {
        return None;
    }
    let program = std::env::current_exe().ok()?;
    let mut folders = program.ancestors().skip(1);
    folders.find(|folder| folder.join(SOURCE_FILE).is_file()).map(Path::to_path_buf)
}

/// Where the engine itself is: its shaders, guides and samples.
pub(super) fn engine_folder() -> Option<PathBuf> {
    app_folder().or_else(source_folder)
}

/// The folder of the open project. It has all files of the user, and nothing of the engine.
pub(super) fn project_folder() -> Option<PathBuf> {
    PROJECT.get().cloned()
}

/// Once, before the editor starts: another project is opened by another process.
pub(super) fn set_project_folder(folder: PathBuf) {
    PROJECT.set(folder).ok();
}

/// Zed and the compilers read a file again each time it is written, so the same text is not.
/// True when it was written.
pub(super) fn write_if_new(path: &Path, text: &str) -> Result<bool, String> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    std::fs::create_dir_all(path.parent().unwrap_or(path))
        .and_then(|()| std::fs::write(path, text))
        .map(|()| true)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// A program without its own console window.
pub(super) fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Cargo in the folder of the engine. Its temporary files stay there too.
pub(super) fn cargo(engine: &Path) -> Command {
    // the same cargo that started the editor, when there is one
    let mut command = command(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(engine).stdin(Stdio::null());
    let thirdparty = engine.join("thirdparty");
    for (name, folder) in [("CARGO_HOME", "cargo-home"), ("TMP", "tmp"), ("TEMP", "tmp")] {
        let folder = thirdparty.join(folder);
        if folder.is_dir() {
            command.env(name, folder);
        }
    }
    command
}
