use std::collections::BTreeMap;
use std::rc::Rc;

use super::Shader;
use crate::EngineError;

const STANDER: [&str; 2] = ["ShadersFiles/StanderVertex", "ShadersFiles/StanderFrag"];
/// Name and file of the other built-in shaders.
const BUILT_IN: [(&str, &str); 4] = [
    ("StanderPBR", "ShadersFiles/StanderShader"),
    ("Lit", "ShadersFiles/LitShader"),
    ("Reflect", "ShadersFiles/ReflectShader"),
    ("Wave", "ShadersFiles/funtest/wavVertex"),
];

/// Every shared shader, by name.
pub struct ShaderManager {
    shaders: BTreeMap<String, Rc<Shader>>,
}

impl ShaderManager {
    pub(crate) fn empty() -> Self {
        Self { shaders: BTreeMap::new() }
    }

    pub(crate) fn new() -> Result<Self, EngineError> {
        let mut manager = Self::empty();
        let [vertex, fragment] = STANDER;
        manager.add_shader(Shader::from_files("Stander", vertex, fragment)?);
        for (name, file) in BUILT_IN {
            manager.add_shader(Shader::from_file(name, file)?);
        }
        Ok(manager)
    }

    /// The files that every game needs to start.
    pub fn files() -> impl Iterator<Item = &'static str> {
        STANDER.into_iter().chain(BUILT_IN.map(|(_, file)| file))
    }

    /// Keeps the first shader when the name is already used, and returns the kept one.
    pub fn add_shader(&mut self, shader: Shader) -> Rc<Shader> {
        self.shaders.entry(shader.name().to_string()).or_insert_with(|| Rc::new(shader)).clone()
    }

    /// For a file that changed. A material keeps the old one until `set_shader`.
    pub fn replace_shader(&mut self, shader: Shader) -> Rc<Shader> {
        let shader = Rc::new(shader);
        self.shaders.insert(shader.name().to_string(), shader.clone());
        shader
    }

    /// Its file was renamed or deleted. The materials that use it keep it.
    pub fn remove_shader(&mut self, name: &str) {
        self.shaders.remove(name);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Rc<Shader>> {
        self.shaders.values()
    }

    /// Panics when the name was never added: that is a mistake in the code, not in the data.
    pub fn get_shader(&self, name: &str) -> Rc<Shader> {
        match self.shaders.get(name) {
            Some(shader) => shader.clone(),
            None => panic!("Shader with name {name} not found"),
        }
    }
}
