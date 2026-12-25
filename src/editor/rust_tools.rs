//! The Rust compiler for the scripts of a project. The app has its own one, so its users
//! install nothing: the engine is there as compiled libraries, and the linker works without
//! Visual Studio. From the source code, the Rust of this computer is used.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use super::build_job::cargo_build;
use super::project::{app_folder, cargo, command, source_folder};
use super::script_files::LIST_FILE;

const FOLDER: &str = "Rust";
const TARGET: &str = "x86_64-pc-windows-msvc";
/// The compiled engine and the libraries it uses.
const ENGINE: &str = "Rust/engine";
/// The libraries that a script can name, such as `glam=libglam-1234.rlib`.
const NAMES: &str = "names.txt";
const LINKER_FILES: &str = "Rust/linker";
/// Where `LINKER_FILES` comes from.
const LINKER_SOURCE: &str = "thirdparty/linker";
/// Only what changed is compiled again.
const CACHE: &str = "target/rust/cache";
const PACKAGE: &str = "opengl_scripts";

const ENGINE_PACKAGE: &str = "VOID";

/// What compiles the scripts of any project.
#[derive(Clone)]
pub(super) struct RustTools {
    compiler: PathBuf,
    /// The libraries that a script can name.
    names: Vec<(String, PathBuf)>,
    /// Where the libraries are that those use.
    folders: Vec<PathBuf>,
    /// None uses the linker of Visual Studio.
    linker: Option<PathBuf>,
}

impl RustTools {
    /// The scripts of a finished game are compiled for the program of the game,
    /// the others for this editor.
    pub fn find(for_game: bool) -> Result<Self, String> {
        match app_folder() {
            Some(app) => Self::in_app(&app),
            None => {
                let engine = source_folder().ok_or("the folder of the engine is not here")?;
                Self::from_source(&engine, for_game)
            }
        }
    }

    fn in_app(app: &Path) -> Result<Self, String> {
        let engine = app.join(ENGINE);
        let path = engine.join(NAMES);
        let names =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let names = names.lines().filter_map(|line| line.split_once('='));
        Ok(Self {
            compiler: app.join(FOLDER).join("bin/rustc.exe"),
            names: names.map(|(name, file)| (name.to_string(), engine.join(file))).collect(),
            // the linker files are named, so it does not use the ones of an installed Visual Studio
            folders: vec![app.join(LINKER_FILES), engine],
            linker: Some(app.to_path_buf()),
        })
    }

    /// Cargo compiles the engine first if it has to, and says where its libraries are.
    fn from_source(engine: &Path, for_game: bool) -> Result<Self, String> {
        let mut build = if for_game {
            cargo_build(engine, &["-p", ENGINE_PACKAGE])
        } else {
            let mut build = cargo(engine);
            build.args(["build", "-p", ENGINE_PACKAGE]);
            if !cfg!(debug_assertions) {
                build.arg("--release");
            }
            build
        };
        build.arg("--message-format=json");
        let messages = read_output(build)?;
        let libraries = Libraries::find(engine, &read_metadata(engine)?, &messages);
        let mut folders: Vec<_> = libraries
            .files
            .iter()
            .filter_map(|file| file.parent())
            .map(Path::to_path_buf)
            .collect();
        folders.sort();
        folders.dedup();
        Ok(Self { compiler: "rustc".into(), names: libraries.names, folders, linker: None })
    }

    /// Compiles the scripts to `output`. The errors are JSON lines in stderr.
    pub fn compile_command(
        &self,
        project: &Path,
        output: &Path,
        for_game: bool,
    ) -> Result<Command, String> {
        let failed = |e: std::io::Error| format!("{}: {e}", output.display());
        std::fs::create_dir_all(output.parent().unwrap_or(output)).map_err(failed)?;
        let mut command = command(&self.compiler);
        command
            .current_dir(project)
            .stdin(Stdio::null())
            .args(["--crate-name", PACKAGE, "--edition=2024", "--crate-type=cdylib"])
            .args(["--error-format=json", "-Cstrip=symbols"])
            .arg(if for_game { "-Copt-level=3" } else { "-Copt-level=1" })
            .arg(LIST_FILE)
            .arg("-o")
            .arg(output);
        if !for_game {
            command.arg(format!("-Cincremental={CACHE}"));
        }
        // the same as the program that loads them
        if for_game || self.linker.is_some() {
            command.arg("-Ctarget-feature=+crt-static");
        }
        for (name, file) in &self.names {
            command.arg("--extern").arg(format!("{name}={}", file.display()));
        }
        for folder in &self.folders {
            command.arg(format!("-Lnative={}", folder.display()));
            command.arg(format!("-Ldependency={}", folder.display()));
        }
        let Some(app) = &self.linker else { return Ok(command) };
        let linker = app.join(FOLDER).join(format!("lib/rustlib/{TARGET}/bin/rust-lld.exe"));
        command.arg(format!("-Clinker={}", linker.display())).arg("-Clinker-flavor=lld-link");
        for file in ["start.obj", "ucrtbase.lib"] {
            let file = app.join(LINKER_FILES).join(file);
            command.arg(format!("-Clink-arg={}", file.display()));
        }
        command.arg("-Clink-arg=/NODEFAULTLIB");
        Ok(command)
    }
}

