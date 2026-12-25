//! Compiles the scripts with the C# compiler of the installed .NET SDK.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::clr::LIBRARY;
use crate::log::Place;
use crate::scripting::ScriptLibrary;

/// The C# part of the engine.
pub const LIBRARY_FILES: [(&str, &str); 9] = [
    ("Behaviour.cs", include_str!("library/Behaviour.cs")),
    ("Components.cs", include_str!("library/Components.cs")),
    ("Engine.cs", include_str!("library/Engine.cs")),
    ("EngineObject.cs", include_str!("library/EngineObject.cs")),
    ("Host.cs", include_str!("library/Host.cs")),
    ("KeyCode.cs", include_str!("library/KeyCode.cs")),
    ("Script.cs", include_str!("library/Script.cs")),
    ("Vectors.cs", include_str!("library/Vectors.cs")),
    ("World.cs", include_str!("library/World.cs")),
];

/// The first version whose C# has everything that `library` uses.
const OLDEST: u32 = 9;
const DOWNLOAD: &str = "https://dotnet.microsoft.com/download";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileError {
    pub text: String,
    pub place: Option<Place>,
}

impl From<String> for CompileError {
    fn from(text: String) -> Self {
        Self { text, place: None }
    }
}

/// The app has its own .NET here, next to the program, so its users install nothing.
pub const APP_FOLDER: &str = "DotNet";
const COMPILER: &str = "Roslyn/bincore";
/// The files in `COMPILER` that compile C#.
const COMPILER_FILES: [&str; 4] = [
    "csc.dll",
    "csc.runtimeconfig.json",
    "Microsoft.CodeAnalysis.dll",
    "Microsoft.CodeAnalysis.CSharp.dll",
];

/// The parts of .NET on this computer.
#[derive(Clone, Debug)]
pub struct Sdk {
    /// `dotnet.exe` and the licenses are here.
    pub folder: PathBuf,
    pub version: u32,
    /// The files that run a program.
    pub runtime: PathBuf,
    compiler: PathBuf,
    /// The files that the compiler needs to know the types of .NET.
    references: PathBuf,
}

/// The file with the compiled scripts.
pub(super) const SCRIPTS: &str = "Scripts.dll";

type Version = (u32, u32, u32);

/// `9.0.23` and `10.0.100-rc.1`.
fn version_of(name: &str) -> Option<Version> {
    let mut numbers = name.split('-').next()?.split('.').map(|part| part.parse().ok());
    Some((numbers.next()??, numbers.next()??, numbers.next()??))
}

/// The folders with a version as their name, the newest first.
fn versions_in(folder: &Path) -> Vec<(Version, PathBuf)> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut versions: Vec<_> = files
        .filter_map(|file| Some((version_of(&file.file_name().to_string_lossy())?, file.path())))
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions
}

fn newest(folder: &Path, major: u32) -> Option<PathBuf> {
    versions_in(folder).into_iter().find(|(version, _)| version.0 == major).map(|(_, path)| path)
}

impl Sdk {
    pub fn find() -> Result<Self, String> {
        let mut folders: Vec<PathBuf> = Vec::new();
        let program = std::env::current_exe().ok();
        folders.extend(program.and_then(|path| Some(path.parent()?.join(APP_FOLDER))));
        folders.extend(std::env::var_os("DOTNET_ROOT").map(PathBuf::from));
        folders
            .extend(std::env::var_os("ProgramFiles").map(|path| Path::new(&path).join("dotnet")));
        folders.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        folders.iter().find_map(|folder| Self::in_folder(folder)).ok_or_else(|| {
            format!("scripts in C# need the .NET SDK, version {OLDEST} or newer: {DOWNLOAD}")
        })
    }

    fn in_folder(folder: &Path) -> Option<Self> {
        versions_in(&folder.join("sdk")).into_iter().find_map(|((major, ..), sdk)| {
            let compiler = sdk.join(COMPILER).join("csc.dll");
            let packs = newest(&folder.join("packs/Microsoft.NETCore.App.Ref"), major)?;
            let references = packs.join(format!("ref/net{major}.0"));
            let runtime = newest(&folder.join("shared/Microsoft.NETCore.App"), major)?;
            let complete = major >= OLDEST && compiler.is_file() && references.is_dir();
            complete.then(|| Self {
                folder: folder.to_path_buf(),
                version: major,
                runtime,
                compiler,
                references,
            })
        })
    }

