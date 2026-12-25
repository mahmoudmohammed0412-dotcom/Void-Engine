use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::mem::discriminant;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use mlua::{Function, HookTriggers, IntoLuaMulti, Lua, LuaOptions, StdLib, Table, Value, VmState};

use super::access::Access;
use super::api::{self, Handle, Marker, Part, Vector};
use super::lua_error::{chunk_name, describe, short_name};
use crate::assets::LUA_EXTENSION;
use crate::component::{ScriptCall, ScriptContext};
use crate::ecs::EngineObject;
use crate::log::{self, Level};
use crate::reflect::FieldValue;
use crate::scripting::{
    FileScript, FileScripts, FileState, Later, ScriptField, ScriptHost, ScriptLibrary,
    extension_of, script_name,
};

/// How often a running script is asked if it is still allowed to run.
const CHECK_EVERY: u32 = 100_000;
const MEMORY_LIMIT: usize = 1 << 30;

/// The code of a file that worked.
struct Source {
    code: String,
    fields: Vec<ScriptField>,
}

struct File {
    modified: SystemTime,
    source: Option<Rc<Source>>,
}

/// A script of one object. The table has its global variables and functions.
struct Instance {
    file: String,
    globals: Table,
    started: Cell<bool>,
    /// An error switched it off. New code gets another chance.
    failed: Cell<bool>,
    retry: Cell<bool>,
}

/// What the functions of the API need.
pub(super) struct Shared {
    pub access: Access,
    /// Lets a script read the functions of the engine, but its own variables stay in its table.
    metatable: Table,
    files: RefCell<BTreeMap<String, File>>,
    instances: RefCell<HashMap<EngineObject, Vec<Rc<Instance>>>>,
}

pub(super) fn shared(lua: &Lua) -> Rc<Shared> {
    let shared = lua.app_data_ref::<Rc<Shared>>();
    shared.expect("the LuaHost sets it").clone()
}

impl Shared {
    fn find(&self, object: EngineObject, file: &str) -> Option<Rc<Instance>> {
        let instances = self.instances.borrow();
        instances.get(&object)?.iter().find(|instance| instance.file == file).cloned()
    }

    fn source(&self, file: &str) -> Option<Rc<Source>> {
        self.files.borrow().get(file)?.source.clone()
    }

    /// The key of the script with this name or key.
    pub fn file_of(&self, name: &str) -> Option<String> {
        let files = self.files.borrow();
        let is_it = |file: &&String| *file == name || script_name(file) == name;
        files.keys().find(is_it).cloned()
    }

    fn report(&self, error: &mlua::Error, start: &str) {
        let panic = describe(error, self.files.borrow().keys());
        log::write(Level::Error, format!("{start}{}", panic.text), panic.place);
    }

    /// Runs the whole file. Its variables and functions go into the table.
    fn run_file(&self, lua: &Lua, file: &str, code: &str, globals: &Table) -> mlua::Result<()> {
        let _closed = self.access.close();
        let chunk = lua.load(code).set_name(format!("@{}", chunk_name(file)));
        chunk.set_mode(mlua::ChunkMode::Text).set_environment(globals.clone()).exec()
    }

    /// Finds the variables of a file, in the order they are written.
    fn read_fields(&self, lua: &Lua, file: &str, code: &str) -> mlua::Result<Vec<ScriptField>> {
        let globals = lua.create_table()?;
        let names = Rc::new(RefCell::new(Vec::new()));
        let metatable = lua.create_table()?;
        metatable.raw_set("__index", lua.globals())?;
        let new_names = names.clone();
        let add = move |_: &Lua, (table, name, value): (Table, Value, Value)| {
            if let Value::String(name) = &name {
                new_names.borrow_mut().push(name.to_string_lossy());
            }
            table.raw_set(name, value)
        };
        metatable.raw_set("__newindex", lua.create_function(add)?)?;
        globals.set_metatable(Some(metatable))?;
        self.run_file(lua, file, code, &globals)?;

        let mut fields = Vec::<ScriptField>::new();
        for name in names.take() {
            // it was set to nil and then again
            if fields.iter().any(|field| field.name == name) {
                continue;
            }
            let value = globals.raw_get::<Value>(name.as_str())?;
            if let Some((value, needed)) = field_value(&value) {
                fields.push(ScriptField { name, value, needed });
            }
        }
        Ok(fields)
    }

