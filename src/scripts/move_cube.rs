use VOID::component::{Behaviour, ScriptContext};

#[derive(Default, Behaviour)]
pub struct MoveCube;

impl Behaviour for MoveCube {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.transform().position.x = 5.0;
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        let wave = (ctx.engine.time.total() * 2.0).sin() * 0.5;
        let delta = ctx.engine.time.delta();
        let transform = ctx.transform();
        transform.position.y = wave;
        transform.rotation.y += 20.0 * delta;
        transform.scale.x = wave;
    }
}
