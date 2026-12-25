use std::path::PathBuf;

use super::{
    FileScript, FileScripts, FileState, ScriptField, ScriptHost, ScriptLibrary, extension_of,
};
use crate::assets::CSHARP_EXTENSION;
use crate::component::{ScriptCall, ScriptContext};
use crate::csharp::CSharpHost;
use crate::ecs::EngineObject;
use crate::lua::LuaHost;
use crate::reflect::FieldValue;

/// `EngineContext::scripts`. Gives each script file to the host of its language.
pub struct ScriptHosts {
    lua: LuaHost,
    csharp: CSharpHost,
}

impl ScriptHosts {
    pub fn new() -> mlua::Result<Self> {
        Ok(Self { lua: LuaHost::new()?, csharp: CSharpHost::default() })
    }

    fn host_of(&self, file: &str) -> &dyn ScriptHost {
        if extension_of(file) == CSHARP_EXTENSION { &self.csharp } else { &self.lua }
    }
}

impl ScriptHost for ScriptHosts {
    fn run(&self, ctx: &mut ScriptContext, scripts: &mut FileScripts, call: ScriptCall) {
        self.lua.run(ctx, scripts, call);
        // a script in Lua may have destroyed the object
        if ctx.scene.contains(ctx.object) {
            self.csharp.run(ctx, scripts, call);
        }
    }

    fn forget(&self, object: EngineObject) {
        self.lua.forget(object);
        self.csharp.forget(object);
    }

    fn clear(&self) {
        self.lua.clear();
        self.csharp.clear();
    }

    fn update_files(&self, files: &[(PathBuf, String)]) -> Vec<String> {
        let is_csharp = |(_, key): &&(PathBuf, String)| extension_of(key) == CSHARP_EXTENSION;
        let (csharp, lua): (Vec<_>, Vec<_>) = files.iter().partition(is_csharp);
        self.csharp.update_files(&csharp.into_iter().cloned().collect::<Vec<_>>());
        self.lua.update_files(&lua.into_iter().cloned().collect::<Vec<_>>())
    }

    fn load_library(&self, library: &ScriptLibrary) -> Result<(), String> {
        self.csharp.load_library(library)
    }

    fn state(&self, file: &str) -> FileState {
        self.host_of(file).state(file)
    }

    fn fields(&self, object: EngineObject, script: &FileScript) -> Vec<ScriptField> {
        self.host_of(&script.file).fields(object, script)
    }

    fn set_field(&self, ctx: &mut ScriptContext, file: &str, name: &str, value: &FieldValue) {
        self.host_of(file).set_field(ctx, file, name, value);
    }
}
