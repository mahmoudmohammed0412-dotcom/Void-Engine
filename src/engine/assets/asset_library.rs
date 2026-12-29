use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use super::asset_path;
use crate::EngineError;
use crate::audio::SOUND_EXTENSIONS;
use crate::camera::CameraPictures;
use crate::model::{EXTENSIONS, Model, ModelTexture};
use crate::scripting::ScriptHost;
use crate::shader::{Shader, ShaderManager, included_files};
use crate::texture::{FilterMode, Texture, TextureSettings};

pub(crate) const FOLDER: &str = "Assets";
const MODEL_FOLDER: &str = "Models";
pub const SCENE_FOLDER: &str = "Scenes";
pub const SCENE_EXTENSION: &str = "scene";
pub const PREFAB_FOLDER: &str = "Prefabs";
pub const PREFAB_EXTENSION: &str = "prefab";
pub const SHADER_FOLDER: &str = "Shaders";
pub const SHADER_EXTENSION: &str = "shader";
pub const LUA_EXTENSION: &str = "lua";
pub const CSHARP_EXTENSION: &str = "cs";
pub const RUST_EXTENSION: &str = "rs";
/// Imported scripts go here.
pub const SCRIPT_FOLDER: &str = "Scripts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind {
    Texture,
    Sound,
    Model,
    Scene,
    /// An object with everything below it, to use it again.
    Prefab,
    Shader,
    /// In Rust. The editor compiles it, a game has the result.
    Script,
    /// A game reads it when it starts.
    LuaScript,
    /// The editor compiles it, a game has the result.
    CSharpScript,
}

impl AssetKind {
    pub(crate) fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_lowercase();
        match extension.as_str() {
            "png" | "jpg" | "jpeg" | "tga" | "bmp" => Some(Self::Texture),
            sound if SOUND_EXTENSIONS.contains(&sound) => Some(Self::Sound),
            SCENE_EXTENSION => Some(Self::Scene),
            PREFAB_EXTENSION => Some(Self::Prefab),
            SHADER_EXTENSION => Some(Self::Shader),
            LUA_EXTENSION => Some(Self::LuaScript),
            CSHARP_EXTENSION => Some(Self::CSharpScript),
            RUST_EXTENSION => Some(Self::Script),
            other => EXTENSIONS.contains(&other).then_some(Self::Model),
        }
    }

    pub fn is_script(self) -> bool {
        matches!(self, Self::Script | Self::LuaScript | Self::CSharpScript)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Texture => "Texture",
            Self::Sound => "Sound",
            Self::Model => "Model",
            Self::Scene => "Scene",
            Self::Prefab => "Prefab",
            Self::Shader => "Shader",
            Self::Script => "Rust Script",
            Self::LuaScript => "Lua Script",
            Self::CSharpScript => "C# Script",
        }
    }
}

/// When a shader and the files that it includes were changed.
struct ShaderTime {
    own: SystemTime,
    /// None is a file that is missing.
    included: Vec<(PathBuf, Option<SystemTime>)>,
}

fn changed_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|data| data.modified()).ok()
}

/// The new key of a file after the file or folder `from` moved to `to`, both without a slash
/// at the end. None when it did not move.
pub fn moved_key(key: &str, from: &str, to: &str) -> Option<String> {
    let rest = key.strip_prefix(from)?;
    // `car.fbx#paint.png` is inside car.fbx, but `Cars/` is not inside `Car`
    (rest.is_empty() || rest.starts_with(['/', '#'])).then(|| format!("{to}{rest}"))
}

/// The files of the `Assets` folder. A file is loaded the first time it is used.
/// Its key is the path inside the folder, and `car.fbx#paint.png` is a picture inside a model.
pub struct AssetLibrary {
    root: PathBuf,
    files: BTreeMap<String, AssetKind>,
    folders: BTreeSet<String>,
    textures: HashMap<String, Rc<Texture>>,
    texture_keys: HashMap<u32, String>,
    models: BTreeMap<String, Rc<Model>>,
    /// When each shader file was changed, the last time it was read.
    shader_times: HashMap<String, ShaderTime>,
    /// Used where a material has no texture.
    white: Rc<Texture>,
    cameras: CameraPictures,
}

