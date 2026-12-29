use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use super::csharp_compiler::{OUTPUT, sources_in};
use super::engine_app;
use super::game_files::{GameFiles, Sources};
use super::project::{
    APP_GAME, app_folder, cargo, command, engine_folder, project_folder, source_folder,
};
use super::projects::name_of;
use super::rust_tools::{self, RustTools};
use super::script_compiler::{ScriptError, compile_scripts};
use super::script_files::update_list;
use VOID::assets::moved_key;
use VOID::csharp::{self, CompileError, Sdk};
use VOID::game::GameConfig;
use VOID::graphics::Graphics;
use VOID::live_scripts;
use VOID::log;

const SHADERS: &str = "ShadersFiles";
const ASSETS: &str = "Assets";
const BUILDS: &str = "Builds";
const GAME: [&str; 3] = ["--bin", "game", "--no-default-features"];
const EDITOR: [&str; 2] = ["--bin", "editor"];
/// Where the app is filled before it is zipped.
const APP: &str = "target/app";
/// The settings of the last build and the graphics settings, in the project folder.
const SETTINGS: &str = "build.json";

/// The names are not in the command, so they can have any letter.
/// The switch is for `/` in the zip file, other systems do not know `\`.
const ZIP_COMMAND: &str = "$ErrorActionPreference = 'Stop'; \
    [AppContext]::SetSwitch('Switch.System.IO.Compression.ZipFile.UseBackslash', $false); \
    Add-Type -AssemblyName System.IO.Compression.FileSystem; \
    [IO.Compression.ZipFile]::CreateFromDirectory(\
    $env:GAME_FOLDER, $env:GAME_ZIP, 'Optimal', $true)";

enum BuildMessage {
    Step(String),
    /// The zip file, or what went wrong.
    Done(Result<PathBuf, String>),
}

/// Makes a folder and a zip file with everything the game needs.
/// It works on another thread, so the editor does not wait.
pub(super) struct BuildJob {
    title: &'static str,
    messages: Receiver<BuildMessage>,
    started: Instant,
    step: String,
}

pub(super) fn load_settings() -> GameConfig {
    let Some(project) = project_folder() else { return GameConfig::default() };
    let path = project.join(SETTINGS);
    let saved = path.is_file().then(|| GameConfig::load(&path));
    saved
        .and_then(|config| config.inspect_err(|e| report!(Error, "{e}")).ok())
        .unwrap_or_else(|| GameConfig { name: name_of(&project), ..Default::default() })
}

pub(super) fn save_graphics(graphics: &Graphics) {
    let Some(project) = project_folder() else { return };
    let config = GameConfig { graphics: graphics.clone(), ..load_settings() };
    if let Err(e) = config.save(&project.join(SETTINGS)) {
        report!(Error, "{e}");
    }
}

impl BuildJob {
    /// `assets` is the folder of the files that the editor uses.
    pub fn start(config: GameConfig, assets: &Path) -> Result<Self, String> {
        let project = project_folder().ok_or("the folder of the project is not here")?;
        config.save(&project.join(SETTINGS)).map_err(|e| e.to_string())?;
        let assets = std::path::absolute(assets).map_err(|e| e.to_string())?;
        Ok(Self::run("Building the game", move |sender| build(&config, &project, &assets, sender)))
    }

    /// Makes the engine itself as a zip file, for others who only want to use it.
    pub fn start_app() -> Result<Self, String> {
        let engine = source_folder().ok_or("the source code of the engine is not here")?;
        Ok(Self::run("Building the engine", move |sender| build_app(&engine, sender)))
    }

    fn run(
        title: &'static str,
        work: impl FnOnce(&Sender<BuildMessage>) -> Result<PathBuf, String> + Send + 'static,
    ) -> Self {
        let (sender, messages) = channel();
        std::thread::spawn(move || {
            let result = work(&sender);
            // it only fails when the editor is closed
            let _ = sender.send(BuildMessage::Done(result));
        });
        Self { title, messages, started: Instant::now(), step: "starting".to_string() }
    }

    /// Returns the result once, at the end.
    pub fn update(&mut self) -> Option<Result<PathBuf, String>> {
        for message in self.messages.try_iter() {
            match message {
                BuildMessage::Step(step) => self.step = step,
                BuildMessage::Done(result) => return Some(result),
            }
        }
        None
    }

