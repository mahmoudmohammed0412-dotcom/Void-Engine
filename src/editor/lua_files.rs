//! Makes new Lua scripts, and finds the texts in them.

use std::path::{Path, PathBuf};

use super::asset_files::create_file;
use super::script_files::find_script;
use VOID::assets::{AssetKind, AssetLibrary};
use VOID::scripting::script_name;

const TEMPLATE: &str = "\
-- The values up here show in the Inspector.
speed = 5

-- Runs once, before the first update.
function start()
end

-- Runs every frame. dt is the time since the last one, in seconds.
function update(dt)
end
";

/// True when a script has this name, in any language. `get(\"Player\")` must find one.
pub(super) fn is_taken(assets: &AssetLibrary, name: &str) -> bool {
    let kinds = [AssetKind::LuaScript, AssetKind::CSharpScript];
    let mut files = kinds.into_iter().flat_map(|kind| assets.files_of(kind));
    files.any(|file| script_name(&file).eq_ignore_ascii_case(name))
        || find_script(assets, name).is_some()
}

pub(super) fn create_lua(path: &Path) -> Result<PathBuf, String> {
    create_file(path, TEMPLATE)
}

#[derive(Debug, PartialEq)]
enum Token {
    Text(String),
    /// Two points: the texts on both sides belong together.
    Join,
    Other(char),
}

/// `[[`, `[=[`... Returns the end that belongs to it and the rest.
fn long_bracket(rest: &str) -> Option<(String, &str)> {
    let after = rest.strip_prefix('[')?;
    let inside = after.trim_start_matches('=');
    let signs = &after[..after.len() - inside.len()];
    Some((format!("]{signs}]"), inside.strip_prefix('[')?))
}

/// `rest` starts after the quote.
fn read_text(rest: &str, quote: char) -> (String, &str) {
    let mut text = String::new();
    let mut characters = rest.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => text.extend(characters.next()),
            _ if character == quote || character == '\n' => break,
            _ => text.push(character),
        }
    }
    (text, characters.as_str())
}

fn tokens_of(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        if let Some(comment) = rest.strip_prefix("--") {
            rest = match long_bracket(comment) {
                Some((end, inside)) => inside.split_once(end.as_str()).map_or("", |(_, r)| r),
                None => comment.find('\n').map_or("", |end| &comment[end..]),
            };
        } else if let Some((end, inside)) = long_bracket(rest) {
            let (text, after) = inside.split_once(end.as_str()).unwrap_or((inside, ""));
            tokens.push(Token::Text(text.to_string()));
            rest = after;
        } else if first == '"' || first == '\'' {
            let (text, after) = read_text(&rest[1..], first);
            tokens.push(Token::Text(text));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("..") {
            tokens.push(Token::Join);
            rest = after;
        } else {
            if !first.is_whitespace() {
                tokens.push(Token::Other(first));
            }
            rest = &rest[first.len_utf8()..];
        }
    }
    tokens
}

/// `%d` and `%s` of `string.format` become holes.
fn with_holes(text: &str) -> String {
    let mut result = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '%' {
            result.push(character);
            continue;
        }
        while characters.next_if(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).is_some() {}
        if characters.next().is_some_and(|c| c != '%') {
            result.push_str("{}");
        }
    }
    result
}

/// The texts of a Lua file. `"level" .. n .. ".scene"` is `level{}.scene`.
pub(super) fn texts_of(source: &str) -> Vec<String> {
    let mut texts = Vec::new();
    // the text that can go on, and if there is a hole at its end
    let mut open: Option<(String, bool)> = None;
    let mut after_join = false;
    for token in tokens_of(source) {
        match token {
            Token::Text(text) => {
                texts.push(with_holes(&text));
                open = match open.take() {
                    Some((start, _)) if after_join => Some((start + &with_holes(&text), true)),
                    old => {
                        texts.extend(old.filter(|(_, joined)| *joined).map(|(text, _)| text));
                        Some((with_holes(&text), false))
                    }
                };
                after_join = false;
            }
            Token::Join => {
                if open.is_none() {
                    open = Some(("{}".into(), true));
                }
                after_join = true;
            }
            Token::Other(character) => {
                if after_join && let Some((text, joined)) = &mut open {
                    text.push_str("{}");
                    *joined = true;
                    after_join = false;
                } else if matches!(character, ',' | ')' | '(' | '=' | ';' | '{' | '}') {
                    let done = open.take().filter(|(_, joined)| *joined);
                    texts.extend(done.map(|(text, _)| text));
                }
            }
        }
    }
    texts.extend(open.filter(|(_, joined)| *joined).map(|(text, _)| text));
    texts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_of_lua_code() {
        let code = r#"
            -- "comment.png"
            --[[ "long.png"
            ]]
            a = 'Textures/it\'s.png' b = "x" c = [[Textures/raw.png]] d = [=[a]]b]=]
            scene.load("level" .. n .. ".scene")
            scene.load(string.format("part%02d", n))
            t[i[1]] = "end"
        "#;
        let texts = texts_of(code);
        let wanted = [
            "Textures/it's.png",
            "x",
            "Textures/raw.png",
            "a]]b",
            "level{}.scene",
            "part{}",
            "end",
        ];
        for text in wanted {
            assert!(texts.iter().any(|other| other == text), "{text} in {texts:?}");
        }
        assert!(!texts.iter().any(|text| text.contains("comment") || text.contains("long")));
        assert_eq!(texts_of("load(\"level\" .. n)"), ["level", "level{}"]);
    }

    #[test]
    fn the_template_works() {
        let folder = std::env::temp_dir().join(format!("lua_template_{}", std::process::id()));
        let path = folder.join("New.lua");
        create_lua(&path).unwrap();
        assert!(create_lua(&path).is_err());
        let host = VOID::lua::LuaHost::new().unwrap();
        let files = [(path, "Scripts/New.lua".to_string())];
        let changed = VOID::scripting::ScriptHost::update_files(&host, &files);
        assert_eq!(changed, ["Scripts/New.lua"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
