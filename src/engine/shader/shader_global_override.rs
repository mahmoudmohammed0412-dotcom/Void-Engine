use std::collections::{BTreeMap, HashMap};

use super::{Uniform, UniformValue};

/// Values the user adds for every shader, such as the skybox cubemap.
#[derive(Default)]
pub struct ShaderGlobalOverride {
    globals: BTreeMap<String, UniformValue>,
    param_remaps: HashMap<String, String>,
}

impl ShaderGlobalOverride {
    pub fn add_global(&mut self, name: &str, value: impl Into<UniformValue>) {
        self.globals.insert(name.to_string(), value.into());
    }

    pub fn get_global(&self, name: &str) -> Option<&UniformValue> {
        self.globals.get(name)
    }

    pub fn remove_global(&mut self, name: &str) {
        self.globals.remove(name);
    }

    pub fn is_active(&self) -> bool {
        !self.globals.is_empty()
    }

    /// Sends the global `old_name` to the uniform called `new_name`.
    pub fn add_remap(&mut self, old_name: &str, new_name: &str) {
        self.param_remaps.insert(old_name.to_string(), new_name.to_string());
    }

    pub fn remove_remap(&mut self, old_name: &str) {
        self.param_remaps.remove(old_name);
    }

    pub fn resolve_name<'a>(&'a self, name: &'a str) -> &'a str {
        self.param_remaps.get(name).map_or(name, String::as_str)
    }

    /// True when a global already fills this uniform.
    pub fn provides(&self, uniform_name: &str) -> bool {
        self.globals.keys().any(|name| self.resolve_name(name) == uniform_name)
    }

    /// Moves `slot` past the texture slots it used.
    pub fn upload(&self, uniforms: &Uniform, slot: &mut u32) {
        for (name, value) in &self.globals {
            let name = self.resolve_name(name);
            if uniforms.has_uniform(name) {
                uniforms.set(name, value, slot);
            }
        }
    }

    pub fn clear(&mut self) {
        self.globals.clear();
    }
}