    pub fn status(&self) -> String {
        format!("{}: {} ({} s)", self.title, self.step, self.started.elapsed().as_secs())
    }
}

fn build(
    config: &GameConfig,
    project: &Path,
    assets: &Path,
    sender: &Sender<BuildMessage>,
) -> Result<PathBuf, String> {
    let step = |text: &str| {
        let _ = sender.send(BuildMessage::Step(text.to_string()));
    };
    // first, a missing scene is found before the long part
    step("looking for the files of the game");
    let engine = engine_folder().ok_or("the folder of the engine is not here")?;
    let sources = Sources { assets: assets.to_path_buf(), shaders: engine.join(SHADERS) };
    let files = GameFiles::find(&config.scene, &sources)?;
    let csharp = match files.csharp.is_empty() {
        true => None,
        false => {
            step("compiling the scripts in C#");
            Some(compile_csharp(project, assets, &files.csharp)?)
        }
    };
    let program = match app_folder() {
        Some(app) => app.join(APP_GAME),
        None => compile(&engine, &GAME, step)?,
    };
    let rust = match files.rust {
        true => {
            step("compiling the scripts in Rust");
            Some(compile_rust(project)?)
        }
        false => None,
    };
    step("copying the files");
    let builds = project.join(BUILDS);
    let folder = pack(config, &program, &files, &builds)?;
    let library = folder.join(live_scripts::GAME_LIBRARY);
    match rust {
        Some(rust) => copy(&rust, &library)?,
        None if library.exists() => {
            std::fs::remove_file(&library).map_err(|e| format!("{}: {e}", library.display()))?
        }
        None => {}
    }
    if let Some(files) = csharp {
        for (name, source) in files {
            copy(&source, &folder.join(name))?;
        }
    }
    files.report();
    step("making the zip file");
    let path = zip_path(&builds, &folder);
    zip(&folder, &path)?;
    Ok(path)
}

fn build_app(engine: &Path, sender: &Sender<BuildMessage>) -> Result<PathBuf, String> {
    let step = |text: &str| {
        let _ = sender.send(BuildMessage::Step(text.to_string()));
    };
    let game = compile(engine, &GAME, step)?;
    let editor = compile(engine, &EDITOR, step)?;
    step("copying the files");
    let (rust, names) = rust_tools::files_for_app(engine, cargo_build(engine, &EDITOR))?;
    let folder = engine.join(APP).join(engine_app::NAME);
    engine_app::pack(engine, &editor, &game, &rust, &folder)?;
    rust_tools::write_names(&folder, &names)?;
    step("making the zip file");
    let builds = engine.join(BUILDS);
    std::fs::create_dir_all(&builds).map_err(|e| format!("{}: {e}", builds.display()))?;
    let path = zip_path(&builds, &folder);
    zip(&folder, &path)?;
    // it is all in the zip file now
    std::fs::remove_dir_all(&folder).ok();
    Ok(path)
}

/// Returns the library with the scripts.
fn compile_rust(project: &Path) -> Result<PathBuf, String> {
    let output = project.join("target/rust/game/scripts.dll");
    let tools = RustTools::find(true)?;
    update_list(project)?;
    compile_scripts(&tools, project, &output, true).map_err(|errors| {
        for ScriptError { text, place } in &errors {
            let place = place.as_ref().map(|place| log::Place {
                file: place.path.display().to_string(),
                line: place.line as u32,
                column: place.column as u32,
            });
            log::write(log::Level::Error, text.clone(), place);
        }
        format!("{} (the console has more)", errors[0].text)
    })?;
    Ok(output)
}

/// Returns the files for the folder of the game, with their names there.
fn compile_csharp(
    project: &Path,
    assets: &Path,
    scripts: &[String],
) -> Result<Vec<(String, PathBuf)>, String> {
    let sdk = Sdk::find()?;
    let output = project.join(OUTPUT).join("game");
    let library = sdk.compile(project, &sources_in(assets), &output, true).map_err(|errors| {
        for CompileError { text, place } in &errors {
            log::write(log::Level::Error, text.clone(), place.clone());
        }
        format!("{} (the console has more)", errors[0].text)
    })?;
    csharp::pack(&sdk, &library, &output, scripts)
}

