//! Makes the files of new Rust scripts, and the list of all scripts that the compiler starts with.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::asset_files::create_file;
use super::project::write_if_new;
use VOID::assets::{AssetKind, AssetLibrary, RUST_EXTENSION};

const TEMPLATE: &str = "\
use VOID::component::{Behaviour, ObjectRef, Ref, ScriptContext};

// the other scripts, for fields such as `pub other: Ref<OtherScript>`
use super::*;

#[derive(Default, Behaviour)]
pub struct NAME {
    /// Public fields show in the Inspector.
    pub speed: f32,
}

impl Behaviour for NAME {
    /// Runs once, before the first update.
    fn start(&mut self, _ctx: &mut ScriptContext) {}

    /// Runs every frame.
    fn update(&mut self, _ctx: &mut ScriptContext) {}
}
";

/// The first file that the compiler reads. It is new each time, from the files in the assets.
pub(super) const LIST_FILE: &str = "Scripts.rs";
const ASSETS: &str = "Assits";

const LIST_START: &str = "\
// Made by the editor from the Rust files in Assits. Changes here are lost.
#![allow(unused_imports)]

// every script can use `log!`, `warn!` and `error!`
#[macro_use]
extern crate VOID;
";

/// Names that the script files already use for something else. Every script sees the others,
/// so the names of Rust itself are here too.
const TAKEN: &str = " Behaviour ScriptContext ComponentRegistry ObjectRef Ref Self Option Some \
    None Result Ok Err String Vec Box Default Clone Copy Drop Fn FnMut FnOnce From Into Iterator \
    Send Sync Sized Std Core Alloc Glam ";
/// Words of Rust that are not allowed as the name of a file.
const KEYWORDS: &str = " abstract as async await become box break const continue crate do dyn \
    else enum extern false final fn for gen if impl in let loop macro match mod move mut \
    override priv pub ref return self static struct super trait true try type typeof union \
    unsafe unsized use virtual where while yield ";

/// `BallShooter` is in `ball_shooter`.
fn file_stem(name: &str) -> String {
    let mut stem = String::new();
    let mut last = '_';
    for character in name.chars() {
        if character.is_ascii_uppercase() && last != '_' && !last.is_ascii_uppercase() {
            stem.push('_');
        }
        stem.push(character.to_ascii_lowercase());
        last = character;
    }
    stem
}

/// `ball shooter` becomes `BallShooter`. None when it can not be the name of a script.
pub(super) fn script_name(text: &str) -> Option<String> {
    let mut name = String::new();
    for word in text.split([' ', '-']) {
        let mut letters = word.chars();
        name.extend(letters.next().map(|letter| letter.to_ascii_uppercase()));
        name.push_str(letters.as_str());
    }
    let valid = name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !TAKEN.contains(&format!(" {name} "))
        && !KEYWORDS.contains(&format!(" {} ", file_stem(&name)));
    valid.then_some(name)
}

pub(super) fn script_file(name: &str) -> String {
    format!("{}.rs", file_stem(name))
}

/// Returns the new file.
pub(super) fn create_script(path: &Path, name: &str) -> Result<PathBuf, String> {
    create_file(path, &TEMPLATE.replace("NAME", name))
}

/// The Rust files in the assets of a project, with their paths from its folder.
pub(super) fn scripts_in(project: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![ASSETS.to_string()];
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(project.join(&folder)).into_iter().flatten().flatten() {
            let name = format!("{folder}/{}", file.file_name().to_string_lossy());
            if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(name);
            } else if Path::new(&name).extension().is_some_and(|other| other == RUST_EXTENSION) {
                files.push(name);
            }
        }
    }
    files.sort();
    files
}

/// `my gun.rs` is the module `my_gun`. Files in other folders can have the same name.
fn module_name(file: &str, used: &mut HashSet<String>) -> String {
    let stem = Path::new(file).file_stem().unwrap_or_default().to_string_lossy();
    let mut name: String =
        stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let is_word = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && !KEYWORDS.contains(&format!(" {name} "))
        && !TAKEN.to_lowercase().contains(&format!(" {} ", name.to_lowercase()));
    if !is_word {
        name = format!("script_{name}");
    }
    let mut free = name.clone();
    let mut number = 2;
    while !used.insert(free.clone()) {
        free = format!("{name}_{number}");
        number += 1;
    }
    free
}

