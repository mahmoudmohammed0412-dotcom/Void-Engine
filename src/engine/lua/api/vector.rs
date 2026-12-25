use std::rc::Rc;

use glam::{Vec2, Vec3, Vec4};
use mlua::{Error, FromLua, Lua, MetaMethod, Result, UserData, UserDataMethods, Value, Variadic};

use super::Part;
use super::properties::Prop;
use crate::lua::lua_host::shared;

const NAMES: [&str; 4] = ["x", "y", "z", "w"];
const COLORS: [&str; 4] = ["r", "g", "b", "a"];

/// Where a vector comes from, so `transform.position.x = 1` moves the object.
struct Home {
    part: Part,
    name: String,
}

/// A vec2, vec3 or vec4.
#[derive(Clone)]
pub(crate) struct Vector {
    values: Vec4,
    size: usize,
    home: Option<Rc<Home>>,
}

impl From<Vec2> for Vector {
    fn from(value: Vec2) -> Self {
        Self::new(value.extend(0.0).extend(0.0), 2)
    }
}

impl From<Vec3> for Vector {
    fn from(value: Vec3) -> Self {
        Self::new(value.extend(0.0), 3)
    }
}

impl From<Vec4> for Vector {
    fn from(value: Vec4) -> Self {
        Self::new(value, 4)
    }
}

impl Vector {
    fn new(values: Vec4, size: usize) -> Self {
        Self { values, size, home: None }
    }

    pub fn with_home(mut self, part: Part, name: &str) -> Self {
        self.home = Some(Rc::new(Home { part, name: name.to_string() }));
        self
    }

    pub fn as_vec2(&self) -> Option<Vec2> {
        (self.size == 2).then(|| self.values.truncate().truncate())
    }

    pub fn as_vec3(&self) -> Option<Vec3> {
        (self.size == 3).then(|| self.values.truncate())
    }

    pub fn as_vec4(&self) -> Option<Vec4> {
        (self.size == 4).then_some(self.values)
    }

    fn index_of(&self, name: &str) -> Result<usize> {
        let find = |names: [&str; 4]| names.iter().position(|other| *other == name);
        let index = find(NAMES).or_else(|| find(COLORS)).filter(|index| *index < self.size);
        index.ok_or_else(|| Error::runtime(format!("a vec{} has no '{name}'", self.size)))
    }

    /// The values are zero after the last one, so they do not change the results.
    fn with(&self, values: Vec4) -> Self {
        Self::new(values, self.size)
    }

    fn same_size(&self, other: &Self) -> Result<()> {
        if self.size == other.size {
            return Ok(());
        }
        let text = format!("a vec{} and a vec{} do not fit together", self.size, other.size);
        Err(Error::runtime(text))
    }
}

impl std::fmt::Display for Vector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let values: Vec<_> =
            self.values.to_array()[..self.size].iter().map(f32::to_string).collect();
        write!(f, "({})", values.join(", "))
    }
}

impl FromLua for Vector {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        let vector = value.as_userdata().and_then(|data| data.borrow::<Self>().ok());
        vector.map(|vector| vector.clone()).ok_or_else(|| {
            Error::runtime(format!(
                "a vector such as vec3(1, 2, 3) is needed, not {}",
                kind(&value)
            ))
        })
    }
}

/// The type of a value, for error messages.
pub(super) fn kind(value: &Value) -> &'static str {
    match value {
        Value::Integer(_) => "a number",
        Value::UserData(data) if data.is::<Vector>() => "a vector",
        Value::UserData(data) if data.is::<super::Handle>() => "an object",
        Value::UserData(data) if data.is::<Part>() => "a component",
        Value::Nil => "nil",
        other => other.type_name(),
    }
}

/// Both sides of `*` and `/`. A number counts for every part.
fn sides(lua: &Lua, a: Value, b: Value) -> Result<(Vector, Vector)> {
    let number = |value: &Value| match value {
        Value::Integer(value) => Some(*value as f32),
        Value::Number(value) => Some(*value as f32),
        _ => None,
    };
    match (number(&a), number(&b)) {
        (Some(a), None) => {
            let b = Vector::from_lua(b, lua)?;
            Ok((b.with(Vec4::splat(a)), b))
        }
        (None, Some(b)) => {
            let a = Vector::from_lua(a, lua)?;
            let b = a.with(Vec4::splat(b));
            Ok((a, b))
        }
        _ => {
            let (a, b) = (Vector::from_lua(a, lua)?, Vector::from_lua(b, lua)?);
            a.same_size(&b)?;
            Ok((a, b))
        }
    }
}

