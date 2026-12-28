#[allow(clippy::module_inception)]
mod shader;
mod shader_global_context;
mod shader_global_override;
mod shader_manager;
mod shader_parser;
mod uniform;
mod uniform_value;
mod vertex_code;

pub(crate) use shader::Program;
pub(crate) use shader::included_files;
pub use shader::{Blend, Shader, ShaderType, included_names};
pub use shader_global_context::ShaderGlobalContext;
pub use shader_global_override::ShaderGlobalOverride;
pub use shader_manager::ShaderManager;
pub use shader_parser::{UniformData, parse_uniforms};
pub use uniform::Uniform;
pub use uniform_value::UniformValue;

/// What a new shader file starts with.
pub const TEMPLATE: &str = include_str!("template.shader");