    /// The running script of an object. It is made when somebody asks for it the first time.
    /// None when the file does not work.
    fn instance(
        &self,
        lua: &Lua,
        object: EngineObject,
        script: &FileScript,
    ) -> mlua::Result<Option<Rc<Instance>>> {
        if let Some(instance) = self.find(object, &script.file) {
            return Ok(Some(instance));
        }
        let Some(source) = self.source(&script.file) else { return Ok(None) };
        let globals = lua.create_table()?;
        globals.set_metatable(Some(self.metatable.clone()))?;
        self.run_file(lua, &script.file, &source.code, &globals)?;
        globals.raw_set("object", Handle(object))?;
        globals.raw_set("transform", Part::transform(object))?;
        let file = script.file.clone();
        let instance = Rc::new(Instance {
            file,
            globals,
            started: Cell::new(false),
            failed: Cell::new(false),
            retry: Cell::new(false),
        });
        // before the fields: two scripts can point to each other
        self.instances.borrow_mut().entry(object).or_default().push(instance.clone());
        for field in &source.fields {
            let chosen = script.fields.get(&field.name);
            let chosen = chosen.filter(|v| discriminant(*v) == discriminant(&field.value));
            if chosen.is_some() || matches!(field.value, FieldValue::Object(_)) {
                let value = chosen.unwrap_or(&field.value);
                self.set_value(lua, &instance.globals, field, value)?;
            }
        }
        Ok(Some(instance))
    }

    fn set_value(
        &self,
        lua: &Lua,
        globals: &Table,
        field: &ScriptField,
        value: &FieldValue,
    ) -> mlua::Result<()> {
        let name = field.name.as_str();
        match value {
            FieldValue::Int(value) => globals.raw_set(name, *value),
            FieldValue::Float(value) => {
                // `lives = 3` stays a whole number
                let is_whole = globals.raw_get::<Value>(name)?.is_integer();
                if is_whole && value.fract() == 0.0 && value.abs() < 1.0e9 {
                    return globals.raw_set(name, *value as i64);
                }
                // 0.1 and not 0.10000000149
                globals.raw_set(name, value.to_string().parse::<f64>().unwrap_or_default())
            }
            FieldValue::Bool(value) => globals.raw_set(name, *value),
            FieldValue::Vec3(value) => globals.raw_set(name, Vector::from(*value)),
            FieldValue::Text(value) => globals.raw_set(name, value.as_str()),
            FieldValue::Object(object) => {
                let object = match object {
                    Some(object) => *object,
                    None => return globals.raw_set(name, Value::Nil),
                };
                if !self.access.with(|ctx| ctx.scene.contains(object))? {
                    return globals.raw_set(name, Value::Nil);
                }
                match &field.needed {
                    None => globals.raw_set(name, Handle(object)),
                    Some(needed) => globals.raw_set(name, self.component(lua, object, needed)?),
                }
            }
        }
    }

    /// A component or a script of an object, or nil.
    pub fn component(&self, lua: &Lua, object: EngineObject, name: &str) -> mlua::Result<Value> {
        // also the scripts that are out of the scene because they are running
        let running = self.instances.borrow().get(&object).and_then(|instances| {
            instances.iter().find(|instance| script_name(&instance.file) == name).cloned()
        });
        if let Some(instance) = running {
            return Ok(Value::Table(instance.globals.clone()));
        }
        let (part, script) = self.access.with(|ctx| {
            let scripts = ctx.scene.get_component::<FileScripts>(object);
            let script = scripts.and_then(|s| s.scripts.iter().find(|s| s.name() == name));
            let script = script.cloned();
            (Part::find(ctx.scene, object, name), script)
        })?;
        if let Some(script) = script {
            let instance = self.instance(lua, object, &script)?;
            return Ok(instance.map_or(Value::Nil, |i| Value::Table(i.globals.clone())));
        }
        match part {
            Some(part) => Ok(Value::UserData(lua.create_userdata(part)?)),
            None => Ok(Value::Nil),
        }
    }

