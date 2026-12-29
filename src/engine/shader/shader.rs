use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{Uniform, UniformData, parse_uniforms, vertex_code};
use crate::EngineError;
use crate::assets::{asset_file, asset_path};
use crate::render::{PROBES, ShadowKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ShaderType {
    Vertex = gl::VERTEX_SHADER,
    Fragment = gl::FRAGMENT_SHADER,
}

impl ShaderType {
    fn name(self) -> &'static str {
        match self {
            Self::Vertex => "vertex",
            Self::Fragment => "fragment",
        }
    }
}

/// How an object mixes with what is behind it. A shader file sets it with a line
/// above `#vertex`: `#blend alpha` or `#blend add`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    #[default]
    Opaque,
    /// The alpha of the color is how solid it is.
    Alpha,
    /// Only makes the picture brighter, for fire and light.
    Add,
}

/// The function `lightShadow`, for the shaders that ask for it.
const SHADOW: &str = include_str!("shadow.glsl");
/// The functions `lampLight` and `lampShine`.
const LAMP: &str = include_str!("lamp.glsl");
/// The function `worldReflection`.
const REFLECTION: &str = include_str!("reflection.glsl");

/// The probes are before the shadow maps, at the end of the slots.
pub(crate) fn probe_slot(index: usize) -> u32 {
    ShadowKind::Spot.slot() - (PROBES - index) as u32
}

/// A compiled shader on the graphics card.
pub(crate) struct Program {
    id: u32,
    uniforms: Uniform,
}

impl Program {
    fn new(name: &str, vertex: &str, fragment: &str) -> Result<Self, EngineError> {
        let vertex_id = compile(name, ShaderType::Vertex, vertex)?;
        let fragment_id = match compile(name, ShaderType::Fragment, fragment) {
            Ok(id) => id,
            Err(e) => {
                unsafe { gl::DeleteShader(vertex_id) };
                return Err(e);
            }
        };

        let has_shadows = vertex_code::wants_shadows(fragment);
        let has_lamps = vertex_code::wants_lamps(fragment);
        let has_reflections = vertex_code::wants_reflections(fragment);
        let parts = [
            (has_shadows, "lightShadow", SHADOW),
            (has_lamps, "lampLight", LAMP),
            (has_reflections, "worldReflection", REFLECTION),
        ];
        // the code of the engine always compiles
        let parts = parts
            .into_iter()
            .filter(|(wanted, ..)| *wanted)
            .filter_map(|(_, name, code)| compile(name, ShaderType::Fragment, code).ok());

        let id = unsafe {
            let id = gl::CreateProgram();
            gl::AttachShader(id, vertex_id);
            gl::AttachShader(id, fragment_id);
            for part in parts {
                gl::AttachShader(id, part);
                gl::DeleteShader(part);
            }
            gl::LinkProgram(id);
            gl::DeleteShader(vertex_id);
            gl::DeleteShader(fragment_id);
            id
        };
        // from here on dropping it deletes the program
        let program = Self { id, uniforms: Uniform::new(id) };

        let mut linked = 0;
        unsafe { gl::GetProgramiv(id, gl::LINK_STATUS, &mut linked) };
        if linked == 0 {
            let log = read_log(id, gl::GetProgramiv, gl::GetProgramInfoLog);
            return Err(EngineError::ShaderLink { name: name.to_string(), log });
        }
        if has_shadows || has_lamps || has_reflections {
            program.set_engine_slots();
        }
        Ok(program)
    }