fn divide(a: Vec4, b: Vec4, size: usize) -> Vec4 {
    let mut result = Vec4::ZERO;
    for index in 0..size {
        result[index] = a[index] / b[index];
    }
    result
}

impl UserData for Vector {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("length", |_, this, ()| Ok(this.values.length()));
        methods
            .add_method("normalize", |_, this, ()| Ok(this.with(this.values.normalize_or_zero())));
        methods.add_method("dot", |_, this, other: Self| {
            this.same_size(&other)?;
            Ok(this.values.dot(other.values))
        });
        methods.add_method("cross", |_, this, other: Self| {
            match (this.as_vec3(), other.as_vec3()) {
                (Some(a), Some(b)) => Ok(Self::from(a.cross(b))),
                _ => Err(Error::runtime("cross needs two vec3")),
            }
        });
        methods.add_method("distance", |_, this, other: Self| {
            this.same_size(&other)?;
            Ok(this.values.distance(other.values))
        });
        methods.add_method("lerp", |_, this, (other, part): (Self, f32)| {
            this.same_size(&other)?;
            Ok(this.with(this.values.lerp(other.values, part)))
        });
        methods.add_method("copy", |_, this, ()| Ok(this.with(this.values)));

        methods.add_meta_method(MetaMethod::Index, |_, this, name: String| {
            Ok(this.values[this.index_of(&name)?])
        });
        methods.add_meta_method_mut(
            MetaMethod::NewIndex,
            |lua, this, (name, value): (String, f32)| {
                let index = this.index_of(&name)?;
                this.values[index] = value;
                let Some(home) = &this.home else { return Ok(()) };
                // the other parts can be different by now
                let changed = shared(lua).access.with(|ctx| {
                    let Prop::Vector(mut now) = home.part.get(ctx, &home.name)? else {
                        return Err(format!("{} is not a vector any more", home.name));
                    };
                    now.values[index] = value;
                    home.part.set(ctx, &home.name, Prop::Vector(now))
                })?;
                changed.map_err(Error::runtime)
            },
        );
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(this.to_string()));
        methods.add_meta_method(MetaMethod::Unm, |_, this, ()| Ok(this.with(-this.values)));
        methods.add_meta_function(MetaMethod::Eq, |_, (a, b): (Self, Self)| {
            Ok(a.size == b.size && a.values == b.values)
        });
        methods.add_meta_function(MetaMethod::Add, |_, (a, b): (Self, Self)| {
            a.same_size(&b)?;
            Ok(a.with(a.values + b.values))
        });
        methods.add_meta_function(MetaMethod::Sub, |_, (a, b): (Self, Self)| {
            a.same_size(&b)?;
            Ok(a.with(a.values - b.values))
        });
        methods.add_meta_function(MetaMethod::Mul, |lua, (a, b): (Value, Value)| {
            let (a, b) = sides(lua, a, b)?;
            Ok(a.with(a.values * b.values))
        });
        methods.add_meta_function(MetaMethod::Div, |lua, (a, b): (Value, Value)| {
            let (a, b) = sides(lua, a, b)?;
            Ok(a.with(divide(a.values, b.values, a.size)))
        });
    }
}

pub(super) fn register(lua: &Lua) -> Result<()> {
    for size in 2..=4 {
        let create = move |_: &Lua, numbers: Variadic<f32>| {
            let mut values = Vec4::ZERO;
            match numbers.len() {
                0 => {}
                // the same number for every part
                1 => (0..size).for_each(|index| values[index] = numbers[0]),
                count if count == size => {
                    (0..size).for_each(|index| values[index] = numbers[index]);
                }
                count => {
                    let text = format!("vec{size} needs {size} numbers, not {count}");
                    return Err(Error::runtime(text));
                }
            }
            Ok(Vector::new(values, size))
        };
        lua.globals().raw_set(format!("vec{size}"), lua.create_function(create)?)?;
    }
    Ok(())
}
