use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;

use glam::{Mat4, Vec2, Vec3, Vec4};

use super::UniformValue;

/// Sends uniforms to one shader program and caches their locations.
/// The program must be in use before calling a setter.
pub struct Uniform {
    program_id: u32,
    locations: RefCell<HashMap<String, i32>>,
}

impl Uniform {
    pub fn new(program_id: u32) -> Self {
        Self { program_id, locations: RefCell::default() }
    }

    fn cached_location(&self, name: &str) -> (i32, bool) {
        if let Some(&location) = self.locations.borrow().get(name) {
            return (location, false);
        }
        let location = CString::new(name)
            .map_or(-1, |name| unsafe { gl::GetUniformLocation(self.program_id, name.as_ptr()) });
        self.locations.borrow_mut().insert(name.to_string(), location);
        (location, true)
    }

    fn location(&self, name: &str) -> i32 {
        let (location, first_time) = self.cached_location(name);
        if location == -1 && first_time {
            report!(Warning, "[Shader] uniform '{name}' not found");
        }
        location
    }

    /// False also when the GLSL compiler removed an unused uniform.
    pub fn has_uniform(&self, name: &str) -> bool {
        self.cached_location(name).0 != -1
    }

    pub fn set_bool(&self, name: &str, value: bool) {
        self.set_int(name, value as i32);
    }

    pub fn set_int(&self, name: &str, value: i32) {
        unsafe { gl::Uniform1i(self.location(name), value) }
    }

    pub fn set_float(&self, name: &str, value: f32) {
        unsafe { gl::Uniform1f(self.location(name), value) }
    }

    pub fn set_vec2(&self, name: &str, value: Vec2) {
        unsafe { gl::Uniform2f(self.location(name), value.x, value.y) }
    }

    pub fn set_vec3(&self, name: &str, value: Vec3) {
        unsafe { gl::Uniform3f(self.location(name), value.x, value.y, value.z) }
    }

    pub fn set_vec4(&self, name: &str, value: Vec4) {
        unsafe { gl::Uniform4f(self.location(name), value.x, value.y, value.z, value.w) }
    }

    /// Fills an array.
    pub fn set_vec4s(&self, name: &str, values: &[Vec4]) {
        let first = values.as_ptr().cast();
        unsafe { gl::Uniform4fv(self.location(name), values.len() as i32, first) }
    }

    pub fn set_mat4(&self, name: &str, value: &Mat4) {
        // glam is column-major, the same as OpenGL
        let columns = value.to_cols_array();
        unsafe { gl::UniformMatrix4fv(self.location(name), 1, gl::FALSE, columns.as_ptr()) }
    }

    /// Textures are bound to `slot`, which then moves to the next free one.
    pub fn set(&self, name: &str, value: &UniformValue, slot: &mut u32) {
        match value {
            UniformValue::Float(v) => self.set_float(name, *v),
            UniformValue::Int(v) => self.set_int(name, *v),
            UniformValue::Bool(v) => self.set_bool(name, *v),
            UniformValue::Vec2(v) => self.set_vec2(name, *v),
            UniformValue::Vec3(v) => self.set_vec3(name, *v),
            UniformValue::Vec4(v) => self.set_vec4(name, *v),
            UniformValue::Mat4(v) => self.set_mat4(name, v),
            UniformValue::Texture(texture) => {
                texture.bind(*slot);
                self.set_int(name, *slot as i32);
                *slot += 1;
            }
            UniformValue::Cubemap(cubemap) => {
                cubemap.bind(*slot);
                self.set_int(name, *slot as i32);
                *slot += 1;
            }
        }
    }
}
