use mlua::{Error, FromLua, Lua, MetaMethod, Result, Table, UserData, UserDataMethods, Value};

use super::part::Kind;
use super::properties::Prop;
use super::vector::kind;
use super::{Part, object_of};
use crate::component::ScriptContext;
use crate::ecs::EngineObject;
use crate::lua::lua_host::{Shared, shared};
use crate::scripting::{
    FileScript, FileScripts, Later, add_component, copy_tree, parent_of, set_layer,
};

/// An object of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Handle(pub EngineObject);

impl FromLua for Handle {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        let object = object_of(&value).map(Self);
        object.ok_or_else(|| Error::runtime(format!("an object is needed, not {}", kind(&value))))
    }
}

pub(super) fn is_same_part(_: &Lua, (a, b): (Value, Value)) -> Result<bool> {
    let part =
        |value: &Value| value.as_userdata().and_then(|d| d.borrow::<Part>().ok().map(|p| *p));
    Ok(part(&a).is_some() && part(&a) == part(&b))
}

impl Handle {
    /// Runs something with the scene, when the object still exists.
    fn with<R>(self, lua: &Lua, run: impl FnOnce(&mut ScriptContext) -> Result<R>) -> Result<R> {
        shared(lua).access.with(|ctx| {
            if !ctx.scene.contains(self.0) {
                let text = "this object was destroyed. Ask object:exists() before you use it";
                return Err(Error::runtime(text));
            }
            run(ctx)
        })?
    }
}

/// `add("Rigidbody")` or `add("Health")`. Returns the new part, so its values can be changed.
fn add(lua: &Lua, this: &Handle, name: String) -> Result<Value> {
    let shared = shared(lua);
    let object = this.0;
    if let Some(kind) = Kind::ALL.iter().find(|kind| kind.name() == name) {
        this.with(lua, |ctx| {
            add_component(ctx.scene, object, *kind);
            Ok(())
        })?;
        return shared.component(lua, object, &name);
    }
    let Some(file) = shared.file_of(&name) else {
        let text = format!("there is no component and no Lua script with the name {name}");
        return Err(Error::runtime(text));
    };
    let script = FileScript::new(&file);
    if is_running(&shared, object) {
        shared.access.later.borrow_mut().push(Later::Add(script));
        return Ok(Value::Nil);
    }
    this.with(lua, |ctx| {
        FileScripts::add_to(ctx.scene, object, script);
        Ok(())
    })?;
    shared.component(lua, object, &name)
}

/// The scripts of this object are out of the scene right now.
fn is_running(shared: &Shared, object: EngineObject) -> bool {
    shared.access.running.get() == Some(object)
}

fn remove(lua: &Lua, this: &Handle, name: String) -> Result<()> {
    let shared = shared(lua);
    let object = this.0;
    if name == Kind::Transform.name() {
        return Err(Error::runtime("every object needs its Transform"));
    }
    if let Some(file) = shared.file_of(&name) {
        if is_running(&shared, object) {
            shared.access.later.borrow_mut().push(Later::Remove(file));
            return Ok(());
        }
        shared.remove(object, &file);
        return this.with(lua, |ctx| {
            if let Some(scripts) = ctx.scene.get_component_mut::<FileScripts>(object) {
                scripts.scripts.retain(|script| script.file != file);
            }
            Ok(())
        });
    }
    this.with(lua, |ctx| {
        match Part::find(ctx.scene, object, &name) {
            Some(Part::Component(_, kind)) => {
                ctx.scene.remove_component_by_type(object, kind.type_id());
            }
            Some(Part::Script(_, type_id, _)) => {
                ctx.scene.remove_component_by_type(object, type_id);
            }
            _ => {}
        }
        Ok(())
    })
}

/// Switches a component or a script on or off.
fn set_enabled(lua: &Lua, this: &Handle, (name, active): (String, bool)) -> Result<()> {
    let shared = shared(lua);
    let object = this.0;
    if let Some(file) = shared.file_of(&name) {
        if is_running(&shared, object) {
            shared.access.later.borrow_mut().push(Later::SetActive(file, active));
            return Ok(());
        }
        return this.with(lua, |ctx| {
            let scripts = ctx.scene.get_component_mut::<FileScripts>(object);
            if let Some(script) = scripts.and_then(|scripts| scripts.find_mut(&file)) {
                script.active = active;
            }
            Ok(())
        });
    }
    this.with(lua, |ctx| {
        let type_id = match Part::find(ctx.scene, object, &name) {
            Some(Part::Component(_, kind)) => kind.type_id(),
            Some(Part::Script(_, type_id, _)) => type_id,
            _ => {
                let text = format!("{} has no {name}", ctx.scene.name(object));
                return Err(Error::runtime(text));
            }
        };
        ctx.scene.set_component_active_by_type(object, type_id, active);
        Ok(())
    })
}

