use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::component::{Behaviour, Component, ScriptCall, ScriptContext, ScriptPanic, guard};
use crate::ecs::{EngineObject, Scene};
use crate::reflect::FieldValue;

/// `Scripts/Player.lua` is the script `Player`.
pub fn script_name(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(name, _)| name)
}

/// `Scripts/Player.lua` is in `lua`.
pub fn extension_of(file: &str) -> &str {
    file.rsplit_once('.').map_or("", |(_, extension)| extension)
}

/// One script of an object. The values of a running script are in the host.
#[derive(Clone, Debug, PartialEq)]
pub struct FileScript {
    /// The key of the file, such as `Scripts/Player.lua`.
    pub file: String,
    pub active: bool,
    /// Only the values that are different from the file.
    pub fields: BTreeMap<String, FieldValue>,
}

impl FileScript {
    pub fn new(file: &str) -> Self {
        Self { file: file.to_string(), active: true, fields: BTreeMap::new() }
    }

    pub fn name(&self) -> &str {
        script_name(&self.file)
    }
}

/// All scripts of an object that are files, each file once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileScripts {
    pub scripts: Vec<FileScript>,
}

impl FileScripts {
    pub fn find(&self, file: &str) -> Option<&FileScript> {
        self.scripts.iter().find(|script| script.file == file)
    }

    pub fn find_mut(&mut self, file: &str) -> Option<&mut FileScript> {
        self.scripts.iter_mut().find(|script| script.file == file)
    }

    /// False when the object already has it.
    pub fn add(&mut self, script: FileScript) -> bool {
        let is_new = self.find(&script.file).is_none();
        if is_new {
            self.scripts.push(script);
        }
        is_new
    }

    /// Adds a script to an object that can already have others.
    pub fn add_to(scene: &mut Scene, object: EngineObject, script: FileScript) -> bool {
        if let Some(scripts) = scene.get_component_mut::<Self>(object) {
            return scripts.add(script);
        }
        scene.add_component(object, Self { scripts: vec![script] });
        true
    }
}

impl Behaviour for FileScripts {}

impl Component for FileScripts {
    fn as_behaviour(&mut self) -> Option<&mut dyn Behaviour> {
        Some(self)
    }

    /// A script with an error is switched off alone, the others go on.
    fn run_script(&mut self, ctx: &mut ScriptContext, call: ScriptCall) -> Result<(), ScriptPanic> {
        let host = ctx.engine.scripts.clone();
        guard(|| host.run(ctx, self, call))
    }
}

/// A global variable of a script file, for the inspector.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptField {
    pub name: String,
    pub value: FieldValue,
    /// The component that a chosen object must have.
    pub needed: Option<String>,
}

/// The compiled scripts in C#, and what they need to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptLibrary {
    /// The folder with the files of .NET.
    pub runtime: PathBuf,
    /// The part of the engine that is written in C#.
    pub engine: PathBuf,
    pub scripts: PathBuf,
    /// The keys of the script files, for a game that does not have the files.
    pub files: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    Ready,
    /// It has an error and never worked, so there is nothing to run.
    Broken,
    Missing,
}

/// Runs the scripts of the languages that are not Rust.
///
/// The library of the Rust scripts has its own copy of the engine code. Through this trait it
/// always reaches the host of the program.
pub trait ScriptHost {
    fn run(&self, ctx: &mut ScriptContext, scripts: &mut FileScripts, call: ScriptCall);

    /// Forgets the running scripts of a destroyed object.
    fn forget(&self, object: EngineObject);

    /// Forgets all running scripts, so they start again.
    fn clear(&self);

    /// Reads the files that are new or changed, and returns the keys of the ones that work.
    /// Running scripts go on with the new code and keep their values.
    /// `files` are all files that exist, with their keys.
    fn update_files(&self, files: &[(PathBuf, String)]) -> Vec<String>;

    /// Takes the compiled scripts, for a language that needs a compiler.
    fn load_library(&self, library: &ScriptLibrary) -> Result<(), String>;

    fn state(&self, file: &str) -> FileState;

    /// The values of the running script, or the ones it will start with.
    fn fields(&self, object: EngineObject, script: &FileScript) -> Vec<ScriptField>;

    /// Changes a value of a running script.
    fn set_field(&self, ctx: &mut ScriptContext, file: &str, name: &str, value: &FieldValue);
}

/// True when the object has a component or a script with this name, in any language.
pub fn has_component(scene: &Scene, object: EngineObject, name: &str) -> bool {
    let has_script = || {
        let scripts = scene.get_component::<FileScripts>(object);
        scripts.is_some_and(|scripts| scripts.scripts.iter().any(|script| script.name() == name))
    };
    scene.component_names(object).contains(&name) || has_script()
}