    /// The names in `APP_FOLDER` and the files on this computer. `in_folder` finds them there.
    pub fn files_for_app(&self) -> Vec<(PathBuf, PathBuf)> {
        let mut files: Vec<_> = COMPILER_FILES
            .iter()
            .map(|name| self.compiler.with_file_name(name))
            .chain(
                ["dotnet.exe", "LICENSE.txt", "ThirdPartyNotices.txt"].map(|n| self.folder.join(n)),
            )
            .collect();
        let host = newest(&self.folder.join("host/fxr"), self.version);
        for folder in [Some(&self.runtime), Some(&self.references), host.as_ref()] {
            let inside = folder.and_then(|folder| std::fs::read_dir(folder).ok());
            files.extend(inside.into_iter().flatten().flatten().map(|file| file.path()));
        }
        // the references have big files with help texts
        files.retain(|path| path.is_file() && path.extension().is_none_or(|e| e != "xml"));
        files
            .into_iter()
            .filter_map(|path| Some((path.strip_prefix(&self.folder).ok()?.to_path_buf(), path)))
            .collect()
    }

    /// Compiles the C# part of the engine once, and then the scripts.
    /// `project` is the folder from where `sources` and the places of errors count.
    pub fn compile(
        &self,
        project: &Path,
        sources: &[PathBuf],
        output: &Path,
        for_game: bool,
    ) -> Result<ScriptLibrary, Vec<CompileError>> {
        let absolute = |path| std::path::absolute(path).map_err(|e| vec![e.to_string().into()]);
        let (project, output) = (&absolute(project)?, &absolute(output)?);
        let engine = self.compile_library(output).map_err(|e| vec![e.into()])?;
        let scripts = output.join(SCRIPTS);
        let mut arguments = vec!["-target:library".to_string()];
        arguments.push(format!("-reference:{}", engine.display()));
        arguments.push(if for_game { "-optimize+" } else { "-optimize-" }.into());
        // the folders of this computer do not belong in a program that others get
        arguments.push(format!("-pathmap:{}=.", project.display()));
        arguments.extend(sources.iter().map(|path| path.display().to_string()));
        self.run(project, output, &scripts, arguments)?;
        Ok(ScriptLibrary { runtime: self.runtime.clone(), engine, scripts, files: Vec::new() })
    }

    /// What `compile` made the last time.
    pub fn compiled(&self, output: &Path) -> Option<ScriptLibrary> {
        let (engine, scripts) = (self.library_file(output), output.join(SCRIPTS));
        let is_there = engine.is_file() && scripts.is_file();
        is_there.then(|| ScriptLibrary {
            runtime: self.runtime.clone(),
            engine,
            scripts,
            files: Vec::new(),
        })
    }

