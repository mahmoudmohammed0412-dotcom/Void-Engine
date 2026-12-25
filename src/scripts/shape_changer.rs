use VOID::component::{Behaviour, Mesh, ScriptContext};
use VOID::core::KeyCode;
use VOID::geometry::{CapsuleGeo, CubeGeo, SphereGeo};

/// Changes the mesh of its object when P is pressed.
#[derive(Behaviour)]
pub struct ShapeChanger {
    meshes: [Mesh; 3],
    index: usize,
}

impl Default for ShapeChanger {
    fn default() -> Self {
        let meshes = [
            Mesh::new(&SphereGeo::new(1.0, 30, 30)),
            Mesh::new(&CubeGeo),
            Mesh::new(&CapsuleGeo::new(1.0, 2.0, 30, 30)),
        ];
        Self { meshes, index: 0 }
    }
}

impl Behaviour for ShapeChanger {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.add_component(self.meshes[self.index].clone());
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        if ctx.engine.input.is_key_pressed(KeyCode::P) {
            self.index = (self.index + 1) % self.meshes.len();
            ctx.add_component(self.meshes[self.index].clone());
        }
    }
}
