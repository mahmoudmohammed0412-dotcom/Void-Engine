use mlua::{FromLuaMulti, IntoLuaMulti, Lua, MultiValue, Table, Value};

/// A group of functions, such as `input`.
pub(super) struct Module<'a> {
    lua: &'a Lua,
    table: Table,
}

impl<'a> Module<'a> {
    pub fn new(lua: &'a Lua, name: &str) -> mlua::Result<Self> {
        let table = lua.create_table()?;
        lua.globals().raw_set(name, &table)?;
        Ok(Self { lua, table })
    }

    /// `input.is_key_down("W")` and `input:is_key_down("W")` both work.
    pub fn add<A: FromLuaMulti, R: IntoLuaMulti>(
        &self,
        name: &str,
        run: impl Fn(&Lua, A) -> mlua::Result<R> + 'static,
    ) -> mlua::Result<()> {
        let module = self.table.to_pointer();
        let function = self.lua.create_function(move |lua, mut values: MultiValue| {
            if matches!(values.front(), Some(Value::Table(t)) if t.to_pointer() == module) {
                values.pop_front();
            }
            run(lua, A::from_lua_multi(values, lua)?)
        })?;
        self.table.raw_set(name, function)
    }
}