    /// Two kinds of textures in the same slot are an error, also when the shadows are off.
    fn set_engine_slots(&self) {
        let mut before = 0;
        unsafe { gl::GetIntegerv(gl::CURRENT_PROGRAM, &mut before) };
        self.bind();
        for kind in ShadowKind::ALL {
            if self.uniforms.has_uniform(kind.uniform()) {
                self.uniforms.set_int(kind.uniform(), kind.slot() as i32);
            }
        }
        for index in 0..PROBES {
            let name = format!("_Probe{index}");
            if self.uniforms.has_uniform(&name) {
                self.uniforms.set_int(&name, probe_slot(index) as i32);
            }
        }
        unsafe { gl::UseProgram(before as u32) };
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn bind(&self) {
        unsafe { gl::UseProgram(self.id) }
    }

    pub fn uniforms(&self) -> &Uniform {
        &self.uniforms
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        unsafe { gl::DeleteProgram(self.id) }
    }
}

pub struct Shader {
    name: String,
    program: Program,
    /// The code that draws many objects at once. None when the shader does not allow it.
    instanced_code: Option<(String, String)>,
    /// Made when it is used the first time.
    instanced: OnceCell<Option<Program>>,
    keeps_shape: bool,
    has_holes: bool,
    uniforms_parsed: BTreeMap<String, UniformData>,
    error: Option<String>,
    blend: Blend,
}

/// Shows that something is wrong, as in Unity.
const PINK_VERTEX: &str = "#version 330 core
layout(location = 0) in vec3 aPos;
uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;
void main() { gl_Position = projection * view * model * vec4(aPos, 1.0); }";
const PINK_FRAGMENT: &str = "#version 330 core
out vec4 FragColor;
void main() { FragColor = vec4(1.0, 0.0, 1.0, 1.0); }";

impl Shader {
    /// One file with a `#vertex` part followed by a `#fragment` part.
    pub fn from_file(name: &str, path: impl AsRef<Path>) -> Result<Self, EngineError> {
        let path = asset_path(path);
        let source = read_source(&path)?;
        Self::from_parts(name, &path, &source)
    }

    /// Like `from_file`, but a mistake in the code gives a pink shader with an `error`.
    /// It keeps the uniforms, so a material does not lose its values.
    pub fn from_file_or_pink(name: &str, path: &Path) -> Result<Self, EngineError> {
        let bytes = std::fs::read(path)
            .map_err(|source| EngineError::File { path: path.to_path_buf(), source })?;
        let source = String::from_utf8_lossy(&bytes);
        Self::from_parts(name, path, &source).or_else(|e| {
            let mut shader = Self::from_source(name, PINK_VERTEX, PINK_FRAGMENT)?;
            shader.uniforms_parsed = parse_uniforms(&source);
            shader.error = Some(e.to_string());
            Ok(shader)
        })
    }

    fn from_parts(name: &str, path: &Path, source: &str) -> Result<Self, EngineError> {
        let (vertex, fragment) = split_parts(source)
            .map_err(|reason| EngineError::ShaderFormat { path: path.to_path_buf(), reason })?;
        let (vertex, fragment) = (add_included(&vertex, 0)?, add_included(&fragment, 0)?);
        let blend = read_blend(source)
            .map_err(|reason| EngineError::ShaderFormat { path: path.to_path_buf(), reason })?;
        let mut shader = Self::from_source(name, &vertex, &fragment)?;
        shader.blend = blend;
        Ok(shader)
    }

    pub fn from_files(
        name: &str,
        vertex: impl AsRef<Path>,
        fragment: impl AsRef<Path>,
    ) -> Result<Self, EngineError> {
        let vertex = read_source(&asset_path(vertex))?;
        let fragment = read_source(&asset_path(fragment))?;
        Self::from_source(name, &vertex, &fragment)
    }

    pub fn from_source(name: &str, vertex: &str, fragment: &str) -> Result<Self, EngineError> {
        Ok(Self {
            name: name.to_string(),
            program: Program::new(name, vertex, fragment)?,
            instanced_code: vertex_code::instanced(vertex, fragment)
                .map(|vertex| (vertex, fragment.to_string())),
            instanced: OnceCell::new(),
            keeps_shape: vertex_code::keeps_shape(vertex),
            has_holes: vertex_code::has_holes(fragment),
            uniforms_parsed: parse_uniforms(&format!("{vertex}\n{fragment}")),
            error: None,
            blend: Blend::Opaque,
        })
    }

