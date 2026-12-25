use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::build_job::open_with_windows;
use super::project::{command, project_folder};
use super::projects::name_of;
use super::zed_window;

/// Set it to use another program that takes the same arguments as Zed.
const VARIABLE: &str = "ENGINE_CODE_EDITOR";
const PROGRAM: &str = "zed.exe";

/// Zed itself can need a while when it was closed.
const LONGEST_START: Duration = Duration::from_secs(15);
const CHECK_TIME: Duration = Duration::from_millis(200);
/// Zed reads the list of files after its window opens.
const READ_TIME: Duration = Duration::from_secs(1);

/// A line of a file. Both numbers start at 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CodePlace {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
}

impl CodePlace {
    pub fn start_of(path: PathBuf) -> Self {
        Self { path, line: 1, column: 1 }
    }
}

fn find_zed() -> Option<PathBuf> {
    if let Some(program) = std::env::var_os(VARIABLE) {
        return Some(program.into());
    }
    let mut folders: Vec<_> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        folders.push(Path::new(&local).join("Programs/Zed/bin"));
    }
    folders.into_iter().map(|folder| folder.join(PROGRAM)).find(|path| path.is_file())
}

/// Opens the project in Zed with the cursor at this place. Returns what to tell the user.
pub(super) fn open_code(place: &CodePlace) -> String {
    let CodePlace { line, column, .. } = *place;
    let path = std::path::absolute(&place.path).unwrap_or_else(|_| place.path.clone());
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let Some(zed) = find_zed() else {
        open_with_windows(&path);
        return format!("Zed was not found, so Windows opens {name}");
    };
    // the project can take a moment to open
    std::thread::spawn(move || {
        if let Err(e) = open_in_zed(&zed, &path, line, column) {
            report!(Error, "Zed can not start: {e}");
        }
    });
    format!("Opening {name} in Zed")
}

/// The project has its own window in Zed. In the window of another folder, also of one around
/// the project, Zed does not know the types of the engine.
fn open_in_zed(zed: &Path, path: &Path, line: usize, column: usize) -> std::io::Result<()> {
    if let Some(project) = project_folder() {
        let name = name_of(&project);
        if !zed_window::is_open(&name) {
            command(zed).arg("--new").arg(&project).spawn()?;
            wait_for_window(&name);
        }
        zed_window::bring_to_front(&name);
    }
    // not together with the folder: Zed would open the file as if it had no project
    let mut file = path.as_os_str().to_os_string();
    file.push(format!(":{line}:{column}"));
    command(zed).arg("--add").arg(file).spawn().map(drop)
}

fn wait_for_window(name: &str) {
    let started = Instant::now();
    while !zed_window::is_open(name) {
        if started.elapsed() > LONGEST_START {
            return;
        }
        std::thread::sleep(CHECK_TIME);
    }
    std::thread::sleep(READ_TIME);
}
