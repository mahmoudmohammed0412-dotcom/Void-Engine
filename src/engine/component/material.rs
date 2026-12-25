use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use super::Component;
use crate::EngineContext;
use crate::shader::{Shader, ShaderGlobalContext, Uniform, UniformValue};

/// A shader and the values of its uniforms, read from the shader source.
#[derive(Clone)]
pub struct Material {
    shader: Rc<Shader>,
    /// None is a texture that was not set yet.
    properties: BTreeMap<String, Option<UniformValue>>,
    values_hash: u64,
}

impl Component for Material {}

impl Material {
    /// The default shader.
    pub fn stander(ctx: &EngineContext) -> Self {
        Self::from_name(ctx, "Stander")
    }

    pub fn from_name(ctx: &EngineContext, shader_name: &str) -> Self {
        Self::new(ctx.shaders.get_shader(shader_name))
    }

    pub fn new(shader: Rc<Shader>) -> Self {
        let properties = shader
            .uniforms_parsed()
            .iter()
            .filter(|(name, _)| !ShaderGlobalContext::NAMES.contains(&name.as_str()))
            .map(|(name, data)| {
                let value = data
                    .default_value
                    .clone()
                    .or_else(|| UniformValue::default_of(&data.glsl_type));
                (name.clone(), value)
            })
            .collect();
        let mut material = Self { shader, properties, values_hash: 0 };
        material.update_hash();
        material
    }

    pub fn shader(&self) -> &Shader {
        &self.shader
    }

    /// Uses another shader. Values with the same name and type are kept.
    pub fn set_shader(&mut self, shader: Rc<Shader>) {
        let old = std::mem::replace(self, Self::new(shader));
        for (name, value) in old.properties {
            let Some(value) = value else { continue };
            let data = self.shader.uniforms_parsed().get(&name);
            if data.is_some_and(|data| data.glsl_type == value.glsl_type()) {
                self.properties.insert(name, Some(value));
            }
        }
        self.update_hash();
    }

    /// Name and value of every uniform. None is a texture that was not set yet.
    pub fn properties(&self) -> impl Iterator<Item = (&str, Option<&UniformValue>)> {
        self.properties.iter().map(|(name, value)| (name.as_str(), value.as_ref()))
    }

    pub fn get_uniform(&self, name: &str) -> Option<&UniformValue> {
        self.properties.get(name)?.as_ref()
    }

    /// Textures are set the same way, with an `Rc<Texture>`.
    pub fn set_uniform(&mut self, name: &str, value: impl Into<UniformValue>) {
        let value = value.into();
        let shader = self.shader.name();
        let (Some(property), Some(data)) =
            (self.properties.get_mut(name), self.shader.uniforms_parsed().get(name))
        else {
            report!(Warning, "[Material] {shader} has no uniform {name}");
            return;
        };
        if data.glsl_type != value.glsl_type() {
            report!(
                Warning,
                "[Material] {shader}: {name} is a {}, not a {}",
                data.glsl_type,
                value.glsl_type()
            );
            return;
        }
        *property = Some(value);
        self.update_hash();
    }

    /// True when its shadow has the shape of the mesh.
    pub(crate) fn has_plain_shadow(&self) -> bool {
        let cutoff = self.get_uniform("alphaCutoff");
        let is_solid = matches!(cutoff, Some(UniformValue::Float(cutoff)) if *cutoff <= 0.0);
        self.shader.keeps_shape() && (is_solid || !self.shader.has_holes())
    }

    /// The same for two materials with the same values.
    pub(crate) fn values_hash(&self) -> u64 {
        self.values_hash
    }

    fn update_hash(&mut self) {
        let mut hasher = DefaultHasher::new();
        for (name, value) in &self.properties {
            name.hash(&mut hasher);
            value.is_some().hash(&mut hasher);
            if let Some(value) = value {
                value.hash_bits(&mut hasher);
            }
        }
        self.values_hash = hasher.finish();
    }

    /// Sends the values to the program that is in use. Textures start at `slot`.
    pub(crate) fn upload(&self, uniforms: &Uniform, mut slot: u32, ctx: &EngineContext) {
        let sharpness = ctx.graphics.sharpness(&ctx.graphics_limits);
        for (name, value) in &self.properties {
            // the compiler removes the uniforms that the shader does not use
            if !uniforms.has_uniform(name) || ctx.globals.provides(name) {
                continue;
            }
            match value {
                Some(UniformValue::Texture(texture)) => {
                    texture.bind_sharp(slot, sharpness);
                    uniforms.set_int(name, slot as i32);
                    slot += 1;
                }
                Some(value) => uniforms.set(name, value, &mut slot),
                // an unset sampler still needs its own slot
                None => {
                    uniforms.set_int(name, slot as i32);
                    slot += 1;
                }
            }
        }
    }
}