/// The structs that are scripts: `impl Behaviour for Gun`.
fn behaviours_of(source: &str) -> Vec<&str> {
    let lines = source.lines().map(str::trim_start).filter(|line| line.starts_with("impl"));
    lines
        .filter_map(|line| line.split_once("Behaviour for "))
        .filter_map(|(_, rest)| rest.split(|c: char| !c.is_alphanumeric() && c != '_').next())
        .filter(|name| !name.is_empty())
        .collect()
}

fn list_of(files: &[(String, String)]) -> String {
    let mut used = HashSet::new();
    let (mut modules, mut lines) = (String::new(), String::new());
    for (file, source) in files {
        let module = module_name(file, &mut used);
        modules.push_str(&format!("\n#[path = {file:?}]\nmod {module};\npub use {module}::*;\n"));
        for name in behaviours_of(source) {
            lines.push_str(&format!("    registry.register::<{module}::{name}>();\n"));
        }
    }
    format!(
        "{LIST_START}{modules}\n#[allow(unused_variables)]\n\
         pub fn register_all(registry: &mut VOID::component::ComponentRegistry) {{\n{lines}}}\n\n\
         VOID::export_scripts!(register_all);\n"
    )
}

/// Writes the list again when a script is new, gone or in another folder. True when it changed.
pub(super) fn update_list(project: &Path) -> Result<bool, String> {
    let read = |file: String| {
        let source = std::fs::read_to_string(project.join(&file)).unwrap_or_default();
        (file, source)
    };
    let files: Vec<_> = scripts_in(project).into_iter().map(read).collect();
    write_if_new(&project.join(LIST_FILE), &list_of(&files))
}

/// The file of the script with this name.
pub(super) fn find_script(assets: &AssetLibrary, name: &str) -> Option<PathBuf> {
    let files = assets.files_of(AssetKind::Script).into_iter().map(|key| assets.path_of(&key));
    files.into_iter().find(|path| structs_of(path).iter().any(|other| other == name))
}

/// The structs of a script file.
pub(super) fn structs_of(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|line| line.strip_prefix("pub struct "))
        .filter_map(|rest| rest.split(|c: char| !c.is_alphanumeric() && c != '_').next())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_types_and_files() {
        assert_eq!(script_name("ball shooter").as_deref(), Some("BallShooter"));
        assert_eq!(script_file("BallShooter"), "ball_shooter.rs");
        assert_eq!(script_file("UIText2"), "uitext2.rs");
        for name in ["", "2Fast", "a/b", "Match", "Mod", "Behaviour", "String", "\u{645}"] {
            assert_eq!(script_name(name), None, "{name}");
        }
    }

    #[test]
    fn the_list_has_all_scripts() {
        let script = |name: &str| format!("pub struct {name};\nimpl Behaviour for {name} {{\n}}\n");
        let files = [
            ("Assits/Enemies/gun.rs", script("Gun")),
            ("Assits/Player/gun.rs", script("BigGun") + "// impl Behaviour for Nothing {"),
            ("Assits/2 fast.rs", "pub fn help() {}".to_string()),
            ("Assits/mod.rs", String::new()),
        ];
        let list = list_of(&files.map(|(file, source)| (file.to_string(), source)));
        for line in [
            "#[path = \"Assits/Enemies/gun.rs\"]\nmod gun;\npub use gun::*;",
            "#[path = \"Assits/Player/gun.rs\"]\nmod gun_2;",
            "mod script_2_fast;",
            "mod script_mod;",
            "register::<gun::Gun>();\n    registry.register::<gun_2::BigGun>();\n}",
        ] {
            assert!(list.contains(line), "{line} in {list}");
        }
        assert!(!list.contains("Nothing"));
        assert!(list_of(&[]).contains("ComponentRegistry) {\n}\n"));
    }
}
