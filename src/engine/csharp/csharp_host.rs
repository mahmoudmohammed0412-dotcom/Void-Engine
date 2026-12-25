use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::mem::{discriminant, take};
use std::path::PathBuf;
use std::time::Instant;

use super::bridge::{NativeValue, open, with};
use super::clr::Clr;
use crate::assets::CSHARP_EXTENSION;
use crate::component::{ScriptCall, ScriptContext};
use crate::ecs::EngineObject;
use crate::log::{self, Level, Place};
use crate::lua::api::Prop;
use crate::reflect::FieldValue;
use crate::scripting::{
    FileScript, FileScripts, FileState, Later, ScriptField, ScriptHost, ScriptLibrary,
    extension_of, script_name,
};

/// The Rust side of a script. Its values are in C#.
#[derive(Default)]
struct Instance {
    started: bool,
    /// An error switched it off. New code gets another chance.
    failed: bool,
    retry: bool,
}

struct Fault {
    text: String,
    place: Option<Place>,
}

/// Runs the scripts in C#. .NET only starts when there are some.
#[derive(Default)]
pub struct CSharpHost {
    clr: OnceCell<&'static Clr>,
    /// The keys of all C# files.
    files: RefCell<BTreeSet<String>>,
    /// The classes that are ready, and the fields with the values of the file.
    types: RefCell<BTreeMap<String, Vec<ScriptField>>>,
    /// By the name of the class, because it is only there once.
    instances: RefCell<HashMap<EngineObject, BTreeMap<String, Instance>>>,
    running: Cell<Option<EngineObject>>,
    later: RefCell<Vec<Later>>,
    /// What C# says while a call runs.
    fault: RefCell<Option<Fault>>,
    new_types: RefCell<Vec<(String, Vec<ScriptField>)>>,
    fields: RefCell<Vec<ScriptField>>,
}

fn is_csharp(file: &str) -> bool {
    extension_of(file) == CSHARP_EXTENSION
}

fn to_field(value: Prop) -> FieldValue {
    match value {
        Prop::Bool(value) => FieldValue::Bool(value),
        Prop::Whole(value) => FieldValue::Int(value as i32),
        Prop::Number(value) => FieldValue::Float(value as f32),
        Prop::Text(value) => FieldValue::Text(value),
        Prop::Vector(value) => FieldValue::Vec3(value.as_vec3().unwrap_or_default()),
        Prop::Object(value) => FieldValue::Object(Some(value)),
        Prop::Nil => FieldValue::Object(None),
    }
}

/// What C# calls.
impl CSharpHost {
    pub(super) fn fail(&self, text: String, place: Option<Place>) {
        *self.fault.borrow_mut() = Some(Fault { text, place });
    }

    pub(super) fn add_type(&self, name: String) {
        self.new_types.borrow_mut().push((name, Vec::new()));
    }

    /// Belongs to the last type, or to the question of `fields`.
    pub(super) fn add_field(&self, name: String, value: Prop, needed: Option<String>) {
        let field = ScriptField { name, value: to_field(value), needed };
        match self.new_types.borrow_mut().last_mut() {
            Some((_, fields)) => fields.push(field),
            None => self.fields.borrow_mut().push(field),
        }
    }

    /// The new code does not have this script any more.
    pub(super) fn forget_script(&self, object: EngineObject, name: &str) {
        if let Some(scripts) = self.instances.borrow_mut().get_mut(&object) {
            scripts.remove(name);
        }
    }

    pub(super) fn is_running(&self, object: EngineObject) -> bool {
        self.running.get() == Some(object)
    }

    /// Makes the script when the object has it but it did not run yet.
    pub(super) fn find_script(&self, object: EngineObject, name: &str) -> Result<(), String> {
        let script = with(|ctx| {
            let scripts = ctx.scene.get_component::<FileScripts>(object)?;
            let is_it = |script: &&FileScript| is_csharp(&script.file) && script.name() == name;
            scripts.scripts.iter().find(is_it).cloned()
        })?;
        match script {
            Some(script) => self.create(object, &script).map_err(|fault| fault.text),
            // a running one is out of the scene, but it exists
            None => Ok(()),
        }
    }

    pub(super) fn add_script(&self, object: EngineObject, name: &str) -> Result<(), String> {
        let file = self.file_of(name).ok_or_else(|| {
            format!("{name} has no own file, a script needs the file {name}.{CSHARP_EXTENSION}")
        })?;
        let script = FileScript::new(&file);
        if self.is_running(object) {
            self.later.borrow_mut().push(Later::Add(script.clone()));
        } else {
            with(|ctx| {
                if !ctx.scene.contains(object) {
                    return Err("this object was destroyed".to_string());
                }
                FileScripts::add_to(ctx.scene, object, script.clone());
                Ok(())
            })??;
        }
        self.create(object, &script).map_err(|fault| fault.text)
    }