    pub fn bind(&self) {
        self.program.bind();
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// What is wrong with its file, when it is pink.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn blend(&self) -> Blend {
        self.blend
    }

    pub(crate) fn program(&self) -> &Program {
        &self.program
    }

    /// Reads `model` for each object from a buffer. None when the code does not allow it.
    pub(crate) fn instanced(&self) -> Option<&Program> {
        let program = self.instanced.get_or_init(|| {
            let (vertex, fragment) = self.instanced_code.as_ref()?;
            // the objects are then drawn one by one
            Program::new(&self.name, vertex, fragment).ok()
        });
        program.as_ref()
    }

    /// False when it can move vertices out of the box of the mesh, such as waves.
    pub(crate) fn keeps_shape(&self) -> bool {
        self.keeps_shape
    }

    /// True when it can leave out pixels, such as the space between leaves.
    pub(crate) fn has_holes(&self) -> bool {
        self.has_holes
    }

    pub fn uniforms(&self) -> &Uniform {
        &self.program.uniforms
    }

    pub fn has_uniform(&self, name: &str) -> bool {
        self.program.uniforms.has_uniform(name)
    }

    pub fn uniforms_parsed(&self) -> &BTreeMap<String, UniformData> {
        &self.uniforms_parsed
    }
}

/// The name in a line such as `#include "Shaders/Sky.glsl"`.
fn included_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix("#include")?.trim().strip_prefix('"')?.strip_suffix('"')
}

/// The names of the files that this code includes.
pub fn included_names(code: &str) -> Vec<String> {
    code.lines().filter_map(included_name).map(str::to_string).collect()
}

/// The files that a shader file includes, also the ones inside of those.
pub(crate) fn included_files(path: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut waiting = vec![path.to_path_buf()];
    while let Some(file) = waiting.pop() {
        let bytes = std::fs::read(file).unwrap_or_default();
        for name in included_names(&String::from_utf8_lossy(&bytes)) {
            let file = asset_file(&name);
            if !found.contains(&file) {
                waiting.push(file.clone());
                found.push(file);
            }
        }
    }
    found
}

/// Puts the code of the included files in the place of their lines. Their names count from the
/// assets folder.
fn add_included(code: &str, depth: usize) -> Result<String, EngineError> {
    /// Two files that include each other would never end.
    const DEEPEST: usize = 8;
    if !code.contains("#include") || depth == DEEPEST {
        return Ok(code.to_string());
    }
    let mut result = String::with_capacity(code.len());
    let mut number = 1;
    for line in code.lines() {
        if let Some(start) = line.strip_prefix("#line ") {
            number = start.trim().parse::<usize>().unwrap_or(1) - 1;
        }
        if let Some(name) = included_name(line) {
            let included = read_source(&asset_file(name))?;
            result.push_str("#line 1\n");
            result.push_str(&add_included(&included, depth + 1)?);
            result.push_str(&format!("\n#line {}\n", number + 1));
        } else {
            result.push_str(line);
            result.push('\n');
        }
        number += 1;
    }
    Ok(result.trim_end().to_string())
}

fn read_blend(source: &str) -> Result<Blend, &'static str> {
    let header = source.split("#vertex").next().unwrap_or_default();
    let Some(mode) = header.lines().find_map(|line| line.trim().strip_prefix("#blend")) else {
        return Ok(Blend::Opaque);
    };
    match mode.trim() {
        "alpha" => Ok(Blend::Alpha),
        "add" => Ok(Blend::Add),
        _ => Err("#blend must be alpha or add"),
    }
}