fn index(lua: &Lua, this: &Handle, name: String) -> Result<Value> {
    use mlua::IntoLua;

    let object = this.0;
    match name.as_str() {
        "id" => object.id().into_lua(lua),
        "name" => this.with(lua, |ctx| Ok(ctx.scene.name(object).to_string()))?.into_lua(lua),
        "active" => this.with(lua, |ctx| Ok(ctx.scene.is_active(object)))?.into_lua(lua),
        "layer" => this.with(lua, |ctx| Ok(ctx.scene.layer(object)))?.into_lua(lua),
        "parent" => {
            this.with(lua, |ctx| Ok(parent_of(ctx.scene, object)))?.map(Handle).into_lua(lua)
        }
        "transform" => {
            this.with(lua, |_| Ok(()))?;
            Part::transform(object).into_lua(lua)
        }
        _ => {
            let text =
                format!("an object has no '{name}'. For a component: object:get(\"{name}\")");
            Err(Error::runtime(text))
        }
    }
}

fn new_index(lua: &Lua, this: &Handle, (name, value): (String, Prop)) -> Result<()> {
    let object = this.0;
    this.with(lua, |ctx| match (name.as_str(), value) {
        ("name", Prop::Text(value)) => {
            if ctx.scene.rename(object, &value) {
                return Ok(());
            }
            Err(Error::runtime(format!("the name '{value}' is empty or used by another object")))
        }
        ("active", Prop::Bool(value)) => {
            ctx.scene.set_active(object, value);
            Ok(())
        }
        ("layer", value) if value.number().is_some() => {
            let layer = value.number().unwrap_or_default();
            set_layer(ctx.scene, object, layer).map_err(Error::runtime)
        }
        ("parent", Prop::Nil) => {
            ctx.scene.set_parent(object, None);
            Ok(())
        }
        ("parent", Prop::Object(parent)) => {
            if !ctx.scene.contains(parent) {
                return Err(Error::runtime("the parent was destroyed"));
            }
            ctx.scene.set_parent(object, Some(parent));
            Ok(())
        }
        _ => Err(Error::runtime(format!("'{name}' of an object can not get this value"))),
    })
}

impl UserData for Handle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("get", |lua, this, name: String| {
            this.with(lua, |_| Ok(()))?;
            shared(lua).component(lua, this.0, &name)
        });
        methods.add_method("add", add);
        methods.add_method("remove", remove);
        methods.add_method("set_enabled", set_enabled);
        methods.add_method("exists", |lua, this, ()| {
            shared(lua).access.with(|ctx| ctx.scene.contains(this.0))
        });
        methods.add_method("destroy", |lua, this, ()| {
            shared(lua).access.with(|ctx| ctx.scene.destroy_engine_object(this.0))
        });
        methods.add_method("children", |lua, this, ()| -> Result<Table> {
            let children = this.with(lua, |ctx| Ok(ctx.scene.children(this.0)))?;
            lua.create_sequence_from(children.into_iter().map(Handle))
        });
        methods.add_method("clone", |lua, this, name: Option<String>| {
            let object = this.0;
            let shared = shared(lua);
            if is_running(&shared, object) {
                let text = "an object can not copy itself while its script runs, \
                            let another object do it";
                return Err(Error::runtime(text));
            }
            this.with(lua, |ctx| {
                let copy = copy_tree(ctx.scene, object, parent_of(ctx.scene, object));
                if let Some(name) = name {
                    let name = ctx.scene.unique_name(&name);
                    ctx.scene.rename(copy, &name);
                }
                Ok(Handle(copy))
            })
        });
        methods.add_meta_method(MetaMethod::Index, index);
        methods.add_meta_method(MetaMethod::NewIndex, new_index);
        methods.add_meta_function(MetaMethod::Eq, |_, (a, b): (Value, Value)| {
            Ok(object_of(&a).is_some() && object_of(&a) == object_of(&b))
        });
        methods.add_meta_method(MetaMethod::ToString, |lua, this, ()| {
            let name = shared(lua)
                .access
                .with(|ctx| ctx.scene.contains(this.0).then(|| ctx.scene.name(this.0).to_string()));
            Ok(name.ok().flatten().unwrap_or_else(|| "a destroyed object".into()))
        });
    }
}
