use glam::Vec3;

use VOID::component::{Behaviour, Material, Mesh, MeshRender, ScriptContext};
use VOID::geometry::SphereGeo;

/// Turns its object into a small sphere that follows the scene light.
#[derive(Default, Behaviour)]
pub struct LightFinder;

impl Behaviour for LightFinder {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.scene.attach_to_light(ctx.object);
        let mut material = Material::stander(ctx.engine);
        material.set_uniform("hasLight", true);
        material.set_uniform("ambientColor", Vec3::new(0.15, 0.15, 0.2));
        material.set_uniform("hasColor", true);
        material.set_uniform("isDirectional", true);
        ctx.add_component(material);
        ctx.add_component(Mesh::new(&SphereGeo::new(0.3, 30, 30)));
        ctx.add_component(MeshRender::default());
    }
}
