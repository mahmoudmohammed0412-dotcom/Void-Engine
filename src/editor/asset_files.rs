//! Changes the files of the assets folder: new ones, new names and the Recycle Bin.

use std::path::{Path, PathBuf};

use super::script_files::structs_of;
use VOID::assets::{AssetKind, AssetLibrary};
use VOID::scene_file::{PrefabData, short_scene_name};
use VOID::skybox::SkyBox;

/// Never replaces a file.
pub(super) fn create_file(path: &Path, text: &str) -> Result<PathBuf, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(failed)?;
    let mut file = std::fs::File::create_new(path).map_err(failed)?;
    std::io::Write::write_all(&mut file, text.as_bytes()).map_err(failed)?;
    Ok(path.to_path_buf())
}

/// `Scripts/Enemies/Bat.lua` is in `Scripts/Enemies/`, and `a.png` is in the first folder.
pub(super) fn folder_of(key: &str) -> &str {
    key.trim_end_matches('/').rfind('/').map_or("", |end| &key[..=end])
}

/// The last part of a file or a folder.
pub(super) fn name_in(key: &str) -> &str {
    let key = key.trim_end_matches('/');
    &key[folder_of(key).len()..]
}

/// Every scene looks for the pictures of the sky in the same folder.
pub(super) fn is_sky(key: &str) -> bool {
    let key = format!("Assets/{}", key.trim_end_matches('/')).to_lowercase();
    SkyBox::files().any(|file| {
        let rest = file.to_lowercase();
        rest.strip_prefix(&key).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// The scenes and scripts with this file in their text, or a file of this folder.
/// They are the ones that would miss it.
pub(super) fn users_of(assets: &AssetLibrary, key: &str) -> Vec<String> {
    let mut texts: Vec<_> = match key.strip_suffix('/') {
        Some(_) => vec![format!("\"{key}"), format!("'{key}")],
        None => ["\"", "'"].map(|quote| format!("{quote}{key}{quote}")).into(),
    };
    // a picture inside a model
    texts.push(format!("\"{key}#"));
    let short = short_scene_name(key).or_else(|| PrefabData::short_name(key));
    texts.extend(short.into_iter().flat_map(|name| [format!("\"{name}\""), format!("'{name}'")]));
    if key.ends_with(".rs") {
        // scenes know a Rust script by its struct
        texts.extend(structs_of(&assets.path_of(key)).iter().map(|name| format!("\"{name}\"")));
    }
    let is_inside = |file: &str| file == key || (key.ends_with('/') && file.starts_with(key));
    let can_name = |kind: AssetKind| {
        matches!(kind, AssetKind::Scene | AssetKind::Prefab) || kind.is_script()
    };
    let files = assets.files().filter(|(file, kind)| can_name(*kind) && !is_inside(file));
    files
        .filter(|(file, _)| {
            let text = std::fs::read_to_string(assets.path_of(file)).unwrap_or_default();
            texts.iter().any(|name| text.contains(name))
        })
        .map(|(file, _)| file.to_string())
        .collect()
}

/// The class of a C# script needs the name of its file.
pub(super) fn rename_word(text: &str, old: &str, new: &str) -> String {
    let is_letter = |c: char| c.is_alphanumeric() || c == '_';
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(old) {
        let after = &rest[start + old.len()..];
        let is_word = !rest[..start].ends_with(is_letter) && !after.starts_with(is_letter);
        result.push_str(&rest[..start]);
        result.push_str(if is_word { new } else { old });
        rest = after;
    }
    result + rest
}

/// Moves a file or a folder to the Recycle Bin.
pub(super) fn recycle(path: &Path) -> Result<(), String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !path.exists() {
        return Err(format!("{} is not there", path.display()));
    }
    system::recycle(&path)?;
    // the user said no, or another program uses it
    if path.exists() { Err(format!("{} was not deleted", path.display())) } else { Ok(()) }
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    const DELETE: u32 = 3;
    /// To the Recycle Bin, without a question and a progress window. Windows still asks
    /// when the disk has no bin, because then the files are gone.
    const FLAGS: u16 = 0x40 | 0x10 | 0x4 | 0x400 | 0x4000;

    #[repr(C)]
    struct FileOperation {
        window: *mut c_void,
        what: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        aborted: i32,
        names: *mut c_void,
        title: *const u16,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(operation: *mut FileOperation) -> i32;
    }

    pub fn recycle(path: &Path) -> Result<(), String> {
        // a list of files ends with two zeros
        let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
        let mut operation = FileOperation {
            window: null_mut(),
            what: DELETE,
            from: from.as_ptr(),
            to: null(),
            flags: FLAGS,
            aborted: 0,
            names: null_mut(),
            title: null(),
        };
        match unsafe { SHFileOperationW(&mut operation) } {
            0 => Ok(()),
            code => Err(format!("Windows can not delete {} (error {code})", path.display())),
        }
    }
}

#[cfg(not(windows))]
mod system {
    pub fn recycle(_path: &std::path::Path) -> Result<(), String> {
        Err("there is no Recycle Bin on this system".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_a_folder_and_a_name() {
        for (key, folder, name) in
            [("a.png", "", "a.png"), ("A/b/c.lua", "A/b/", "c.lua"), ("A/b/", "A/", "b")]
        {
            assert_eq!((folder_of(key), name_in(key)), (folder, name), "{key}");
        }
        assert!(is_sky("skybox/") && !is_sky("sky/") && !is_sky("skybox2/"));
    }

    #[test]
    fn only_the_whole_word_changes() {
        let code = "class Gun : Behaviour { Gun other; GunShop shop; int myGun; }";
        let new = "class Bow : Behaviour { Bow other; GunShop shop; int myGun; }";
        assert_eq!(rename_word(code, "Gun", "Bow"), new);
    }
}