fn copy(source: &Path, target: &Path) -> Result<(), String> {
    std::fs::create_dir_all(target.parent().unwrap_or(target))
        .and_then(|()| std::fs::copy(source, target))
        .map(drop)
        .map_err(|e| format!("{}: {e}", source.display()))
}

/// Error texts have the paths of the source files. The folders of this PC, with the name of
/// its user, must not be in a program that others get.
fn hide_folders(project: &Path) -> Option<String> {
    let output =
        command("rustc").args(["--print", "sysroot"]).current_dir(project).output().ok()?;
    let rust = String::from_utf8(output.stdout).ok()?;
    let mut flags = Vec::new();
    for (folder, name) in [(rust.trim(), "rust"), (project.to_str()?, "game")] {
        if !folder.is_empty() {
            flags.push(format!("--remap-path-prefix={folder}={name}"));
        }
    }
    // a list of JSON is also one of TOML
    let flags = serde_json::to_string(&flags).ok()?;
    Some(format!("target.x86_64-pc-windows-msvc.rustflags={flags}"))
}

/// Compiles a program or a library of the engine for others.
pub(super) fn cargo_build(project: &Path, program: &[&str]) -> Command {
    let mut command = cargo(project);
    command.args(["build", "--profile", "game", "--config", ".cargo/game.toml"]).args(program);
    if let Some(flags) = hide_folders(project) {
        command.args(["--config", &flags]);
    }
    command
}

/// `program` is what cargo needs to know which one. Returns its file.
fn compile(project: &Path, program: &[&str], step: impl Fn(&str)) -> Result<PathBuf, String> {
    let mut command = cargo_build(project, program);
    command.stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| format!("can not start cargo: {e}"))?;

    let mut errors = VecDeque::new();
    let mut count = 0;
    if let Some(output) = child.stderr.take() {
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim_end().to_string();
            if let Some(name) = line.trim_start().strip_prefix("Compiling ") {
                count += 1;
                step(&format!("compiling part {count}, {name}"));
            } else if line.starts_with("error") || !errors.is_empty() {
                report!(Error, "{line}");
                errors.push_back(line);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        return Ok(project.join(format!("target/game/{}.exe", program[1])));
    }
    let reason = errors.pop_front().unwrap_or_else(|| "cargo failed".to_string());
    Err(format!("{reason} (the console has more)"))
}

/// Fills `Builds/<name>` and returns it. The files of the build before are replaced.
fn pack(
    config: &GameConfig,
    program: &Path,
    files: &GameFiles,
    builds: &Path,
) -> Result<PathBuf, String> {
    let folder = builds.join(&config.name);
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    if folder.exists() && !folder.join(GameConfig::FILE).is_file() {
        return Err(format!("{} is not a build, so it is not replaced", folder.display()));
    }
    std::fs::create_dir_all(&folder).map_err(|e| failed(&folder, e))?;
    // first, because it fails when the old game is still running
    let target = folder.join(format!("{}.exe", config.name));
    std::fs::copy(program, &target)
        .map_err(|e| format!("{}. Is the game still open?", failed(&target, e)))?;
    for name in [ASSETS, SHADERS, csharp::FOLDER] {
        let target = folder.join(name);
        if target.exists() {
            std::fs::remove_dir_all(&target).map_err(|e| failed(&target, e))?;
        }
    }
    for (name, source) in &files.used {
        copy(source, &folder.join(name))?;
    }
    // from the last time the game was played, it does not belong in the zip file
    std::fs::remove_file(folder.join(log::FILE)).ok();
    config.save(&folder.join(GameConfig::FILE)).map_err(|e| e.to_string())?;
    Ok(folder)
}

fn zip_path(builds: &Path, folder: &Path) -> PathBuf {
    let mut name = folder.file_name().unwrap_or_default().to_os_string();
    name.push(".zip");
    builds.join(name)
}

