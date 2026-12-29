//! Finds the files that a game needs, so "Build Game" leaves out the rest.
//! It starts at the first scene and follows every file, scene and script that is named there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::lua_files::texts_of;
use super::script_files::structs_of;
use VOID::assets::{
    CSHARP_EXTENSION, LUA_EXTENSION, PREFAB_EXTENSION, PREFAB_FOLDER, RUST_EXTENSION,
    SCENE_EXTENSION, SCENE_FOLDER, SHADER_EXTENSION, material_files,
};
use VOID::model::{EXTENSIONS, Model, ModelTexture};
use VOID::shader::{ShaderManager, included_names};
use VOID::skybox::{SkyBox, sky_side};

const ASSETS: &str = "Assets";
const SHADERS: &str = "ShadersFiles";
/// Shaders include these files.
const SHADER_CODE: &str = "glsl";
/// Everything in this folder of the assets is always in the game.
const ALWAYS: &str = "assets/resources/";

/// Where the files of the project are.
pub(super) struct Sources {
    pub assets: PathBuf,
    pub shaders: PathBuf,
}

/// The path in the game, such as `Assets/metal.jpg`, and the file on this computer.
type File = (String, PathBuf);

pub(super) struct GameFiles {
    pub used: Vec<File>,
    /// The keys of the scripts in C# that the game uses. The game gets them compiled.
    pub csharp: Vec<String>,
    /// The game uses scripts in Rust.
    pub rust: bool,
    /// Files of the assets folder that nothing names.
    pub unused: Vec<String>,
}

impl GameFiles {
    /// `scene` is the first one, such as `Scenes/menu.scene`.
    pub fn find(scene: &str, sources: &Sources) -> Result<Self, String> {
        let mut search = Search::new(sources)?;
        search.add_engine_files();
        if !search.add_text(scene) {
            return Err(format!("the first scene {scene} is not in {ASSETS}"));
        }
        while let Some(key) = search.waiting.pop() {
            search.read(&key)?;
        }
        Ok(search.finish())
    }

    pub fn report(&self) {
        let size: u64 =
            self.used.iter().filter_map(|(_, path)| path.metadata().ok()).map(|f| f.len()).sum();
        let size = size as f64 / 1_000_000.0;
        report!(Info, "[Build] {} files are in the game ({size:.1} MB)", self.used.len());
        if !self.unused.is_empty() {
            let names = self.unused.join(", ");
            report!(Info, "[Build] {} files are not used: {names}", self.unused.len());
        }
    }
}

/// Windows does not see a difference between `A\b.PNG` and `a/B.png`.
fn key_of(name: &str) -> String {
    name.trim_start_matches("./").replace('\\', "/").to_lowercase()
}

struct Script {
    path: PathBuf,
    /// Its structs, and the name of the file.
    names: Vec<String>,
    used: bool,
}

struct Search {
    root: PathBuf,
    /// By key.
    files: BTreeMap<String, File>,
    used: BTreeSet<String>,
    /// Used files that can name other files.
    waiting: Vec<String>,
    scripts: Vec<Script>,
}

