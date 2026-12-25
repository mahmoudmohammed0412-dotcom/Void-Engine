use mlua::Error;

use crate::component::ScriptPanic;
use crate::log::Place;
use crate::scripting::script_name;

/// The path of a script file from the project folder, as Lua and the Console show it.
pub(super) fn chunk_name(file: &str) -> String {
    format!("Assits/{file}")
}

/// `Assits/Scripts/Player.lua:12: text` is the file, the line and the text.
fn split_place(line: &str) -> Option<(&str, u32, &str)> {
    let end = line.find(".lua:")? + ".lua".len();
    let (number, text) = line[end + 1..].split_once(':')?;
    Some((&line[..end], number.parse().ok()?, text.trim_start()))
}

fn root_of(error: &Error) -> (&Error, String) {
    match error {
        Error::CallbackError { traceback, cause } => {
            let (root, inner) = root_of(cause);
            (root, format!("{inner}\n{traceback}"))
        }
        _ => (error, String::new()),
    }
}

/// What to show the user. `files` are the known scripts: Lua shortens long paths.
pub(super) fn describe<'a>(error: &Error, files: impl Iterator<Item = &'a String>) -> ScriptPanic {
    let (root, traceback) = root_of(error);
    let text = match root {
        Error::RuntimeError(text) | Error::SyntaxError { message: text, .. } => text.clone(),
        other => other.to_string(),
    };
    let (text, own_trace) = text.split_once("\nstack traceback:").unwrap_or((&text, ""));
    let in_text = split_place(text);
    let mut lines = traceback.lines().chain(own_trace.lines());
    let found = in_text.or_else(|| lines.find_map(|line| split_place(line.trim_start())));
    let place = found.map(|(file, line, _)| {
        let end = file.trim_start_matches("...");
        let full = files.map(|file| chunk_name(file)).find(|full| full.ends_with(end));
        Place { file: full.unwrap_or_else(|| file.to_string()), line, column: 1 }
    });
    let text = in_text.map_or(text, |(.., text)| text).trim_end().to_string();
    ScriptPanic { text, place }
}

/// `Player.lua` in a message.
pub(super) fn short_name(file: &str) -> String {
    format!("{}.lua", script_name(file))
}
