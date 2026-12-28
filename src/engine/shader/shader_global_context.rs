use glam::{Mat4, Vec3};

use super::Uniform;

/// The camera, light and time values that every shader can read.
/// The scene fills it once per frame.
pub struct ShaderGlobalContext {
    pub view: Mat4,
    pub projection: Mat4,
    /// The one that the shaders get. It can cut off what is close.
    pub drawn_projection: Mat4,
    pub view_pos: Vec3,
    pub light_position: Vec3,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub time: f32,
}

impl ShaderGlobalContext {
    /// These names never belong to a material.
    pub const NAMES: [&'static str; 11] = [
        "model",
        "view",
        "projection",
        "viewPos",
        "lightPosition",
        "lightColor",
        "lightIntensity",
        "_Time",
        // of a ScreenEffect
        "_Depth",
        "_ToWorld",
        "_Frame",
    ];

    pub fn upload_globals(&self, uniforms: &Uniform) {
        for (name, value) in [("view", &self.view), ("projection", &self.drawn_projection)] {
            if uniforms.has_uniform(name) {
                uniforms.set_mat4(name, value);
            }
        }
        for (name, value) in [
            ("viewPos", self.view_pos),
            ("lightPosition", self.light_position),
            ("lightColor", self.light_color),
        ] {
            if uniforms.has_uniform(name) {
                uniforms.set_vec3(name, value);
            }
        }
        for (name, value) in [("lightIntensity", self.light_intensity), ("_Time", self.time)] {
            if uniforms.has_uniform(name) {
                uniforms.set_float(name, value);
            }
        }
    }
}