    /// It has its own folder for each version, because a running editor locks the file.
    fn library_file(&self, output: &Path) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        LIBRARY_FILES.hash(&mut hasher);
        self.references.hash(&mut hasher);
        let folder = output.join(format!("engine_{:016x}", hasher.finish()));
        folder.join(format!("{LIBRARY}.dll"))
    }

    fn compile_library(&self, output: &Path) -> Result<PathBuf, String> {
        let library = self.library_file(output);
        let folder = library.parent().unwrap_or(output).to_path_buf();
        if library.is_file() {
            return Ok(library);
        }
        let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
        std::fs::create_dir_all(&folder).map_err(failed)?;
        let mut arguments =
            ["-target:library", "-unsafe+", "-optimize+"].map(str::to_string).to_vec();
        for (name, code) in LIBRARY_FILES {
            std::fs::write(folder.join(name), code).map_err(failed)?;
            arguments.push(name.to_string());
        }
        let done = self.run(&folder, &folder, &library, arguments);
        done.map_err(|errors| {
            let texts: Vec<_> = errors.iter().map(|error| error.text.as_str()).collect();
            format!("the C# part of the engine does not compile: {}", texts.join(", "))
        })?;
        Ok(library)
    }

    /// The program of .NET without its own console window.
    fn dotnet(&self, temporary: &Path) -> Command {
        let mut command = Command::new(self.folder.join("dotnet.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
            .env("TMP", temporary)
            .env("TEMP", temporary)
            .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .stdin(Stdio::null());
        command
    }

    /// The names of the files in `runtime` that these libraries need.
    pub(super) fn needed_files(
        &self,
        libraries: &[PathBuf],
        output: &Path,
    ) -> Result<Vec<String>, String> {
        let output = std::path::absolute(output).map_err(|e| e.to_string())?.join("tool");
        std::fs::create_dir_all(&output).map_err(|e| e.to_string())?;
        let tool = output.join("Needed.dll");
        let write = |name: &str, text: &str| {
            std::fs::write(output.join(name), text).map_err(|e| format!("{name}: {e}"))
        };
        write("Needed.cs", include_str!("tool/Needed.cs"))?;
        let version = self.runtime.file_name().unwrap_or_default().to_string_lossy();
        let framework = serde_json::json!({
            "name": "Microsoft.NETCore.App",
            "version": version,
        });
        let options = serde_json::json!({ "runtimeOptions": { "framework": framework } });
        write("Needed.runtimeconfig.json", &options.to_string())?;
        let arguments = ["-target:exe", "Needed.cs"].map(str::to_string).to_vec();
        self.run(&output, &output, &tool, arguments).map_err(|errors| errors[0].text.clone())?;
        let result = self.dotnet(&output).arg(&tool).arg(&self.runtime).args(libraries).output();
        let result = result.map_err(|e| e.to_string())?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&result.stdout).lines().map(str::to_string).collect())
    }

    fn run(
        &self,
        folder: &Path,
        temporary: &Path,
        output: &Path,
        arguments: Vec<String>,
    ) -> Result<(), Vec<CompileError>> {
        let failed = |text: String| vec![CompileError::from(text)];
        let list = |folder: &Path| std::fs::read_dir(folder).map_err(|e| failed(e.to_string()));
        std::fs::create_dir_all(temporary).map_err(|e| failed(e.to_string()))?;
        let mut lines = vec![
            "-nologo".to_string(),
            "-nostdlib+".into(),
            "-langversion:latest".into(),
            "-deterministic+".into(),
            "-debug:portable".into(),
            // only errors matter here, Zed shows the warnings
            "-warn:0".into(),
            "-utf8output".into(),
            "-preferreduilang:en-US".into(),
            format!("-out:{}", output.display()),
        ];
        for file in list(&self.references)?.flatten() {
            let path = file.path();
            if path.extension().is_some_and(|extension| extension == "dll") {
                lines.push(format!("-reference:{}", path.display()));
            }
        }
        lines.extend(arguments);
        // the quotes are for spaces in a path
        let text: String = lines.iter().map(|line| format!("\"{line}\"\n")).collect();
        let list_file = temporary.join("arguments.rsp");
        std::fs::write(&list_file, text).map_err(|e| failed(e.to_string()))?;

        let result = self
            .dotnet(temporary)
            .arg(&self.compiler)
            // the default files would add more references
            .arg("-noconfig")
            .arg(format!("@{}", list_file.display()))
            .current_dir(folder)
            .output()
            .map_err(|e| failed(format!("the C# compiler can not start: {e}")))?;
        if result.status.success() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&result.stdout);
        let mut errors: Vec<_> = text.lines().filter_map(read_error).collect();
        if errors.is_empty() {
            let more = String::from_utf8_lossy(&result.stderr);
            errors = failed(format!("the C# compiler failed: {text}{more}"));
        }
        Err(errors)
    }
}

/// `Assits\Scripts\A.cs(3,5): error CS1002: ; expected`.
fn read_error(line: &str) -> Option<CompileError> {
    let (start, text) = line.split_once("error ")?;
    let (code, text) = text.split_once(": ")?;
    let place = start.trim_end().trim_end_matches(':').strip_suffix(')').and_then(|start| {
        let (file, numbers) = start.rsplit_once('(')?;
        let mut numbers = numbers.split(',').map(|number| number.parse().ok());
        Some(Place {
            file: file.replace('\\', "/"),
            line: numbers.next()??,
            column: numbers.next()??,
        })
    });
    Some(CompileError { text: format!("{text} ({code})"), place })
}