impl Default for AssetLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl AssetLibrary {
    pub fn new() -> Self {
        let white = Texture::from_gray(&[255], 1, 1, FilterMode::Nearest);
        Self::in_folder(&asset_path(FOLDER), white)
    }

    /// The files of any folder, without a graphics card.
    #[cfg(test)]
    pub(crate) fn for_tests(root: &Path) -> Self {
        Self::in_folder(root, Texture::for_tests())
    }

    fn in_folder(root: &Path, white: Texture) -> Self {
        let mut library = Self {
            root: root.to_path_buf(),
            files: BTreeMap::new(),
            folders: BTreeSet::new(),
            textures: HashMap::new(),
            texture_keys: HashMap::new(),
            models: BTreeMap::new(),
            shader_times: HashMap::new(),
            white: Rc::new(white),
            cameras: CameraPictures::default(),
        };
        library.refresh();
        library
    }

    /// Takes its place while the scene runs and `Prefabs` has the real one.
    pub(crate) fn stand_in(&self) -> Self {
        Self {
            root: self.root.clone(),
            files: BTreeMap::new(),
            folders: BTreeSet::new(),
            textures: HashMap::new(),
            texture_keys: HashMap::new(),
            models: BTreeMap::new(),
            shader_times: HashMap::new(),
            white: self.white.clone(),
            cameras: self.cameras.clone(),
        }
    }

    /// `camera:Mirror` is a picture of this list. Call it before the first scene opens.
    pub fn share_camera_pictures(&mut self, cameras: &CameraPictures) {
        self.cameras = cameras.clone();
    }