/// The vertex and the fragment code of one file.
fn split_parts(source: &str) -> Result<(String, String), &'static str> {
    let (vertex, fragment) = source.split_once("#fragment").ok_or("missing #fragment section")?;
    let vertex = vertex.split_once("#vertex").map_or(vertex, |(_, code)| code);
    if vertex.trim().is_empty() || fragment.trim().is_empty() {
        return Err("missing vertex or fragment code");
    }
    let line_of = |part: &str| {
        let start = part.as_ptr() as usize - source.as_ptr() as usize;
        source[..start].matches('\n').count() + 1
    };
    Ok((number_lines(vertex, line_of(vertex)), number_lines(fragment, line_of(fragment))))
}

/// The errors of the driver then have the line numbers of the file.
fn number_lines(part: &str, first_line: usize) -> String {
    let mut code = String::new();
    for (index, line) in part.lines().enumerate() {
        code.push_str(line);
        code.push('\n');
        if line.trim_start().starts_with("#version") {
            code.push_str(&format!("#line {}\n", first_line + index + 1));
        }
    }
    code.trim().to_string()
}

fn read_source(path: &Path) -> Result<String, EngineError> {
    std::fs::read_to_string(path)
        .map_err(|source| EngineError::File { path: path.to_path_buf(), source })
}

fn compile(name: &str, shader_type: ShaderType, source: &str) -> Result<u32, EngineError> {
    let mut compiled = 0;
    let id = unsafe {
        let id = gl::CreateShader(shader_type as u32);
        gl::ShaderSource(id, 1, &source.as_ptr().cast(), &(source.len() as i32));
        gl::CompileShader(id);
        gl::GetShaderiv(id, gl::COMPILE_STATUS, &mut compiled);
        id
    };
    if compiled != 0 {
        return Ok(id);
    }

    let log = read_log(id, gl::GetShaderiv, gl::GetShaderInfoLog);
    unsafe { gl::DeleteShader(id) };
    Err(EngineError::ShaderCompile { name: name.to_string(), stage: shader_type.name(), log })
}

fn read_log(
    id: u32,
    get_value: unsafe fn(u32, u32, *mut i32),
    get_log: unsafe fn(u32, i32, *mut i32, *mut i8),
) -> String {
    let mut length = 0;
    unsafe { get_value(id, gl::INFO_LOG_LENGTH, &mut length) };
    let mut log = vec![0u8; length.max(0) as usize];
    unsafe { get_log(id, length, &mut length, log.as_mut_ptr().cast()) };
    log.truncate(length.max(0) as usize);
    String::from_utf8_lossy(&log).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_know_their_lines_in_the_file() {
        let source = "// water\n#vertex\n#version 330 core\nA\n#fragment\n\n#version 330 core\nB\n";
        let (vertex, fragment) = split_parts(source).unwrap();
        assert_eq!(vertex, "#version 330 core\n#line 4\nA");
        assert_eq!(fragment, "#version 330 core\n#line 8\nB");
        assert!(split_parts("#vertex\nA").is_err());
        assert!(split_parts("#vertex\n#fragment\nB").is_err());
        assert!(split_parts(crate::shader::TEMPLATE).is_ok());
    }

    #[test]
    fn included_code_keeps_the_line_numbers() {
        assert_eq!(included_name("  #include \"Shaders/Sky.glsl\" "), Some("Shaders/Sky.glsl"));
        assert_eq!(included_name("#include Sky"), None);
        assert_eq!(included_name("// #include \"a\""), None);
        let code = "#version 330 core\n#line 4\nA\nB";
        assert_eq!(add_included(code, 0).unwrap(), code);
        assert!(add_included("#include \"Shaders/not_there.glsl\"", 0).is_err());
    }

    #[test]
    fn blend_is_read_above_the_code() {
        assert_eq!(read_blend("// water\n#blend alpha\n\n#vertex\nA"), Ok(Blend::Alpha));
        assert_eq!(read_blend("#blend add\r\n#vertex\r\nA"), Ok(Blend::Add));
        assert_eq!(read_blend("#vertex\nA\n#blend add"), Ok(Blend::Opaque));
        assert!(read_blend("#blend glass\n#vertex").is_err());
    }
}