    pub(super) fn remove_script(&self, object: EngineObject, name: &str) -> Result<(), String> {
        let Some(file) = self.file_of(name) else { return Ok(()) };
        self.change(object, Later::Remove(file))?;
        self.forget_script(object, name);
        if let Some(clr) = self.clr.get() {
            clr.remove(object, name);
        }
        Ok(())
    }

    /// None when it is not a script in C#.
    pub(super) fn is_script_active(
        &self,
        object: EngineObject,
        name: &str,
    ) -> Result<Option<bool>, String> {
        let Some(file) = self.file_of(name) else { return Ok(None) };
        if self.is_running(object) {
            let later = self.later.borrow();
            let changed = later.iter().rev().find_map(|later| match later {
                Later::SetActive(other, active) if *other == file => Some(*active),
                _ => None,
            });
            // it runs, so it is on
            return Ok(Some(changed.unwrap_or(true)));
        }
        with(|ctx| {
            let scripts = ctx.scene.get_component::<FileScripts>(object);
            Some(scripts.and_then(|s| s.find(&file)).is_some_and(|script| script.active))
        })
    }

    /// False when it is not a script in C#.
    pub(super) fn set_script_active(
        &self,
        object: EngineObject,
        name: &str,
        active: bool,
    ) -> Result<bool, String> {
        let Some(file) = self.file_of(name) else { return Ok(false) };
        self.change(object, Later::SetActive(file, active))?;
        Ok(true)
    }

    fn change(&self, object: EngineObject, change: Later) -> Result<(), String> {
        if self.is_running(object) {
            self.later.borrow_mut().push(change);
            return Ok(());
        }
        with(|ctx| {
            if let Some(scripts) = ctx.scene.get_component_mut::<FileScripts>(object) {
                change.apply(scripts);
            }
        })
    }
}

impl CSharpHost {
    fn file_of(&self, name: &str) -> Option<String> {
        self.files.borrow().iter().find(|file| script_name(file) == name).cloned()
    }

    fn take_fault(&self) -> Fault {
        let unknown = || Fault { text: "the script stopped".into(), place: None };
        self.fault.take().unwrap_or_else(unknown)
    }

    /// Makes the script and gives it the values of the inspector.
    /// Does nothing when it is there already, or when its class is not ready.
    fn create(&self, object: EngineObject, script: &FileScript) -> Result<(), Fault> {
        let name = script.name();
        let Some(clr) = self.clr.get() else { return Ok(()) };
        let Some(fields) = self.types.borrow().get(name).cloned() else { return Ok(()) };
        // before the fields: two scripts can point to each other
        {
            let mut instances = self.instances.borrow_mut();
            let scripts = instances.entry(object).or_default();
            if scripts.contains_key(name) {
                return Ok(());
            }
            scripts.insert(name.to_string(), Instance::default());
        }
        if !clr.create(object, name) {
            self.forget_script(object, name);
            return Err(self.take_fault());
        }
        for field in &fields {
            let chosen = script.fields.get(&field.name);
            let chosen = chosen.filter(|value| discriminant(*value) == discriminant(&field.value));
            let Some(value) = chosen else { continue };
            let value = Prop::from(value.clone());
            if !clr.set_field(object, name, &field.name, &NativeValue::new(&value)) {
                return Err(self.take_fault());
            }
        }
        Ok(())
    }

    fn change_instance<R>(
        &self,
        object: EngineObject,
        name: &str,
        change: impl FnOnce(&mut Instance) -> R,
    ) -> Option<R> {
        self.instances.borrow_mut().get_mut(&object)?.get_mut(name).map(change)
    }

    /// Runs `Start` once, and then what was asked.
    fn run_one(
        &self,
        ctx: &mut ScriptContext,
        clr: &Clr,
        name: &str,
        call: ScriptCall,
    ) -> Result<(), Fault> {
        let object = ctx.object;
        let is_new = self.change_instance(object, name, |instance| {
            !std::mem::replace(&mut instance.started, true)
        });
        let mut calls = vec![call];
        if is_new == Some(true) && !matches!(call, ScriptCall::Start) {
            calls.insert(0, ScriptCall::Start);
        }
        for call in calls {
            // `Start` may have destroyed its own object
            if !ctx.scene.contains(object) {
                break;
            }
            let _open = open(self, Some(&mut *ctx));
            if !clr.run(object, name, call) {
                return Err(self.take_fault());
            }
        }
        Ok(())
    }

    fn stop(&self, ctx: &ScriptContext, script: &mut FileScript, fault: Fault) {
        script.active = false;
        let object = if ctx.scene.contains(ctx.object) {
            format!(" of {}", ctx.scene.name(ctx.object))
        } else {
            String::new()
        };
        let text = format!("{}{object} stopped: {}", script.name(), fault.text);
        log::write(Level::Error, text, fault.place);
    }