    /// Runs the new code in the table of a running script.
    fn reload(
        &self,
        lua: &Lua,
        instance: &Instance,
        old: &Source,
        new: &Source,
    ) -> mlua::Result<()> {
        let globals = &instance.globals;
        let mut values = Vec::new();
        for pair in globals.pairs::<Value, Value>() {
            let (name, value) = pair?;
            let known = name.as_string().and_then(|name| {
                old.fields.iter().find(|field| name.to_string_lossy() == field.name)
            });
            // a value that nobody changed takes the new one of the file
            let same = known.is_some_and(|field| {
                field_value(&value).is_some_and(|(value, _)| value == field.value)
            });
            values.push((name, value, same));
        }
        for (name, ..) in &values {
            globals.raw_set(name, Value::Nil)?;
        }
        self.run_file(lua, &instance.file, &new.code, globals)?;
        for field in &new.fields {
            if matches!(field.value, FieldValue::Object(_)) {
                globals.raw_set(field.name.as_str(), Value::Nil)?;
            }
        }
        for (name, value, same) in values {
            if !same && !value.is_function() {
                globals.raw_set(name, value)?;
            }
        }
        instance.retry.set(instance.failed.take());
        Ok(())
    }
}

/// What the inspector can show of a value, and the component that an object needs.
fn field_value(value: &Value) -> Option<(FieldValue, Option<String>)> {
    let value = match value {
        Value::Integer(value) => FieldValue::Float(*value as f32),
        Value::Number(value) => FieldValue::Float(*value as f32),
        Value::Boolean(value) => FieldValue::Bool(*value),
        Value::String(value) => FieldValue::Text(value.to_string_lossy()),
        Value::UserData(data) => {
            if let Ok(marker) = data.borrow::<Marker>() {
                return Some((FieldValue::Object(None), marker.needed.clone()));
            }
            if let Ok(object) = data.borrow::<Handle>() {
                FieldValue::Object(Some(object.0))
            } else if let Ok(part) = data.borrow::<Part>() {
                FieldValue::Object(Some(part.object()?))
            } else {
                FieldValue::Vec3(data.borrow::<Vector>().ok()?.as_vec3()?)
            }
        }
        // another script
        Value::Table(table) => {
            let object = table.raw_get::<Value>("object").ok()?;
            FieldValue::Object(Some(api::object_of(&object)?))
        }
        _ => return None,
    };
    Some((value, None))
}

/// `EngineContext::lua`, one for the whole program.
pub struct LuaHost {
    lua: Lua,
    shared: Rc<Shared>,
}

impl LuaHost {
    pub fn new() -> mlua::Result<Self> {
        let libraries = StdLib::MATH
            | StdLib::STRING
            | StdLib::TABLE
            | StdLib::UTF8
            | StdLib::COROUTINE
            | StdLib::OS
            | StdLib::IO;
        let lua = Lua::new_with(libraries, LuaOptions::default())?;
        lua.set_memory_limit(MEMORY_LIMIT)?;
        // it would close the editor without a question
        lua.globals().get::<Table>("os")?.raw_set("exit", Value::Nil)?;
        api::register(&lua)?;
        let metatable = lua.create_table()?;
        metatable.raw_set("__index", lua.globals())?;
        let shared = Rc::new(Shared {
            access: Access::default(),
            metatable,
            files: RefCell::default(),
            instances: RefCell::default(),
        });
        lua.set_app_data(shared.clone());
        let triggers = HookTriggers::new().every_nth_instruction(CHECK_EVERY);
        lua.set_global_hook(triggers, |lua, _| {
            shared_check(lua)?;
            Ok(VmState::Continue)
        })?;
        Ok(Self { lua, shared })
    }

