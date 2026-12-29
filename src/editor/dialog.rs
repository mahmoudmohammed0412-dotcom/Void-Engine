use imgui::{Key, Ui, WindowFlags};

use super::asset_files::{folder_of, name_in};
use super::lua_files::is_taken;
use super::project::source_folder;
use super::script_files::{script_file, script_name};
use super::style::px;
use super::{motion, widgets};
use VOID::assets::{
    AssetLibrary, CSHARP_EXTENSION, LUA_EXTENSION, SCENE_EXTENSION, SCENE_FOLDER, SHADER_EXTENSION,
};
use VOID::game::GameConfig;
use VOID::imgui::{text_box, visual};

const BAD_NAME: &str = "This can not be the name of a file.";
/// The files that a question names. More are only counted.
const SHOWN_USERS: usize = 6;

/// What waits for an answer about unsaved work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Next {
    NewScene,
    NewScene2d,
    OpenScene(String),
    /// Ask how to build the game.
    Build,
    /// The start window, for another project.
    Projects,
    Exit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Language {
    #[default]
    Lua,
    CSharp,
    Rust,
}

impl Language {
    const ALL: [Self; 3] = [Self::Lua, Self::CSharp, Self::Rust];

    /// The key of the script `name` in this folder.
    pub fn file(self, folder: &str, name: &str) -> String {
        match self {
            Self::Lua => format!("{folder}{name}.{LUA_EXTENSION}"),
            Self::CSharp => format!("{folder}{name}.{CSHARP_EXTENSION}"),
            Self::Rust => format!("{folder}{}", script_file(name)),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Lua => "Lua: easy, works as soon as you save",
            Self::CSharp => "C#: like Unity, compiles in about two seconds",
            Self::Rust => "Rust: fastest, compiles for a moment",
        }
    }
}

pub(super) enum Dialog {
    SaveAs {
        name: String,
        next: Option<Next>,
    },
    Unsaved(Next),
    NewShader {
        name: String,
        folder: String,
    },
    NewScript {
        name: String,
        language: Language,
        /// Empty or ending with a slash.
        folder: String,
    },
    NewFolder {
        name: String,
        folder: String,
    },
    Rename {
        /// The key of the file. A folder ends with a slash.
        key: String,
        /// Without the extension.
        name: String,
    },
    Delete {
        key: String,
        /// The files that name it.
        users: Vec<String>,
    },
    /// The scenes that the game can start with.
    Build {
        config: GameConfig,
        scenes: Vec<String>,
    },
}

pub(super) enum Answer {
    /// Still open.
    Waiting,
    Cancel,
    /// The key of the file.
    SaveAs(String, Option<Next>),
    SaveThen(Next),
    Discard(Next),
    /// The key of the file.
    NewShader(String),
    /// The name of the script and the key of its file.
    NewScript(String, Language, String),
    /// The key of the folder.
    NewFolder(String),
    /// The old and the new key.
    Rename(String, String),
    Delete(String),
    Build(GameConfig),
}

/// The name must be usable as a file name.
pub(super) fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c))
}

/// What to show for a folder: `Assets/Scripts`.
fn place_of(folder: &str) -> String {
    format!("Assets/{folder}").trim_end_matches('/').to_string()
}

/// The new key after `name` was typed, or why it can not be used.
fn renamed(assets: &AssetLibrary, key: &str, name: &str) -> Result<String, &'static str> {
    let folder = folder_of(key);
    if key.ends_with('/') {
        let new = format!("{folder}{name}/");
        let is_free = new.eq_ignore_ascii_case(key) || !assets.path_of(&new).exists();
        return match (is_file_name(name), is_free) {
            (false, _) => Err(BAD_NAME),
            (_, false) => Err("This name is already used."),
            _ => Ok(new),
        };
    }
    let (stem, extension) = name_in(key).rsplit_once('.').unwrap_or((name_in(key), ""));
    let new = format!("{folder}{name}.{extension}");
    if !is_file_name(name) {
        return Err(BAD_NAME);
    }
    if !new.eq_ignore_ascii_case(key) && assets.path_of(&new).exists() {
        return Err("This name is already used.");
    }
    // the name of the file is also the name of the script
    if [LUA_EXTENSION, CSHARP_EXTENSION].contains(&extension) && stem != name {
        if script_name(name).as_deref() != Some(name) {
            return Err("Use English letters and numbers, such as EnemyMove.");
        }
        if !stem.eq_ignore_ascii_case(name) && is_taken(assets, name) {
            return Err("A script with this name exists.");
        }
    }
    Ok(new)
}