/// What the program printed. The last lines of its errors when it failed.
fn read_output(mut command: Command) -> Result<String, String> {
    let output = command.output().map_err(|e| format!("can not start cargo: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<_> = errors.lines().rev().take(3).collect();
    let lines: Vec<_> = lines.into_iter().rev().collect();
    Err(format!("the engine does not compile: {}", lines.join(" ")))
}

fn read_metadata(engine: &Path) -> Result<Value, String> {
    let mut metadata = cargo(engine);
    metadata.args(["metadata", "--format-version=1"]);
    serde_json::from_str(&read_output(metadata)?).map_err(|e| e.to_string())
}

/// The names in the app and the files on this computer.
type Files = Vec<(PathBuf, PathBuf)>;

fn list(folder: &Path, wanted: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
    let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    files.filter(|path| path.is_file() && wanted(&name(path))).collect()
}

/// The parts of the Rust of this computer that compile a script.
fn compiler_files(sysroot: &Path) -> Files {
    let library = sysroot.join("lib/rustlib").join(TARGET);
    let licenses = sysroot.join("share/doc/rust");
    let mut files = list(&sysroot.join("bin"), |name| {
        name == "rustc.exe" || (name.starts_with("rustc_driver") && name.ends_with(".dll"))
    });
    files.extend(list(&library.join("bin"), |name| name == "rust-lld.exe"));
    files.extend(list(&library.join("lib"), |name| {
        name.ends_with(".rlib") || name.ends_with(".rmeta")
    }));
    files.extend(list(&licenses, |name| name.starts_with("COPYRIGHT")));
    files.extend(list(&licenses.join("licenses"), |_| true));
    let folder = Path::new(FOLDER);
    let in_app = |path: PathBuf| Some((folder.join(path.strip_prefix(sysroot).ok()?), path));
    files.into_iter().filter_map(in_app).collect()
}

/// The packages that a script is compiled with. A macro is a finished program, so
/// what it was made of is not needed.
fn needed_packages(metadata: &Value) -> (HashSet<&str>, HashMap<&str, &str>) {
    let list = |value: &'static str| metadata[value].as_array().into_iter().flatten();
    let macros: HashSet<_> = list("packages")
        .filter(|package| package["targets"][0]["kind"][0] == "proc-macro")
        .filter_map(|package| package["id"].as_str())
        .collect();
    let nodes = metadata["resolve"]["nodes"].as_array().into_iter().flatten();
    let nodes: HashMap<_, _> =
        nodes.filter_map(|node| Some((node["id"].as_str()?, node))).collect();
    let used_by = |id: &str| {
        let used = nodes.get(id).and_then(|node| node["deps"].as_array());
        used.into_iter().flatten().filter_map(|used| {
            let kinds = used["dep_kinds"].as_array()?;
            let is_normal = kinds.iter().any(|kind| kind["kind"].is_null());
            is_normal.then_some((used["pkg"].as_str()?, used["name"].as_str()?))
        })
    };
    let Some(scripts) = nodes.keys().find(|id| id.contains(PACKAGE)).copied() else {
        return Default::default();
    };
    let names = used_by(scripts).collect();
    let (mut needed, mut waiting) = (HashSet::new(), vec![scripts]);
    while let Some(id) = waiting.pop() {
        if needed.insert(id) && !macros.contains(id) {
            waiting.extend(used_by(id).map(|(id, _)| id));
        }
    }
    needed.remove(scripts);
    (needed, names)
}

/// The compiled engine.
struct Libraries {
    /// It and all that it uses.
    files: Vec<PathBuf>,
    /// The ones that a script can name.
    names: Vec<(String, PathBuf)>,
}

impl Libraries {
    /// `messages` is what cargo wrote about a build with the engine, one JSON in each line.
    fn find(engine: &Path, metadata: &Value, messages: &str) -> Self {
        let (needed, names) = needed_packages(metadata);
        let mut libraries = Self { files: Vec::new(), names: Vec::new() };
        for message in messages.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
        {
            let Some(id) = message["package_id"].as_str().filter(|id| needed.contains(id)) else {
                continue;
            };
            let texts = |name: &str| {
                let texts = message[name].as_array().cloned().unwrap_or_default();
                texts.into_iter().filter_map(|text| text.as_str().map(str::to_string))
            };
            if message["reason"] == "build-script-executed" {
                for folder in texts("linked_paths") {
                    let folder = folder.split_once('=').map_or(folder.as_str(), |(_, path)| path);
                    // not the ones of Visual Studio
                    if Path::new(folder).starts_with(engine) {
                        libraries
                            .files
                            .extend(list(Path::new(folder), |name| name.ends_with(".lib")));
                    }
                }
            }
            for path in texts("filenames").map(PathBuf::from) {
                let kind = path.extension().unwrap_or_default().to_string_lossy().into_owned();
                if let (Some(name), "rlib") = (names.get(id), kind.as_str()) {
                    libraries.names.push((name.to_string(), path.clone()));
                }
                if matches!(kind.as_str(), "rlib" | "dll") {
                    libraries.files.push(path);
                }
            }
        }
        libraries
    }
}

/// Everything in the app that compiles scripts, and the text of `NAMES` for `write_names`.
/// `build` compiles the editor of the app: nothing is compiled again, cargo only names the files.
pub(super) fn files_for_app(engine: &Path, mut build: Command) -> Result<(Files, String), String> {
    let mut sysroot = command("rustc");
    sysroot.args(["--print", "sysroot"]).current_dir(engine);
    let mut files = compiler_files(Path::new(read_output(sysroot)?.trim()));
    let linker_files = list(&engine.join(LINKER_SOURCE), |_| true);
    if files.is_empty() || linker_files.is_empty() {
        return Err("the Rust compiler was not found".into());
    }
    let name = |path: &Path| path.file_name().unwrap_or_default().to_os_string();
    let mut add = |folder: &str, path: PathBuf| {
        files.push((Path::new(folder).join(name(&path)), path));
    };
    linker_files.into_iter().for_each(|path| add(LINKER_FILES, path));
    build.arg("--message-format=json");
    let libraries = Libraries::find(engine, &read_metadata(engine)?, &read_output(build)?);
    if libraries.names.len() < 2 {
        return Err("cargo did not say where the libraries of the engine are".into());
    }
    libraries.files.into_iter().for_each(|path| add(ENGINE, path));
    let names = libraries.names.iter();
    let names =
        names.map(|(library, path)| format!("{library}={}\n", name(path).to_string_lossy()));
    Ok((files, names.collect()))
}

pub(super) fn write_names(app: &Path, names: &str) -> Result<(), String> {
    let path = app.join(ENGINE).join(NAMES);
    std::fs::write(&path, names).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_app_gets_only_the_libraries_that_scripts_need() {
        let package = |id: &str, kind: &str| json!({"id": id, "targets": [{"kind": [kind]}]});
        let uses =
            |id: &str, kind: Value| json!({"pkg": id, "name": id, "dep_kinds": [{ "kind": kind }]});
        let metadata = json!({
            "packages": [package("engine", "lib"), package("derive", "proc-macro")],
            "resolve": {"nodes": [
                {"id": "opengl_scripts", "deps": [uses("engine", Value::Null)]},
                {"id": "engine", "deps": [uses("derive", Value::Null), uses("cc", json!("build"))]},
                {"id": "derive", "deps": [uses("syn", Value::Null)]},
            ]},
        });
        let made = |id: &str, file: &str| {
            json!({"reason": "compiler-artifact", "package_id": id, "filenames": [file]})
                .to_string()
        };
        let messages = [
            made("engine", "target/libengine-1.rlib"),
            made("derive", "target/derive-2.dll"),
            made("syn", "target/libsyn-3.rlib"),
            made("cc", "target/libcc-4.rlib"),
        ];
        let libraries = Libraries::find(Path::new("p"), &metadata, &messages.join("\n"));
        let engine = PathBuf::from("target/libengine-1.rlib");
        assert_eq!(libraries.files, [engine.clone(), "target/derive-2.dll".into()]);
        assert_eq!(libraries.names, [("engine".to_string(), engine)]);
    }
}