    fn call(
        &self,
        ctx: &mut ScriptContext,
        instance: &Instance,
        name: &str,
        arguments: impl IntoLuaMulti,
    ) -> mlua::Result<()> {
        let Value::Function(function) = instance.globals.raw_get::<Value>(name)? else {
            return Ok(());
        };
        let function: Function = function;
        let _open = self.shared.access.open(ctx);
        function.call::<()>(arguments)
    }

    /// Runs `start` once, and then what was asked.
    fn run_one(
        &self,
        ctx: &mut ScriptContext,
        instance: &Instance,
        call: ScriptCall,
    ) -> mlua::Result<()> {
        if !instance.started.replace(true) {
            self.call(ctx, instance, "start", ())?;
            // it may have destroyed its own object
            if !ctx.scene.contains(ctx.object) {
                return Ok(());
            }
        }
        match call {
            ScriptCall::Start => Ok(()),
            ScriptCall::Update => {
                let delta = ctx.engine.time.delta();
                self.call(ctx, instance, "update", delta)
            }
            ScriptCall::CollisionEnter(other) => {
                self.call(ctx, instance, "on_collision_enter", Handle(other))
            }
            ScriptCall::CollisionExit(other) => {
                self.call(ctx, instance, "on_collision_exit", Handle(other))
            }
            ScriptCall::TriggerEnter(other) => {
                self.call(ctx, instance, "on_trigger_enter", Handle(other))
            }
            ScriptCall::TriggerExit(other) => {
                self.call(ctx, instance, "on_trigger_exit", Handle(other))
            }
            ScriptCall::Click => self.call(ctx, instance, "on_click", ()),
        }
    }

    fn stop(&self, ctx: &ScriptContext, script: &mut FileScript, error: &mlua::Error) {
        script.active = false;
        let object = if ctx.scene.contains(ctx.object) {
            format!(" of {}", ctx.scene.name(ctx.object))
        } else {
            String::new()
        };
        self.shared.report(error, &format!("{}{object} stopped: ", script.name()));
    }

    fn read_file(&self, key: &str, code: String) -> mlua::Result<()> {
        let fields = self.shared.read_fields(&self.lua, key, &code)?;
        let new = Rc::new(Source { code, fields });
        let old = {
            let mut files = self.shared.files.borrow_mut();
            files.get_mut(key).and_then(|file| file.source.replace(new.clone()))
        };
        let Some(old) = old else { return Ok(()) };
        let instances: Vec<_> = {
            let instances = self.shared.instances.borrow();
            instances.values().flatten().filter(|i| i.file == key).cloned().collect()
        };
        instances.iter().try_for_each(|i| self.shared.reload(&self.lua, i, &old, &new))
    }
}

fn shared_check(lua: &Lua) -> mlua::Result<()> {
    match lua.app_data_ref::<Rc<Shared>>() {
        Some(shared) => shared.access.check_clock(),
        None => Ok(()),
    }
}

