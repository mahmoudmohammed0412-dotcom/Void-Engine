//! The files of a finished game that has scripts in C#. Its players install nothing.

use std::path::{Path, PathBuf};

use super::Sdk;
use super::clr::LIBRARY;
use super::sdk::SCRIPTS;
use crate::assets::asset_path;
use crate::scripting::ScriptLibrary;

pub const FOLDER: &str = "CSharp";
const RUNTIME: &str = "runtime";
/// The keys of the script files, one in each line.
const LIST: &str = "scripts.txt";

/// .NET looks for them itself, so no library says that it needs them.
/// The last one finds the line of an error.
const ALWAYS: [&str; 4] = [
    "coreclr.dll",
    "clrjit.dll",
    "System.Private.CoreLib.dll",
    "System.Diagnostics.StackTrace.dll",
];
const LICENSES: [&str; 2] = ["LICENSE.txt", "ThirdPartyNotices.txt"];

/// Finds the scripts next to the running game. None when it has no scripts in C#.
pub fn game_library() -> Option<ScriptLibrary> {
    let folder = asset_path(FOLDER);
    let files = std::fs::read_to_string(folder.join(LIST)).ok()?;
    Some(ScriptLibrary {
        runtime: folder.join(RUNTIME),
        engine: folder.join(format!("{LIBRARY}.dll")),
        scripts: folder.join(SCRIPTS),
        files: files.lines().map(str::to_string).collect(),
    })
}

/// The names in the folder of the game and the files on this computer.
/// `scripts` are the keys of the script files.
pub fn pack(
    sdk: &Sdk,
    library: &ScriptLibrary,
    output: &Path,
    scripts: &[String],
) -> Result<Vec<(String, PathBuf)>, String> {
    let list = output.join(LIST);
    std::fs::write(&list, scripts.join("\n")).map_err(|e| format!("{}: {e}", list.display()))?;
    let symbols = library.scripts.with_extension("pdb");
    let mut files: Vec<_> = [list, library.engine.clone(), library.scripts.clone(), symbols]
        .into_iter()
        .map(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (format!("{FOLDER}/{name}"), path)
        })
        .collect();

    let in_runtime = |name: &str| sdk.runtime.join(name);
    let roots = [
        library.engine.clone(),
        library.scripts.clone(),
        in_runtime("System.Diagnostics.StackTrace.dll"),
    ];
    let mut names = sdk.needed_files(&roots, output)?;
    names.extend(ALWAYS.map(str::to_string));
    names.sort();
    names.dedup();
    for name in names {
        files.push((format!("{FOLDER}/{RUNTIME}/{name}"), in_runtime(&name)));
    }
    for name in LICENSES {
        let path = sdk.folder.join(name);
        if path.is_file() {
            files.push((format!("{FOLDER}/{RUNTIME}/{name}"), path));
        }
    }
    Ok(files)
}
