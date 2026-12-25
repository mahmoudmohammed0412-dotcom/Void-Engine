use VOID::component::{Behaviour, ScriptContext};

#[derive(Default, Behaviour)]
pub struct ElFathy;

impl Behaviour for ElFathy {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.transform().position.x = 9.0;
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        let (time, delta) = (ctx.engine.time.total(), ctx.engine.time.delta());
        let transform = ctx.transform();
        transform.position.y = (time * 3.0).sin() * 0.8;
        transform.rotation.y += 40.0 * delta;
    }
}
