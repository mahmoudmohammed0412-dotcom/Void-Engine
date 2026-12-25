use std::path::{Path, PathBuf};

use super::project::project_folder;
use VOID::component::ComponentRegistry;
use VOID::live_scripts;

const FOLDER: &str = "target/live";

/// Loads the scripts into the running editor.
pub(super) struct ScriptLibraries {
    folder: Option<PathBuf>,
    count: usize,
}

impl ScriptLibraries {
    pub fn new() -> Self {
        let live = project_folder().map(|project| project.join(FOLDER));
        // the files of editors that are closed. Windows keeps the ones that are in use
        for old in live.iter().filter_map(|live| std::fs::read_dir(live).ok()).flatten().flatten() {
            std::fs::remove_dir_all(old.path()).ok();
        }
        let folder = live.map(|live| live.join(std::process::id().to_string()));
        Self { folder, count: 0 }
    }

    /// Returns the scripts of the library. A library is never unloaded, because
    /// something in the scene could still use its code.
    pub fn load(&mut self, library: &Path) -> Result<ComponentRegistry, String> {
        let folder = self.folder.as_ref().ok_or("the folder of the project is not here")?;
        // a loaded file is locked, and the compiler must be able to write the next one
        self.count += 1;
        let copy = folder.join(format!("scripts_{}.dll", self.count));
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::copy(library, &copy))
            .map_err(|e| format!("{}: {e}", copy.display()))?;

        live_scripts::load(&copy)
    }
}