/// A text box and two buttons. Some(true) is the first button or Enter.
fn draw_name(
    ui: &Ui,
    name: &mut String,
    focus: bool,
    note: &str,
    label: &str,
    valid: bool,
) -> Option<bool> {
    if focus {
        ui.set_keyboard_focus_here();
    }
    ui.set_next_item_width(px(300.0));
    let enter = text_box(ui, name, |ui, name| {
        ui.input_text("##name", name).enter_returns_true(true).build()
    });
    ui.text_disabled(note);
    let disabled = ui.begin_disabled(!valid);
    let ok = ui.button_with_size(label, [px(120.0), 0.0]);
    disabled.end();
    ui.same_line();
    if ui.button_with_size("Cancel", [px(120.0), 0.0]) {
        return Some(false);
    }
    // Enter alone must not replace a file
    (valid && (ok || (enter && label != "Replace"))).then_some(true)
}

fn draw_build(ui: &Ui, config: &mut GameConfig, scenes: &[String]) -> Option<bool> {
    // the widgets fill the line, so the window needs a width
    ui.dummy([px(420.0), 0.0]);
    widgets::label(ui, "Name");
    text_box(ui, &mut config.name, |ui, name| ui.input_text("##name", name).build());
    let options: Vec<_> = scenes.iter().map(String::as_str).collect();
    if let Some(index) = widgets::combo(ui, "First Scene", &config.scene, &options) {
        config.scene = scenes[index].clone();
    }
    widgets::checkbox(ui, "Fullscreen", &mut config.fullscreen);
    if !config.fullscreen {
        widgets::count(ui, "Width", &mut config.width, 320, 7680);
        widgets::count(ui, "Height", &mut config.height, 200, 4320);
    }
    widgets::checkbox(ui, "Lock Mouse", &mut config.lock_mouse);
    if ui.is_item_hovered() {
        ui.tooltip_text("The mouse is still free while a button is on the screen");
    }
    ui.dummy([0.0, 4.0]);
    // the app has a ready program, only the project compiles one
    ui.text_disabled(if source_folder().is_some() {
        "The first build takes a few minutes. You can go on working."
    } else {
        "You can go on working while it builds."
    });
    let valid = is_file_name(config.name.trim()) && scenes.contains(&config.scene);
    let disabled = ui.begin_disabled(!valid);
    let ok = ui.button_with_size("Build", [px(120.0), 0.0]);
    disabled.end();
    ui.same_line();
    if ui.button_with_size("Cancel", [px(120.0), 0.0]) { Some(false) } else { ok.then_some(true) }
}

