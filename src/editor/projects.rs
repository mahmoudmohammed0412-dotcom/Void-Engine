//! A project is a folder with the assets, scripts, settings and finished games of one game.
//! This makes and opens them, and remembers where they are.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::engine_app::copy;
use super::project::{
    engine_folder, project_folder, set_project_folder, source_folder, write_if_new,
};
use super::script_files::update_list;

/// A folder with this file is a project.
const FILE: &str = "project.json";
/// The list of the projects, in the folder of the engine.
const LIST: &str = "projects.json";
/// New projects go here, next to the folder of the engine.
const FOLDER: &str = "Void Projects";

/// The Rust scripts of the samples, and of projects from before they moved to the assets.
const OLD_SCRIPTS: &str = "src/scripts";
const SCRIPTS: &str = "Assets/Scripts";
/// What is left of the old folder: the list that is not needed any more.
const OLD_FILES: &str = "target/old_src";
/// What a project with the samples starts with.
const SAMPLES: [&str; 2] = ["Assets", "build.json"];
/// The sky of a new scene.
const SKY: &str = "Assets/skybox";
const EMPTY_FOLDERS: [&str; 6] = [
    "Assets/Models",
    "Assets/Prefabs",
    "Assets/Scenes",
    "Assets/Scripts",
    "Assets/Shaders",
    "Assets/Textures",
];

const ASSETS: &str = "Assets";
/// How the folder was written before.
const OLD_ASSETS: &str = "Assits";

const GIT_IGNORE: &str =
    "/target\n/Builds\n/log.txt\n/.cargo\n/Cargo.toml\n/Cargo.lock\n/Scripts.rs\n";
const ZED_SETTINGS: &str = include_str!("../../.zed/settings.json");

const LUA_SETTINGS: &str = r#"{
  "runtime.version": "Lua 5.4",
  "workspace.library": ["ENGINE/docs/lua"],
  "workspace.ignoreDir": ["target", "Builds"],
  "diagnostics.disable": ["lowercase-global", "duplicate-set-field"]
}
"#;

/// The editor compiles the scripts without cargo.
const CARGO_FILE: &str = r#"# Made by the editor, so Zed knows the types of the engine. Changes here are lost.
[package]
name = "game_scripts"
version = "0.1.0"
edition = "2024"

[lib]
path = "Scripts.rs"

[dependencies]
VOID = { path = "ENGINE/crates/engine" }
GLAM

[workspace]

[profile.dev.package."*"]
opt-level = 2
debug = false
"#;
const CARGO_SETTINGS: &str = r#"# Made by the editor: nothing is downloaded, and nothing is compiled twice.
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "ENGINE/thirdparty/vendor"

[net]
offline = true

[build]
target-dir = "ENGINE/target"
"#;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ProjectFile {
    /// The key of the scene that was open.
    scene: Option<String>,
}

/// The projects that the start window shows, the last one first.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct ProjectList {
    pub projects: Vec<PathBuf>,
    /// Where the last new project was made.
    location: Option<PathBuf>,
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    write_if_new(path, text).map(drop)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    write(path, &serde_json::to_string_pretty(value).map_err(|e| e.to_string())?)
}