    /// Why a script without a class can not run.
    fn missing(&self, script: &FileScript) -> Fault {
        let name = script.name();
        let text = if !self.files.borrow().contains(&script.file) {
            format!("the file {} is missing", script.file)
        } else if self.types.borrow().is_empty() {
            "the scripts in C# are not compiled, is there an error in the Console?".into()
        } else {
            format!("{} needs a class with the same name: class {name} : Behaviour", script.file)
        };
        Fault { text, place: None }
    }
}

impl ScriptHost for CSharpHost {
    fn run(&self, ctx: &mut ScriptContext, scripts: &mut FileScripts, call: ScriptCall) {
        let wanted = |script: &FileScript| is_csharp(&script.file);
        if !scripts.scripts.iter().any(wanted) {
            return;
        }
        let object = ctx.object;
        self.running.set(Some(object));
        // all of them first, so they can find each other in `Start`
        for script in scripts.scripts.iter_mut().filter(|script| wanted(script)) {
            let created = {
                let _open = open(self, Some(&mut *ctx));
                self.create(object, script)
            };
            if let Err(fault) = created {
                self.stop(ctx, script, fault);
            }
        }
        for script in scripts.scripts.iter_mut().filter(|script| wanted(script)) {
            let name = script.name().to_string();
            let retry = self.change_instance(object, &name, |instance| take(&mut instance.retry));
            script.active |= retry == Some(true);
            if !script.active || !ctx.scene.contains(object) {
                continue;
            }
            let (Some(_), Some(clr)) = (retry, self.clr.get()) else {
                if !self.types.borrow().contains_key(&name) {
                    self.stop(ctx, script, self.missing(script));
                }
                continue;
            };
            let begin = Instant::now();
            if let Err(fault) = self.run_one(ctx, clr, &name, call) {
                self.change_instance(object, &name, |instance| instance.failed = true);
                self.stop(ctx, script, fault);
            }
            let file = format!("{name}.{CSHARP_EXTENSION}");
            ctx.engine.profiler.add_script(file, begin);
        }
        self.running.set(None);
        for later in self.later.take() {
            later.apply(scripts);
        }
    }

    fn forget(&self, object: EngineObject) {
        if self.instances.borrow_mut().remove(&object).is_some()
            && let Some(clr) = self.clr.get()
        {
            clr.forget(object);
        }
    }

    fn clear(&self) {
        if self.instances.borrow().is_empty() {
            return;
        }
        self.instances.borrow_mut().clear();
        if let Some(clr) = self.clr.get() {
            clr.clear();
        }
    }

    /// The files only say which scripts exist, `load_library` brings the code.
    fn update_files(&self, files: &[(PathBuf, String)]) -> Vec<String> {
        *self.files.borrow_mut() = files.iter().map(|(_, key)| key.clone()).collect();
        Vec::new()
    }

    fn load_library(&self, library: &ScriptLibrary) -> Result<(), String> {
        let clr = match self.clr.get() {
            Some(clr) => clr,
            None => {
                let clr = Clr::start(library)?;
                self.clr.get_or_init(|| clr)
            }
        };
        let scripts = std::path::absolute(&library.scripts).map_err(|e| e.to_string())?;
        let _open = open(self, None);
        let worked = clr.load(&scripts);
        let types = self.new_types.take();
        if !worked {
            return Err(self.take_fault().text);
        }
        self.files.borrow_mut().extend(library.files.iter().cloned());
        *self.types.borrow_mut() = types.into_iter().collect();
        for instance in self.instances.borrow_mut().values_mut().flat_map(BTreeMap::values_mut) {
            instance.retry |= take(&mut instance.failed);
        }
        Ok(())
    }

    fn state(&self, file: &str) -> FileState {
        if !self.files.borrow().contains(file) {
            FileState::Missing
        } else if self.types.borrow().contains_key(script_name(file)) {
            FileState::Ready
        } else {
            FileState::Broken
        }
    }

    fn fields(&self, object: EngineObject, script: &FileScript) -> Vec<ScriptField> {
        let name = script.name();
        if self.change_instance(object, name, |_| ()).is_some()
            && let Some(clr) = self.clr.get()
        {
            let _open = open(self, None);
            clr.fields(object, name);
            return self.fields.take();
        }
        let mut fields = self.types.borrow().get(name).cloned().unwrap_or_default();
        for field in &mut fields {
            if let Some(value) = script.fields.get(&field.name)
                && discriminant(value) == discriminant(&field.value)
            {
                field.value = value.clone();
            }
        }
        fields
    }

    fn set_field(&self, ctx: &mut ScriptContext, file: &str, name: &str, value: &FieldValue) {
        let (object, script) = (ctx.object, script_name(file));
        let Some(clr) = self.clr.get() else { return };
        let value = Prop::from(value.clone());
        let _open = open(self, Some(ctx));
        if !clr.set_field(object, script, name, &NativeValue::new(&value)) {
            let fault = self.take_fault();
            log::write(Level::Error, fault.text, fault.place);
        }
    }
}