impl Dialog {
    pub fn draw(&mut self, ui: &Ui, assets: &AssetLibrary) -> Answer {
        let exists = |key: &str| assets.path_of(key).exists();
        let title = match self {
            Self::SaveAs { .. } => "Save Scene As",
            Self::Unsaved(_) => "Unsaved changes",
            Self::NewShader { .. } => "New Shader",
            Self::NewScript { .. } => "New Script",
            Self::NewFolder { .. } => "New Folder",
            Self::Rename { .. } => "Rename",
            Self::Delete { .. } => "Delete",
            Self::Build { .. } => "Build Game",
        };
        let opened_now = unsafe {
            let id = std::ffi::CString::new(title).unwrap_or_default();
            !imgui::sys::igIsPopupOpen_Str(id.as_ptr(), 0)
        };
        if opened_now {
            ui.open_popup(title);
        }
        let _fade = motion::popup(ui, title);
        let popup = ui.modal_popup_config(title).flags(WindowFlags::ALWAYS_AUTO_RESIZE);
        let style = widgets::dialog_style(ui);
        let popup = popup.begin_popup();
        drop(style);
        let Some(_popup) = popup else { return Answer::Waiting };
        let answer = match self {
            Self::SaveAs { name, next } => {
                let key = format!("{SCENE_FOLDER}/{}.{SCENE_EXTENSION}", name.trim());
                let valid = is_file_name(name.trim());
                let replaces = valid && exists(&key);
                let (note, label) = if replaces {
                    ("A scene with this name exists.", "Replace")
                } else {
                    ("Saved in Assets/Scenes", "Save")
                };
                match draw_name(ui, name, opened_now, note, label, valid) {
                    Some(true) => Answer::SaveAs(key, next.clone()),
                    Some(false) => Answer::Cancel,
                    None => Answer::Waiting,
                }
            }
            Self::NewShader { name, folder } => {
                let key = format!("{folder}{}.{SHADER_EXTENSION}", name.trim());
                let taken = exists(&key);
                let valid = is_file_name(name.trim()) && !taken;
                let place = format!("Saved in {}", place_of(folder));
                let note = if taken { "A shader with this name exists." } else { &place };
                match draw_name(ui, name, opened_now, note, "Create", valid) {
                    Some(true) => Answer::NewShader(key),
                    Some(false) => Answer::Cancel,
                    None => Answer::Waiting,
                }
            }
            Self::NewScript { name, language, folder } => {
                for other in Language::ALL {
                    if ui.radio_button_bool(other.label(), *language == other) {
                        *language = other;
                    }
                }
                ui.dummy([0.0, 4.0]);
                let script = script_name(name.trim());
                let taken = script.as_deref().is_some_and(|name| is_taken(assets, name));
                let key = script.as_deref().map(|name| language.file(folder, name));
                let key = key.unwrap_or_default();
                let taken = taken || (script.is_some() && exists(&key));
                let place = format!("Saved in Assets/{key}");
                let note = match (&script, taken) {
                    (None, _) => "Use English letters and numbers, such as EnemyMove.",
                    (_, true) => "A script with this name exists.",
                    _ => &place,
                };
                let valid = script.is_some() && !taken;
                match (draw_name(ui, name, opened_now, note, "Create", valid), script) {
                    (Some(true), Some(script)) => Answer::NewScript(script, *language, key),
                    (Some(false), _) => Answer::Cancel,
                    _ => Answer::Waiting,
                }
            }
            Self::NewFolder { name, folder } => {
                let key = format!("{folder}{}/", name.trim());
                let taken = exists(&key);
                let valid = is_file_name(name.trim()) && !taken;
                let place = format!("Made in {}", place_of(folder));
                let note = if taken { "This name is already used." } else { &place };
                match draw_name(ui, name, opened_now, note, "Create", valid) {
                    Some(true) => Answer::NewFolder(key),
                    Some(false) => Answer::Cancel,
                    None => Answer::Waiting,
                }
            }
            Self::Rename { key, name } => {
                let new = renamed(assets, key, name.trim());
                let note = match &new {
                    Ok(_) if key.ends_with(".cs") => "Its class gets the same name.",
                    Ok(_) => "Scenes that use it change too.",
                    Err(reason) => reason,
                };
                match (draw_name(ui, name, opened_now, note, "Rename", new.is_ok()), new) {
                    (Some(true), Ok(new)) => Answer::Rename(key.clone(), new),
                    (Some(false), _) => Answer::Cancel,
                    _ => Answer::Waiting,
                }
            }
            Self::Delete { key, users } => {
                let kind = if key.ends_with('/') { " and everything in it" } else { "" };
                ui.text(format!("Delete {}{kind}?", visual(name_in(key))));
                ui.text_disabled("It goes to the Recycle Bin of Windows.");
                if !users.is_empty() {
                    ui.dummy([0.0, 4.0]);
                    ui.text("These files still use it:");
                    for user in users.iter().take(SHOWN_USERS) {
                        ui.bullet_text(visual(user));
                    }
                    if users.len() > SHOWN_USERS {
                        ui.text_disabled(format!("and {} more", users.len() - SHOWN_USERS));
                    }
                }
                ui.dummy([0.0, 6.0]);
                if ui.button_with_size("Delete", [px(120.0), 0.0]) {
                    return close(ui, Answer::Delete(key.clone()));
                }
                ui.same_line();
                if ui.button_with_size("Cancel", [px(120.0), 0.0]) {
                    Answer::Cancel
                } else {
                    Answer::Waiting
                }
            }
            Self::Build { config, scenes } => match draw_build(ui, config, scenes) {
                Some(true) => {
                    config.name = config.name.trim().to_string();
                    Answer::Build(config.clone())
                }
                Some(false) => Answer::Cancel,
                None => Answer::Waiting,
            },
            Self::Unsaved(next) => {
                ui.text("This scene has changes that are not saved.");
                ui.dummy([0.0, 6.0]);
                let size = [110.0, 0.0];
                if ui.button_with_size("Save", size) {
                    return close(ui, Answer::SaveThen(next.clone()));
                }
                ui.same_line();
                if ui.button_with_size("Don't Save", size) {
                    return close(ui, Answer::Discard(next.clone()));
                }
                ui.same_line();
                if ui.button_with_size("Cancel", size) { Answer::Cancel } else { Answer::Waiting }
            }
        };
        let escape = !opened_now && ui.is_key_pressed(Key::Escape);
        match answer {
            Answer::Waiting if escape => close(ui, Answer::Cancel),
            Answer::Waiting => answer,
            _ => close(ui, answer),
        }
    }
}

fn close(ui: &Ui, answer: Answer) -> Answer {
    ui.close_current_popup();
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_file_names() {
        assert!(is_file_name("My level 2"));
        for name in ["", "a/b", "..", "..\\x", "a:b", "what?", "end."] {
            assert!(!is_file_name(name), "{name}");
        }
    }
}