impl ScriptHost for LuaHost {
    fn run(&self, ctx: &mut ScriptContext, scripts: &mut FileScripts, call: ScriptCall) {
        let access = &self.shared.access;
        access.running.set(Some(ctx.object));
        // all of them first, so they can find each other in `start`
        let mut instances = Vec::with_capacity(scripts.scripts.len());
        for script in &mut scripts.scripts {
            if extension_of(&script.file) != LUA_EXTENSION {
                instances.push(None);
                continue;
            }
            let object = ctx.object;
            let instance = {
                let _open = access.open(ctx);
                self.shared.instance(&self.lua, object, script)
            };
            instances.push(instance.unwrap_or_else(|error| {
                self.stop(ctx, script, &error);
                None
            }));
        }
        for (script, instance) in scripts.scripts.iter_mut().zip(instances) {
            if extension_of(&script.file) != LUA_EXTENSION {
                continue;
            }
            script.active |= instance.as_ref().is_some_and(|instance| instance.retry.take());
            if !script.active || !ctx.scene.contains(ctx.object) {
                continue;
            }
            let Some(instance) = instance else {
                // the error of a broken file is already in the log
                if self.state(&script.file) == FileState::Missing {
                    let text = format!("the file {} is missing", script.file);
                    self.stop(ctx, script, &mlua::Error::runtime(text));
                }
                continue;
            };
            let begin = Instant::now();
            if let Err(error) = self.run_one(ctx, &instance, call) {
                instance.failed.set(true);
                self.stop(ctx, script, &error);
            }
            ctx.engine.profiler.add_script(short_name(&script.file), begin);
        }
        access.running.set(None);
        for later in access.later.take() {
            if let Later::Remove(file) = &later {
                self.shared.remove(ctx.object, file);
            }
            later.apply(scripts);
        }
    }

    fn forget(&self, object: EngineObject) {
        self.shared.instances.borrow_mut().remove(&object);
    }

    fn clear(&self) {
        self.shared.instances.borrow_mut().clear();
    }

    fn update_files(&self, files: &[(PathBuf, String)]) -> Vec<String> {
        let exists = |key: &String| files.iter().any(|(_, other)| other == key);
        self.shared.files.borrow_mut().retain(|key, _| exists(key));
        let mut changed = Vec::new();
        for (path, key) in files {
            let time = std::fs::metadata(path).and_then(|data| data.modified());
            let Ok(modified) = time else { continue };
            if self.shared.files.borrow().get(key).is_some_and(|file| file.modified == modified) {
                continue;
            }
            // another program can still be writing it, then the next call reads it
            let Ok(code) = std::fs::read_to_string(path) else { continue };
            let source = self.shared.source(key);
            self.shared.files.borrow_mut().insert(key.clone(), File { modified, source });
            match self.read_file(key, code) {
                Ok(()) => changed.push(key.clone()),
                Err(error) => self.shared.report(&error, ""),
            }
        }
        changed
    }

    fn load_library(&self, _: &ScriptLibrary) -> Result<(), String> {
        Err("Lua needs no compiler".into())
    }

    fn state(&self, file: &str) -> FileState {
        match self.shared.files.borrow().get(file) {
            Some(File { source: Some(_), .. }) => FileState::Ready,
            Some(_) => FileState::Broken,
            None => FileState::Missing,
        }
    }

    fn fields(&self, object: EngineObject, script: &FileScript) -> Vec<ScriptField> {
        let Some(source) = self.shared.source(&script.file) else { return Vec::new() };
        let running = self.shared.find(object, &script.file);
        let mut fields = source.fields.clone();
        for field in &mut fields {
            let value = match &running {
                Some(instance) => {
                    let value = instance.globals.raw_get::<Value>(field.name.as_str());
                    let value = value.ok().and_then(|value| field_value(&value));
                    value.map(|(value, _)| value)
                }
                None => script.fields.get(&field.name).cloned(),
            };
            if let Some(value) = value
                && discriminant(&value) == discriminant(&field.value)
            {
                field.value = value;
            }
        }
        fields
    }

    fn set_field(&self, ctx: &mut ScriptContext, file: &str, name: &str, value: &FieldValue) {
        let (Some(instance), Some(source)) =
            (self.shared.find(ctx.object, file), self.shared.source(file))
        else {
            return;
        };
        let Some(field) = source.fields.iter().find(|field| field.name == name) else { return };
        let _open = self.shared.access.open(ctx);
        let result = self.shared.set_value(&self.lua, &instance.globals, field, value);
        if let Err(error) = result {
            self.shared.report(&error, "");
        }
    }
}

impl Shared {
    pub fn remove(&self, object: EngineObject, file: &str) {
        if let Some(instances) = self.instances.borrow_mut().get_mut(&object) {
            instances.retain(|instance| instance.file != file);
        }
    }
}