    /// Looks for new files.
    pub fn refresh(&mut self) {
        self.files.clear();
        self.folders.clear();
        let mut folders = vec![self.root.clone()];
        while let Some(folder) = folders.pop() {
            let files = match std::fs::read_dir(&folder) {
                Ok(files) => files,
                Err(e) => {
                    report!(Error, "[Assets] can not read {}: {e}", folder.display());
                    continue;
                }
            };
            for file in files.flatten() {
                let path = file.path();
                if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                    self.folders.insert(format!("{}/", self.key_of(&path)));
                    folders.push(path);
                } else if let Some(kind) = AssetKind::of(&path) {
                    self.files.insert(self.key_of(&path), kind);
                }
            }
        }
    }

    /// All folders, each one ends with a slash.
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        self.folders.iter().map(String::as_str)
    }

    pub fn files(&self) -> impl Iterator<Item = (&str, AssetKind)> {
        self.files.iter().map(|(key, kind)| (key.as_str(), *kind))
    }

    pub fn files_of(&self, kind: AssetKind) -> Vec<String> {
        self.files().filter(|(_, other)| *other == kind).map(|(key, _)| key.to_string()).collect()
    }

    pub fn path_of(&self, key: &str) -> PathBuf {
        self.root.join(key)
    }

    /// A file outside the folder keeps its full path.
    fn key_of(&self, path: &Path) -> String {
        if let Ok(inside) = path.strip_prefix(&self.root) {
            return inside.to_string_lossy().replace('\\', "/");
        }
        // the same file can be written in several ways, such as `a/../b`
        let full = |path: &Path| std::fs::canonicalize(path).ok();
        if let (Some(root), Some(path)) = (full(&self.root), full(path))
            && let Ok(inside) = path.strip_prefix(root)
        {
            return inside.to_string_lossy().replace('\\', "/");
        }
        path.to_string_lossy().into_owned()
    }

    /// Moves or renames a file or a folder. What is loaded keeps working with its new key,
    /// but the scenes that name the file must change too.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), EngineError> {
        let (old, new) = (self.path_of(from), self.path_of(to));
        let failed = |source| EngineError::File { path: new.clone(), source };
        // Windows also finds a file when only the size of its letters is different
        if new.exists() && !from.eq_ignore_ascii_case(to) {
            return Err(failed(std::io::Error::other("this name is already used")));
        }
        std::fs::rename(&old, &new).map_err(failed)?;
        let moved = |key: String| moved_key(&key, from, to).unwrap_or(key);
        self.textures =
            std::mem::take(&mut self.textures).into_iter().map(|(k, v)| (moved(k), v)).collect();
        self.models =
            std::mem::take(&mut self.models).into_iter().map(|(k, v)| (moved(k), v)).collect();
        for key in self.texture_keys.values_mut() {
            *key = moved(std::mem::take(key));
        }
        self.refresh();
        Ok(())
    }

    /// The file or folder was deleted. The open scene keeps what it already uses.
    pub fn forget(&mut self, key: &str) {
        self.textures.retain(|other, _| moved_key(other, key, key).is_none());
        self.models.retain(|other, _| moved_key(other, key, key).is_none());
        self.refresh();
    }

    // textures

    pub fn white(&self) -> Rc<Texture> {
        self.white.clone()
    }

    pub fn is_white(&self, texture: &Rc<Texture>) -> bool {
        Rc::ptr_eq(&self.white, texture)
    }

    pub fn key_of_texture(&self, texture: &Texture) -> Option<&str> {
        self.texture_keys.get(&texture.id()).map(String::as_str)
    }

    /// Gives a key to a texture made by code. It can not be saved in a file.
    pub fn adopt(&mut self, texture: &Rc<Texture>) -> String {
        if let Some(key) = self.key_of_texture(texture) {
            return key.to_string();
        }
        let key = format!("runtime#{}", texture.id());
        self.remember(key.clone(), texture.clone());
        key
    }

    fn remember(&mut self, key: String, texture: Rc<Texture>) {
        self.texture_keys.insert(texture.id(), key.clone());
        self.textures.insert(key, texture);
    }

    pub fn texture(&mut self, key: &str) -> Result<Rc<Texture>, EngineError> {
        if let Some(texture) = self.textures.get(key) {
            return Ok(texture.clone());
        }
        if let Some(name) = key.strip_prefix(CameraPictures::PREFIX) {
            let texture = self.cameras.picture(name);
            self.remember(key.to_string(), texture.clone());
            return Ok(texture);
        }
        let settings = TextureSettings::default();
        let texture = match key.split_once('#') {
            // a file name can also have a #
            Some((model, name)) if !self.files.contains_key(key) => {
                let model = self.model(model)?;
                let bytes = model.embedded.get(name).ok_or_else(|| EngineError::Image {
                    path: key.into(),
                    reason: "the model has no such picture".into(),
                })?;
                Texture::from_memory(key, bytes, settings, true)?
            }
            _ => Texture::load(self.path_of(key), settings, true)?,
        };
        let texture = Rc::new(texture);
        self.remember(key.to_string(), texture.clone());
        Ok(texture)
    }

    // shaders

    /// Reads the shader files that are new or changed, and returns those shaders.
    /// The name of a shader is the key of its file.
    pub fn update_shaders(&mut self, shaders: &mut ShaderManager) -> Vec<Rc<Shader>> {
        let mut changed = Vec::new();
        for key in self.files_of(AssetKind::Shader) {
            let path = self.path_of(&key);
            let Some(time) = changed_at(&path) else { continue };
            let known = self.shader_times.get(&key);
            let is_same = |(file, time): &(PathBuf, _)| changed_at(file) == *time;
            if known.is_some_and(|known| known.own == time && known.included.iter().all(is_same)) {
                continue;
            }
            let included = included_files(&path).into_iter();
            let included = included.map(|file| (changed_at(&file), file)).map(|(t, f)| (f, t));
            let time = ShaderTime { own: time, included: included.collect() };
            // another program can still be writing it, then the next call reads it
            let Ok(shader) = Shader::from_file_or_pink(&key, &path) else { continue };
            self.shader_times.insert(key, time);
            changed.push(shaders.replace_shader(shader));
        }
        changed
    }

    // scripts

    /// Tells the host about all script files. Returns the Lua files that are new or changed,
    /// and work.
    pub fn update_scripts(&self, host: &dyn ScriptHost) -> Vec<String> {
        let kinds = [AssetKind::LuaScript, AssetKind::CSharpScript];
        let keys = kinds.into_iter().flat_map(|kind| self.files_of(kind));
        host.update_files(&keys.map(|key| (self.path_of(&key), key)).collect::<Vec<_>>())
    }

    // models

    pub fn model(&mut self, key: &str) -> Result<Rc<Model>, EngineError> {
        if let Some(model) = self.models.get(key) {
            return Ok(model.clone());
        }
        let model = Rc::new(Model::load(&self.path_of(key))?);
        self.models.insert(key.to_string(), model.clone());
        Ok(model)
    }

    pub fn loaded_models(&self) -> impl Iterator<Item = (&str, &Rc<Model>)> {
        self.models.iter().map(|(key, model)| (key.as_str(), model))
    }

    pub fn key_of_model_texture(&self, model: &str, texture: &ModelTexture) -> String {
        match texture {
            ModelTexture::File(path) => self.key_of(path),
            ModelTexture::Embedded(name) => format!("{model}#{name}"),
        }
    }

    /// Copies a file into `folder` and returns its key. A model brings its textures, so it gets
    /// a folder of its own. An empty `folder` uses the one for this kind of file.
    pub fn import(
        &mut self,
        path: &Path,
        folder: &str,
    ) -> Result<(String, AssetKind), EngineError> {
        let no_kind = || std::io::Error::other("this kind of file is not supported");
        let kind = AssetKind::of(path)
            .ok_or_else(|| EngineError::File { path: path.into(), source: no_kind() })?;
        let key = self.key_of(path);
        if self.files.contains_key(&key) {
            return Ok((key, kind));
        }

        let mut folder_name = PathBuf::from(match kind {
            _ if !folder.is_empty() => folder,
            AssetKind::Model => MODEL_FOLDER,
            AssetKind::Texture => "Textures",
            AssetKind::Sound => "Sounds",
            AssetKind::Prefab => PREFAB_FOLDER,
            AssetKind::Scene => SCENE_FOLDER,
            AssetKind::Shader => SHADER_FOLDER,
            AssetKind::Script | AssetKind::LuaScript | AssetKind::CSharpScript => SCRIPT_FOLDER,
        });
        if kind == AssetKind::Model {
            folder_name.push(path.file_stem().unwrap_or_default());
        }
        let mut sources = BTreeSet::from([path.to_path_buf()]);
        if kind == AssetKind::Model {
            // read it first, so a broken file is not copied
            let model = Model::load(path)?;
            for texture in model.materials.iter().flat_map(|material| material.textures()) {
                if let ModelTexture::File(texture) = texture {
                    sources.insert(texture.clone());
                }
            }
            sources.extend(material_files(path));
        }
        let folder = free_folder(self.root.join(folder_name), &sources);
        for source in &sources {
            let target = folder.join(source.file_name().unwrap_or_default());
            let copied = std::fs::create_dir_all(&folder).and_then(|()| match target.exists() {
                true => Ok(0), // the same file, free_folder checked it
                false => std::fs::copy(source, &target),
            });
            copied.map_err(|error| EngineError::File { path: source.clone(), source: error })?;
        }
        self.refresh();
        Ok((self.key_of(&folder.join(path.file_name().unwrap_or_default())), kind))
    }
}

/// The first folder where no file would replace a different one.
fn free_folder(folder: PathBuf, sources: &BTreeSet<PathBuf>) -> PathBuf {
    let fits = |folder: &Path| {
        sources.iter().all(|source| {
            let target = folder.join(source.file_name().unwrap_or_default());
            !target.exists()
                || matches!((std::fs::read(source), std::fs::read(target)), (Ok(a), Ok(b)) if a == b)
        })
    };
    let mut free = folder.clone();
    let mut number = 1;
    while !fits(&free) {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        free = folder.with_file_name(format!("{name} ({number})"));
        number += 1;
    }
    free
}

/// The .mtl files that an .obj file names.
pub fn material_files(path: &Path) -> Vec<PathBuf> {
    if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("obj")) {
        return Vec::new();
    }
    let text = std::fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("mtllib "))
        .map(|name| path.with_file_name(name.trim()))
        .filter(|path| path.is_file())
        .collect()
}
