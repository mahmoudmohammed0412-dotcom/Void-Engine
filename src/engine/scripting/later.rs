use super::{FileScript, FileScripts};

/// A change of the scripts that are running right now. It waits until they are done.
/// The texts are the files.
pub(crate) enum Later {
    Add(FileScript),
    Remove(String),
    SetActive(String, bool),
}

impl Later {
    pub fn apply(self, scripts: &mut FileScripts) {
        match self {
            Self::Add(script) => {
                scripts.add(script);
            }
            Self::Remove(file) => scripts.scripts.retain(|script| script.file != file),
            Self::SetActive(file, active) => {
                if let Some(script) = scripts.find_mut(&file) {
                    script.active = active;
                }
            }
        }
    }
}