impl Search {
    fn new(sources: &Sources) -> Result<Self, String> {
        let mut files = BTreeMap::new();
        for (folder, name) in [(&sources.assets, ASSETS), (&sources.shaders, SHADERS)] {
            list_files(folder, name, &mut files)
                .map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        // the game gets the scripts in Rust compiled, not as files
        let is_rust = format!(".{RUST_EXTENSION}");
        let rust = files.extract_if(.., |key, _| key.ends_with(&is_rust));
        let scripts = rust.map(|(_, (_, path))| {
            let mut names = structs_of(&path);
            names.push(path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            Script { path, names, used: false }
        });
        let scripts = scripts.collect();
        let root = std::fs::canonicalize(&sources.assets).map_err(|e| e.to_string())?;
        Ok(Self { root, files, used: BTreeSet::new(), waiting: Vec::new(), scripts })
    }

    fn add_engine_files(&mut self) {
        for name in ShaderManager::files().chain(SkyBox::files()) {
            self.add(&key_of(name));
        }
        self.add_sky(SkyBox::DEFAULT);
        let always: Vec<_> =
            self.files.keys().filter(|key| key.starts_with(ALWAYS)).cloned().collect();
        for key in always {
            self.add(&key);
        }
    }

    fn add(&mut self, key: &str) -> bool {
        if !self.files.contains_key(key) {
            return false;
        }
        if self.used.insert(key.to_string()) {
            self.waiting.push(key.to_string());
        }
        true
    }

    /// `text` can be the name of a file. False when there is none.
    fn add_text(&mut self, text: &str) -> bool {
        let key = key_of(text);
        if self.add(&key) || self.add(&key_of(&format!("{ASSETS}/{key}"))) {
            return true;
        }
        // a picture inside a model, `car.fbx#paint.png`
        key.split_once('#').is_some_and(|(model, _)| self.add_text(model))
    }

    /// `Skies/Night` is a folder with the pictures of a sky.
    fn add_sky(&mut self, folder: &str) -> bool {
        let folder = key_of(&format!("{ASSETS}/{}/", folder.trim_end_matches('/')));
        let sides = self.files.keys().filter(|key| {
            let name = key.strip_prefix(&folder);
            name.is_some_and(|name| !name.contains('/') && sky_side(name).is_some())
        });
        let sides: Vec<_> = sides.cloned().collect();
        sides.iter().fold(false, |found, key| self.add(key) | found)
    }

    /// `level2` is the same as `Scenes/level2.scene`.
    fn add_scene(&mut self, name: &str) -> bool {
        self.add(&key_of(&format!("{ASSETS}/{SCENE_FOLDER}/{name}.{SCENE_EXTENSION}")))
    }

    /// `Enemy` is the same as `Prefabs/Enemy.prefab`.
    fn add_prefab(&mut self, name: &str) -> bool {
        self.add(&key_of(&format!("{ASSETS}/{PREFAB_FOLDER}/{name}.{PREFAB_EXTENSION}")))
    }

    /// `Bullet` in `object:add("Bullet")` is the script `Scripts/Bullet.lua`, and in
    /// `AddComponent<Bullet>()` it is `Scripts/Bullet.cs`.
    fn add_file_script(&mut self, name: &str, extension: &str) {
        let file = format!("/{}.{extension}", key_of(name));
        let found: Vec<_> = self.files.keys().filter(|key| key.ends_with(&file)).cloned().collect();
        for key in found {
            self.add(&key);
        }
    }

    /// The text of a script can also be a folder, or have holes: `Scenes/level{number}.scene`.
    fn add_code_text(&mut self, text: &str) {
        if self.add_text(text) | self.add_scene(text) | self.add_prefab(text) | self.add_sky(text) {
            return;
        }
        let key = key_of(text);
        let has_holes = key.contains('{');
        if !(has_holes || key.contains('/')) || !key.contains(char::is_alphanumeric) {
            return;
        }
        let pieces = pieces_of(&key);
        if !pieces.iter().any(|piece| piece.contains(char::is_alphanumeric)) {
            return;
        }
        let scene = key_of(&format!("{ASSETS}/{SCENE_FOLDER}/{key}.{SCENE_EXTENSION}"));
        let in_assets = key_of(&format!("{ASSETS}/{key}"));
        let prefab = key_of(&format!("{ASSETS}/{PREFAB_FOLDER}/{key}.{PREFAB_EXTENSION}"));
        let mut patterns =
            vec![pieces_of(&scene), pieces_of(&prefab), pieces_of(&in_assets), pieces];
        if !has_holes {
            let folder = format!("{}/", key.trim_end_matches('/'));
            let in_assets = key_of(&format!("{ASSETS}/{folder}"));
            patterns = vec![vec![folder, String::new()], vec![in_assets, String::new()]];
        }
        let found: Vec<_> = self
            .files
            .keys()
            .filter(|key| patterns.iter().any(|pattern| fits(key, pattern)))
            .cloned()
            .collect();
        for key in found {
            self.add(&key);
        }
    }

    fn read(&mut self, key: &str) -> Result<(), String> {
        let path = self.files[key].1.clone();
        let extension = key.rsplit('.').next().unwrap_or_default();
        if extension == SCENE_EXTENSION || extension == PREFAB_EXTENSION {
            let failed = |e: String| format!("{}: {e}", path.display());
            let text = std::fs::read(&path).map_err(|e| failed(e.to_string()))?;
            let scene: Value = serde_json::from_slice(&text).map_err(|e| failed(e.to_string()))?;
            self.read_scene("", &scene);
        } else if EXTENSIONS.contains(&extension) {
            self.read_model(&path)?;
        } else if extension == SHADER_EXTENSION || extension == SHADER_CODE {
            for name in included_names(&std::fs::read_to_string(&path).unwrap_or_default()) {
                if !self.add_text(&name) {
                    report!(Warning, "[Build] {key} includes {name}, which is missing");
                }
            }
        } else if extension == LUA_EXTENSION {
            for text in texts_of(&std::fs::read_to_string(&path).unwrap_or_default()) {
                self.add_code_text(&text);
                self.add_file_script(&text, LUA_EXTENSION);
            }
        } else if extension == CSHARP_EXTENSION {
            let code = Code::read(&std::fs::read_to_string(&path).unwrap_or_default());
            for text in &code.texts {
                self.add_code_text(text);
            }
            for word in &code.words {
                self.add_file_script(word, CSHARP_EXTENSION);
            }
        }
        Ok(())
    }

    /// `name` is the field that has this value.
    fn read_scene(&mut self, name: &str, value: &Value) {
        match value {
            Value::Object(fields) => {
                for (name, value) in fields {
                    self.read_scene(name, value);
                }
            }
            Value::Array(values) => {
                for value in values {
                    if name == "scripts"
                        && let Some(script) = value["name"].as_str()
                    {
                        self.add_script(script);
                    }
                    self.read_scene(name, value);
                }
            }
            Value::String(text) => {
                // `Text` is a field of a script, it can be the scene that the script opens
                let is_scene = matches!(name, "LoadScene" | "Text") && self.add_scene(text);
                let is_prefab = name == "Text" && self.add_prefab(text);
                let is_sky = name == "sky" && self.add_sky(text);
                if is_scene || is_prefab || is_sky || self.add_text(text) {
                    return;
                }
                if name == "LoadScene" {
                    report!(Warning, "[Build] a button opens the scene {text}, but it is missing");
                } else if Path::new(text).is_absolute() && Path::new(text).is_file() {
                    report!(Warning, "[Build] {text} is not in {ASSETS}, so the game has it not");
                }
            }
            _ => {}
        }
    }

    /// The model looks for its pictures itself.
    fn read_model(&mut self, path: &Path) -> Result<(), String> {
        let model = Model::load(path).map_err(|e| e.to_string())?;
        let mut files = material_files(path);
        for texture in model.materials.iter().flat_map(|material| material.textures()) {
            if let ModelTexture::File(texture) = texture {
                files.push(texture.clone());
            }
        }
        for file in files {
            let Ok(file) = std::fs::canonicalize(file) else { continue };
            if let Ok(inside) = file.strip_prefix(&self.root) {
                self.add_text(&inside.to_string_lossy());
            }
        }
        Ok(())
    }

    /// Reads the script with this name, and the other scripts that it uses.
    fn add_script(&mut self, name: &str) {
        let script = self
            .scripts
            .iter_mut()
            .find(|script| !script.used && script.names.iter().any(|other| other == name));
        let Some(script) = script else { return };
        script.used = true;
        let code = Code::read(&std::fs::read_to_string(&script.path).unwrap_or_default());
        for text in &code.texts {
            self.add_code_text(text);
        }
        for word in &code.words {
            self.add_script(word);
        }
    }

    fn finish(self) -> GameFiles {
        let (mut used, mut csharp, mut unused) = (Vec::new(), Vec::new(), Vec::new());
        for (key, file) in self.files {
            let name = file.0.strip_prefix(&format!("{ASSETS}/")).map(str::to_string);
            match (self.used.contains(&key), name) {
                (true, Some(name)) if key.ends_with(&format!(".{CSHARP_EXTENSION}")) => {
                    csharp.push(name);
                }
                (true, _) => used.push(file),
                (false, name) => unused.extend(name),
            }
        }
        let rust = self.scripts.iter().any(|script| script.used);
        GameFiles { used, csharp, rust, unused }
    }
}

fn list_files(
    folder: &Path,
    name: &str,
    files: &mut BTreeMap<String, File>,
) -> std::io::Result<()> {
    for file in std::fs::read_dir(folder)? {
        let file = file?;
        let name = format!("{name}/{}", file.file_name().to_string_lossy());
        if file.file_type()?.is_dir() {
            list_files(&file.path(), &name, files)?;
        } else {
            files.insert(key_of(&name), (name, file.path()));
        }
    }
    Ok(())
}

/// The parts of a text around its holes: `a{x}b{}` is `a`, `b` and an empty one.
fn pieces_of(text: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mut in_hole = false;
    for character in text.chars() {
        match character {
            '{' => in_hole = true,
            '}' if in_hole => {
                in_hole = false;
                pieces.push(String::new());
            }
            _ if in_hole => {}
            _ => pieces.last_mut().unwrap().push(character),
        }
    }
    pieces
}

/// Anything can be between the pieces.
fn fits(text: &str, pieces: &[String]) -> bool {
    let [first, middle @ .., last] = pieces else { return pieces.iter().any(|p| p == text) };
    let Some(mut rest) = text.strip_prefix(first.as_str()) else { return false };
    for piece in middle {
        let Some(place) = rest.find(piece.as_str()) else { return false };
        rest = &rest[place + piece.len()..];
    }
    rest.ends_with(last.as_str())
}

/// The words and the texts of a file in Rust or C#, without its comments.
#[derive(Default)]
struct Code {
    words: BTreeSet<String>,
    texts: Vec<String>,
}

impl Code {
    fn read(source: &str) -> Self {
        let mut code = Self::default();
        let mut rest = source;
        while let Some(first) = rest.chars().next() {
            if rest.starts_with("//") {
                rest = rest.find('\n').map_or("", |end| &rest[end..]);
            } else if rest.starts_with("/*") {
                rest = after_comment(rest);
            } else if first == '"' {
                let (text, after) = read_text(&rest[1..]);
                code.texts.push(text);
                rest = after;
            } else if first == '\'' {
                rest = after_quote(rest);
            } else if first.is_alphanumeric() || first == '_' {
                let is_part = |c: char| c.is_alphanumeric() || c == '_';
                let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
                let (word, after) = rest.split_at(end);
                rest = after;
                if matches!(word, "r" | "br" | "cr")
                    && let Some((text, after)) = read_raw_text(after)
                {
                    code.texts.push(text.to_string());
                    rest = after;
                } else {
                    code.words.insert(word.to_string());
                }
            } else {
                rest = &rest[first.len_utf8()..];
            }
        }
        code
    }
}

/// A comment can have other comments inside.
fn after_comment(mut rest: &str) -> &str {
    let mut depth = 0;
    loop {
        if let Some(after) = rest.strip_prefix("/*") {
            depth += 1;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("*/") {
            depth -= 1;
            rest = after;
            if depth == 0 {
                return rest;
            }
        } else {
            let mut characters = rest.chars();
            if characters.next().is_none() {
                return "";
            }
            rest = characters.as_str();
        }
    }
}

/// `rest` starts after the first quote.
fn read_text(rest: &str) -> (String, &str) {
    let mut text = String::new();
    let mut characters = rest.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => break,
            '\\' => text.extend(characters.next()),
            _ => text.push(character),
        }
    }
    (text, characters.as_str())
}

/// `rest` starts after the `r`. None when it is a normal word, such as a variable `r`.
fn read_raw_text(rest: &str) -> Option<(&str, &str)> {
    let start = rest.trim_start_matches('#');
    let end = format!("\"{}", &rest[..rest.len() - start.len()]);
    start.strip_prefix('"')?.split_once(end.as_str())
}

/// A letter such as `'"'`, or a lifetime such as `'a`.
fn after_quote(rest: &str) -> &str {
    let mut characters = rest[1..].chars();
    match characters.next() {
        Some('\\') => {
            characters.next();
            characters.as_str().split_once('\'').map_or("", |(_, after)| after)
        }
        Some(_) => match characters.as_str().strip_prefix('\'') {
            Some(after) => after,
            None => &rest[1..],
        },
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    #[test]
    fn a_game_has_only_the_files_it_names() {
        let root = std::env::temp_dir().join(format!("opengl-files-{}", std::process::id()));
        let engine: Vec<_> = ShaderManager::files().chain(SkyBox::files()).collect();
        for name in &engine {
            write(&root, &[(name, "")]);
        }
        let menu = r#"{"sky": "Skies/Night/", "objects": [
            {"button": {"LoadScene": "Scenes/one.scene"}, "texture": "Textures/Sky.PNG"},
            {"lua": [{"name": "Scripts/Door.lua", "active": true, "fields": {}},
                {"name": "Scripts/Hero.cs", "active": true, "fields": {}}]},
            {"scripts": [{"name": "Gun", "fields": {"next": {"Text": "two"}}}]}]}"#;
        let gun = r##"// "Textures/comment.png"
pub struct Gun<'a> { quote: char }
fn shoot() { let c = '"'; Bullet::new(); load("Assets/Textures/gun.png"); r#"a"b"#;
format!("Textures/hit{number}.png"); format!("{}"); find("Models"); }"##;
        write(
            &root,
            &[
                ("Assets/Scenes/menu.scene", menu),
                ("Assets/Scenes/one.scene", r#"{"shader": "Shaders/Glass.shader"}"#),
                ("Assets/Scenes/two.scene", r#"{"objects": []}"#),
                ("Assets/Scenes/three.scene", "{}"),
                ("Assets/Scenes/part7.scene", "{}"),
                (
                    "Assets/Scripts/Door.lua",
                    "scene.load('part' .. n) object:add('Key') scene.spawn('Car') scene.set_sky('Day')",
                ),
                ("Assets/Skies/Night/Right.png", ""),
                ("Assets/Skies/Night/layout.png", ""),
                ("Assets/Day/px.png", ""),
                (
                    "Assets/Prefabs/Car.prefab",
                    r#"{"objects": [{"prefab": "Prefabs/Wheel.prefab"}]}"#,
                ),
                ("Assets/Prefabs/Wheel.prefab", r#"{"map": "Textures/wheel.png"}"#),
                ("Assets/Prefabs/Boat.prefab", "{}"),
                ("Assets/Textures/wheel.png", ""),
                ("Assets/Scripts/Key.lua", "icon = 'Textures/key.png'"),
                ("Assets/Scripts/Unused.lua", "icon = 'Textures/other.png'"),
                (
                    "Assets/Scripts/Hero.cs",
                    "class Hero : Behaviour { void Start() { // \"Textures/comment.png\"\n\
                     Scene.Load($\"cave{n}\"); a.AddComponent<Sword>(); } }",
                ),
                ("Assets/Scripts/Sword.cs", "class Sword { string a = \"Textures/sword.png\"; }"),
                ("Assets/Scripts/Shield.cs", "class Shield { }"),
                ("Assets/Scenes/cave1.scene", "{}"),
                ("Assets/Textures/sword.png", ""),
                ("Assets/Textures/key.png", ""),
                ("Assets/Shaders/Glass.shader", "#include \"Shaders/Light.glsl\"\n#vertex"),
                ("Assets/Shaders/Light.glsl", "  #include \"Shaders/Sun.glsl\""),
                ("Assets/Shaders/Sun.glsl", ""),
                ("Assets/Shaders/Moon.glsl", ""),
                ("Assets/Shaders/Old.shader", ""),
                ("Assets/Textures/sky.png", ""),
                ("Assets/Textures/gun.png", ""),
                ("Assets/Textures/hit1.png", ""),
                ("Assets/Textures/hit2.png", ""),
                ("Assets/Textures/bullet.png", ""),
                ("Assets/Textures/comment.png", ""),
                ("Assets/Textures/other.png", ""),
                ("Assets/Models/big.fbx", ""),
                ("Assets/Sounds/a.wav", ""),
                ("Assets/Resources/always.txt", ""),
                ("ShadersFiles/OldShader", ""),
                ("Assets/Player/Guns/gun.rs", gun),
                (
                    "Assets/Scripts/bullet.rs",
                    "pub struct Bullet;\nconst A: &str = \"textures\\\\bullet.png\";",
                ),
                (
                    "Assets/Scripts/unused.rs",
                    "pub struct Unused;\nconst A: &str = \"Textures/other.png\";",
                ),
                ("Assets/Scripts/sounds.rs", "pub struct Sounds;\nconst A: &str = \"Sounds/\";"),
            ],
        );
        let sources = Sources { assets: root.join("Assets"), shaders: root.join("ShadersFiles") };
        let find = |scene: &str| GameFiles::find(scene, &sources);

        let files = find("Scenes/menu.scene").unwrap();
        let mut unused = files.unused.clone();
        unused.sort();
        assert_eq!(
            unused,
            [
                "Models/big.fbx",
                "Prefabs/Boat.prefab",
                "Scenes/three.scene",
                "Scripts/Shield.cs",
                "Scripts/Unused.lua",
                "Shaders/Moon.glsl",
                "Shaders/Old.shader",
                "Skies/Night/layout.png",
                "Sounds/a.wav",
                "Textures/comment.png",
                "Textures/other.png"
            ]
        );
        // the engine, 5 scenes, 2 prefabs, 2 Lua scripts, a shader with 2 files, 8 pictures, 2
        // of the skies and one that is always there
        assert_eq!(files.used.len(), engine.len() + 5 + 2 + 2 + 3 + 8 + 2 + 1);
        assert!(files.rust);
        assert_eq!(files.csharp, ["Scripts/Hero.cs", "Scripts/Sword.cs"]);
        assert!(!files.used.iter().any(|(name, _)| name == "ShadersFiles/OldShader"));

        // a folder
        let scene = r#"{"objects": [{"scripts": [{"name": "Sounds"}]}]}"#;
        write(&root, &[("Assets/Scenes/three.scene", scene)]);
        let files = find("Scenes/three.scene").unwrap();
        assert!(files.used.iter().any(|(name, _)| name == "Assets/Sounds/a.wav"));
        assert!(find("Scenes/four.scene").is_err());

        // a model brings its material file and its picture
        write(
            &root,
            &[
                ("Assets/Scenes/three.scene", r#"{"mesh": {"path": "Models/box/box.obj"}}"#),
                (
                    "Assets/Models/box/box.obj",
                    "mtllib box.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl a\nf 1 2 3\n",
                ),
                ("Assets/Models/box/box.mtl", "newmtl a\nmap_Kd wood.png\n"),
                ("Assets/Models/box/wood.png", ""),
                ("Assets/Models/box/notes.txt", ""),
            ],
        );
        let files = find("Scenes/three.scene").unwrap();
        let has = |name: &str| files.used.iter().any(|(used, _)| used.ends_with(name));
        assert!(has("box.obj") && has("box.mtl") && has("wood.png") && !has("notes.txt"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
