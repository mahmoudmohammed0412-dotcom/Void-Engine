use std::rc::Rc;

use glam::Vec3;

use VOID::component::{Behaviour, Material, ScriptContext};
use VOID::shader::Shader;

/// Gives its object the wave shader.
#[derive(Default, Behaviour)]
pub struct TestNewMaterial;

impl Behaviour for TestNewMaterial {
    fn start(&mut self, ctx: &mut ScriptContext) {
        let shader = match Shader::from_file("waver", "ShadersFiles/funtest/wavVertex") {
            Ok(shader) => shader,
            Err(e) => {
                error!("{e}");
                return;
            }
        };
        let mut material = Material::new(Rc::new(shader));
        material.set_uniform("amplitude", 0.3);
        material.set_uniform("frequency", 0.5);
        material.set_uniform("isDirectional", true);
        material.set_uniform("hasLight", true);
        material.set_uniform("ambientColor", Vec3::new(0.15, 0.15, 0.2));
        material.set_uniform("hasColor", true);
        ctx.add_component(material);
    }
}