/// Windows makes the file. Its tar program is simpler, but fails with Arabic names.
fn zip(folder: &Path, path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let windows = std::env::var_os("WINDIR").map_or_else(PathBuf::new, PathBuf::from);
    let output = command(windows.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", ZIP_COMMAND])
        .env("GAME_FOLDER", folder)
        .env("GAME_ZIP", path)
        .output();
    match output {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(format!(
            "the files are in {}, but the zip file failed: {}",
            folder.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(e) => Err(format!("the files are in {}, but no zip file: {e}", folder.display())),
    }
}

/// Opens a folder or a file with the program that Windows uses for it.
pub(super) fn open_with_windows(path: &Path) {
    let opened = std::path::absolute(path)
        .and_then(|path| Command::new("explorer").arg(path).spawn().map(drop));
    if let Err(e) = opened {
        report!(Error, "[Editor] can not open {}: {e}", path.display());
    }
}

/// Opens the folder of a file with the file selected.
pub(super) fn show_in_explorer(path: &Path) {
    let opened = std::path::absolute(path).and_then(|path| {
        let mut command = Command::new("explorer");
        // the comma is part of the argument, and explorer reads quotes in its own way
        #[cfg(windows)]
        std::os::windows::process::CommandExt::raw_arg(
            &mut command,
            format!("/select,\"{}\"", path.display()),
        );
        command.spawn().map(drop)
    });
    if let Err(e) = opened {
        report!(Error, "[Editor] can not show {}: {e}", path.display());
    }
}

/// `Scenes/menu.scene` has moved. The game still starts with it.
pub(super) fn move_first_scene(from: &str, to: &str) {
    let Some(path) = project_folder().map(|project| project.join(SETTINGS)) else { return };
    let mut config = load_settings();
    let Some(scene) = moved_key(&config.scene, from, to).filter(|_| path.is_file()) else { return };
    config.scene = scene;
    if let Err(e) = config.save(&path) {
        report!(Error, "{e}");
    }
}

/// None before the first build.
pub(super) fn builds_folder() -> Option<PathBuf> {
    project_folder().map(|folder| folder.join(BUILDS)).filter(|folder| folder.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_has_all_files_and_never_replaces_another_folder() {
        let root = std::env::temp_dir().join(format!("opengl-build-{}", std::process::id()));
        let builds = root.join("builds");
        std::fs::create_dir_all(&root).unwrap();
        let mut files =
            GameFiles { used: Vec::new(), csharp: Vec::new(), rust: false, unused: Vec::new() };
        for name in ["Assets/Scenes/a.scene", "ShadersFiles/Lit"] {
            let path = root.join(name.replace('/', "-"));
            std::fs::write(&path, name).unwrap();
            files.used.push((name.to_string(), path));
        }
        let program = root.join("game.exe");
        std::fs::write(&program, "exe").unwrap();
        let config = GameConfig { name: "Test".into(), ..Default::default() };
        let run = |files: &GameFiles| pack(&config, &program, files, &builds);

        let folder = run(&files).unwrap();
        assert!(folder.join("Test.exe").is_file() && folder.join("ShadersFiles/Lit").is_file());
        assert_eq!(GameConfig::load(&folder.join(GameConfig::FILE)).unwrap(), config);

        assert!(folder.join("Assets/Scenes/a.scene").is_file());

        // a file that is not used any more is not in the next build
        files.used.remove(0);
        run(&files).unwrap();
        assert!(!folder.join("Assets/Scenes/a.scene").exists());

        std::fs::remove_file(folder.join(GameConfig::FILE)).unwrap();
        assert!(run(&files).is_err());
        assert!(folder.join("Test.exe").is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_zip_file_can_have_an_arabic_name() {
        let root = std::env::temp_dir().join(format!("opengl-zip-{}", std::process::id()));
        let folder = root.join("لعبتي");
        std::fs::create_dir_all(folder.join("Assets")).unwrap();
        std::fs::write(folder.join("Assets/صورة.png"), "a").unwrap();
        // the second one replaces the first
        let path = zip_path(&root, &folder);
        zip(&folder, &path).unwrap();
        zip(&folder, &path).unwrap();
        assert!(path.ends_with("لعبتي.zip"));
        let bytes = std::fs::read(&path).unwrap();
        let name = "لعبتي/Assets/صورة.png".as_bytes();
        assert!(bytes.windows(name.len()).any(|part| part == name));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