fn read_json<T: Default + for<'a> Deserialize<'a>>(path: &Path) -> T {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

pub(super) fn name_of(project: &Path) -> String {
    project.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub(super) fn is_project(folder: &Path) -> bool {
    folder.join(FILE).is_file()
}

impl ProjectList {
    pub fn load() -> Self {
        engine_folder().map(|engine| read_json(&engine.join(LIST))).unwrap_or_default()
    }

    /// The engine works without the list, so a folder that is read only is no problem.
    pub fn save(&self) {
        let Some(engine) = engine_folder() else { return };
        if let Err(reason) = write_json(&engine.join(LIST), self) {
            report!(Warning, "[Projects] {reason}");
        }
    }

    fn add(&mut self, project: &Path) {
        self.projects.retain(|other| other != project);
        self.projects.insert(0, project.to_path_buf());
    }

    pub fn location(&self) -> PathBuf {
        let next_to_engine = || Some(engine_folder()?.parent()?.join(FOLDER));
        self.location.clone().or_else(next_to_engine).unwrap_or_else(|| FOLDER.into())
    }

    /// Makes the project and puts it in the list.
    pub fn create(
        &mut self,
        location: &Path,
        name: &str,
        with_samples: bool,
    ) -> Result<PathBuf, String> {
        let engine = engine_folder().ok_or("the folder of the engine is not here")?;
        if !location.is_absolute() {
            return Err("write the whole location, such as D:\\Games".into());
        }
        let project = location.join(name);
        fill(&engine, &project, with_samples)?;
        self.location = Some(location.to_path_buf());
        self.add(&project);
        self.save();
        Ok(project)
    }
}

/// The first file is only the list of the others.
fn old_scripts(folder: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(folder.join(OLD_SCRIPTS)).into_iter().flatten().flatten();
    let is_script = |path: &PathBuf| {
        path.extension().is_some_and(|other| other == "rs") && !path.ends_with("mod.rs")
    };
    files.map(|file| file.path()).filter(is_script).collect()
}

/// The Rust scripts of a project were in `src/scripts`. Now they are in the assets as the others.
fn move_old_scripts(project: &Path) -> Result<(), String> {
    if !project.join(OLD_SCRIPTS).join("mod.rs").is_file() {
        return Ok(());
    }
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let folder = project.join(SCRIPTS);
    std::fs::create_dir_all(&folder).map_err(|e| failed(&folder, e))?;
    for script in old_scripts(project) {
        let target = folder.join(script.file_name().unwrap_or_default());
        if target.exists() {
            return Err(format!("{} is there two times", target.display()));
        }
        std::fs::rename(&script, &target).map_err(|e| failed(&script, e))?;
    }
    let old = project.join(OLD_FILES);
    std::fs::create_dir_all(old.parent().unwrap_or(&old))
        .and_then(|()| std::fs::rename(project.join("src"), &old))
        .map_err(|e| failed(&old, e))?;
    report!(Info, "The Rust scripts are in {SCRIPTS} now");
    Ok(())
}

/// Corrects the name of the folder in projects from before, and in the paths of their scripts.
fn rename_assets(project: &Path) -> Result<(), String> {
    let (old, new) = (project.join(OLD_ASSETS), project.join(ASSETS));
    if !old.is_dir() {
        return Ok(());
    }
    if new.exists() {
        return Err(format!("there is a folder {OLD_ASSETS} and a folder {ASSETS}, keep only one"));
    }
    std::fs::rename(&old, &new).map_err(|e| {
        format!("{OLD_ASSETS} can not get its new name {ASSETS}. Close what uses it ({e})")
    })?;
    report!(Info, "The folder {OLD_ASSETS} is {ASSETS} now");
    let correct = |code: &str| code.replace("Assits/", "Assets/").replace("Assits\\", "Assets\\");
    change_scripts(&new, &["rs", "cs", "lua"], &correct)
}

/// The name of the engine in the code of scripts, and what it was before.
const ENGINE_NAME: &str = "VOID";
const OLD_ENGINE_NAME: &str = "VeN0m";

/// Changes the old name where the code uses it: `VeN0m::`, `VeN0m.Name` and `using VeN0m;`.
/// Other words with it, such as a text of the game, stay.
fn with_new_name(code: &str) -> String {
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    let mut result = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(start) = rest.find(OLD_ENGINE_NAME) {
        let (before, after) = (&rest[..start], &rest[start + OLD_ENGINE_NAME.len()..]);
        result.push_str(before);
        let is_path = after.starts_with("::")
            || after.strip_prefix('.').is_some_and(|name| name.starts_with(is_word))
            || (before.trim_end().ends_with("using") && after.trim_start().starts_with(';'));
        let is_name = is_path && !before.ends_with(is_word);
        result.push_str(if is_name { ENGINE_NAME } else { OLD_ENGINE_NAME });
        rest = after;
    }
    result + rest
}

/// Writes the scripts in the folder again that `change` makes different.
fn change_scripts(
    folder: &Path,
    extensions: &[&str],
    change: &impl Fn(&str) -> String,
) -> Result<(), String> {
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    for file in std::fs::read_dir(folder).map_err(|e| failed(folder, e))?.flatten() {
        let path = file.path();
        if path.is_dir() {
            change_scripts(&path, extensions, change)?;
            continue;
        }
        if !extensions.iter().any(|name| path.extension().is_some_and(|other| other == *name)) {
            continue;
        }
        let Ok(code) = std::fs::read_to_string(&path) else { continue };
        let new_code = change(&code);
        if new_code != code {
            std::fs::write(&path, new_code).map_err(|e| failed(&path, e))?;
            report!(Info, "{} uses the new names now", path.display());
        }
    }
    Ok(())
}

/// Makes the files of a new project.
fn fill(engine: &Path, project: &Path, with_samples: bool) -> Result<(), String> {
    let is_empty = |folder: &Path| std::fs::read_dir(folder).is_ok_and(|mut f| f.next().is_none());
    if project.exists() && !is_empty(project) {
        return Err(format!("{} already has files", project.display()));
    }
    if with_samples {
        for name in SAMPLES.into_iter().filter(|name| engine.join(name).exists()) {
            copy(&engine.join(name), &project.join(name))?;
        }
        for script in old_scripts(engine) {
            let name = script.file_name().unwrap_or_default();
            copy(&script, &project.join(SCRIPTS).join(name))?;
        }
    } else {
        copy(&engine.join(SKY), &project.join(SKY))?;
    }
    for name in EMPTY_FOLDERS {
        let folder = project.join(name);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    update_list(project)?;
    write(&project.join(".gitignore"), GIT_IGNORE)?;
    write(&project.join(".zed/settings.json"), ZED_SETTINGS)?;
    // last, so a half copied folder is not a project
    write_json(&project.join(FILE), &ProjectFile::default())
}

/// The files that tell Zed where the engine is. They are new each time a project opens,
/// because the project or the engine can be in another folder now.
fn write_editor_files(engine: &Path, source: Option<&Path>, project: &Path) -> Result<(), String> {
    let engine_text = engine.to_string_lossy().replace('\\', "/");
    let with_engine = |text: &str| text.replace("ENGINE", &engine_text);
    write(&project.join(".luarc.json"), &with_engine(LUA_SETTINGS))?;
    let Some(source) = source else { return Ok(()) };
    let versions = std::fs::read_to_string(source.join("Cargo.toml")).unwrap_or_default();
    let glam = versions.lines().find(|line| line.starts_with("glam = {")).unwrap_or_default();
    write(&project.join("Cargo.toml"), &with_engine(CARGO_FILE).replace("GLAM", glam))?;
    write(&project.join(".cargo/config.toml"), &with_engine(CARGO_SETTINGS))?;
    // the same versions as the engine
    let lock = project.join("Cargo.lock");
    if lock.exists() { Ok(()) } else { copy(&source.join("Cargo.lock"), &lock) }
}

/// Makes this the project of the editor that starts next. All paths count from its folder.
pub fn open_project(folder: &Path) -> Result<(), String> {
    let folder = std::path::absolute(folder).map_err(|e| e.to_string())?;
    if !is_project(&folder) {
        return Err(format!("{} is not a project of the engine", folder.display()));
    }
    let engine = engine_folder().ok_or("the folder of the engine is not here")?;
    // without its assets nothing works, so this one stops here
    rename_assets(&folder)?;
    if let Err(reason) = move_old_scripts(&folder) {
        report!(Error, "[Projects] the old scripts can not move: {reason}");
    }
    if let Err(reason) = change_scripts(&folder.join(ASSETS), &["rs", "cs"], &with_new_name) {
        report!(Error, "[Projects] a script still has the old name of the engine: {reason}");
    }
    if let Err(reason) = write_editor_files(&engine, source_folder().as_deref(), &folder) {
        report!(Warning, "[Projects] {reason}");
    }
    let mut list = ProjectList::load();
    list.add(&folder);
    list.save();
    std::env::set_current_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    set_project_folder(folder);
    Ok(())
}

/// The places of the panels are the same in all projects.
pub fn layout_file() -> Option<PathBuf> {
    Some(engine_folder()?.join("imgui.ini"))
}

/// Opens a project, or the start window when it is None, as a new process. The old one
/// closes, so nothing of its scripts and pictures is left.
pub(super) fn start_editor(project: Option<&Path>) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = std::process::Command::new(program);
    command.args(project).current_dir(engine_folder().unwrap_or_default());
    command.spawn().map(drop).map_err(|e| format!("the editor can not start: {e}"))
}

/// The scene that was open the last time.
pub(super) fn last_scene() -> Option<String> {
    read_json::<ProjectFile>(&project_folder()?.join(FILE)).scene
}

pub(super) fn remember_scene(key: &str) {
    let Some(project) = project_folder() else { return };
    let file = ProjectFile { scene: Some(key.to_string()) };
    if let Err(reason) = write_json(&project.join(FILE), &file) {
        report!(Warning, "[Projects] {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::script_files::LIST_FILE;
    use super::*;

    #[test]
    fn projects_have_their_own_files() {
        let root = std::env::temp_dir().join(format!("opengl-projects-{}", std::process::id()));
        let engine = root.join("My Engine");
        for (name, text) in [
            ("Assets/skybox/top.jpg", "sky"),
            ("Assets/Scenes/a.scene", "{}"),
            ("src/scripts/mod.rs", "mod gun;"),
            ("src/scripts/gun.rs", ""),
            ("Cargo.toml", "glam = { version = \"1\" }\n"),
            ("Cargo.lock", ""),
        ] {
            write(&engine.join(name), text).unwrap();
        }
        // `write` leaves a file alone when it is the same, an empty one is not there yet
        for name in ["src/scripts/gun.rs", "Cargo.lock"] {
            std::fs::write(engine.join(name), "").unwrap();
        }
        let (empty, samples) = (root.join("لعبتي"), root.join("b"));
        fill(&engine, &empty, false).unwrap();
        fill(&engine, &samples, true).unwrap();
        assert!(is_project(&empty) && is_project(&samples) && !is_project(&engine));
        let has = |project: &Path, name: &str| project.join(name).exists();
        assert!(has(&empty, "Assets/skybox/top.jpg") && has(&empty, LIST_FILE));
        assert!(!has(&empty, "Assets/Scenes/a.scene") && !has(&empty, "Assets/Scripts/gun.rs"));
        assert!(has(&samples, "Assets/Scenes/a.scene") && has(&samples, "Assets/Scripts/gun.rs"));
        assert!(!has(&samples, "src") && !has(&samples, "Assets/Scripts/mod.rs"));
        let list = std::fs::read_to_string(samples.join(LIST_FILE)).unwrap();
        assert!(list.contains("Assets/Scripts/gun.rs"));

        // a project from before
        copy(&engine.join("src"), &empty.join("src")).unwrap();
        move_old_scripts(&empty).unwrap();
        assert!(has(&empty, "Assets/Scripts/gun.rs") && !has(&empty, "src"));
        assert!(has(&empty, "target/old_src/scripts/mod.rs"));
        move_old_scripts(&empty).unwrap();
        // nothing is replaced
        assert!(fill(&engine, &empty, true).is_err());

        write_editor_files(&engine, Some(&engine), &empty).unwrap();
        let cargo = std::fs::read_to_string(empty.join("Cargo.toml")).unwrap();
        assert!(cargo.contains("My Engine/crates/engine") && cargo.contains("\"1\""));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_assets_of_an_old_project_get_the_right_name() {
        let root = std::env::temp_dir().join(format!("opengl-assets-{}", std::process::id()));
        write(&root.join("Assits/Scripts/a.rs"), "load(\"Assits/metal.jpg\") // Assits").unwrap();
        write(&root.join("Assits/Scripts/b.txt"), "Assits/").unwrap();
        rename_assets(&root).unwrap();
        let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
        assert!(!root.join("Assits").exists());
        assert_eq!(read("Assets/Scripts/a.rs"), "load(\"Assets/metal.jpg\") // Assits");
        assert_eq!(read("Assets/Scripts/b.txt"), "Assits/");
        rename_assets(&root).unwrap();
        // two folders are never mixed
        std::fs::create_dir(root.join("Assits")).unwrap();
        assert!(rename_assets(&root).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn old_scripts_get_the_new_name() {
        let rust = "use VeN0m::ecs::{Scene};\nlet a = \"by VeN0m\"; MyVeN0m::go();";
        let new_rust = "use VOID::ecs::{Scene};\nlet a = \"by VeN0m\"; MyVeN0m::go();";
        assert_eq!(with_new_name(rust), new_rust);
        let csharp = "using VeN0m;\nVeN0m.Transform t; // VeN0m.";
        assert_eq!(with_new_name(csharp), "using VOID;\nVOID.Transform t; // VeN0m.");
    }

    #[test]
    fn the_last_project_is_the_first_in_the_list() {
        let mut list = ProjectList::default();
        for name in ["a", "b", "a"] {
            list.add(Path::new(name));
        }
        assert_eq!(list.projects, ["a", "b"].map(PathBuf::from));
    }
}
