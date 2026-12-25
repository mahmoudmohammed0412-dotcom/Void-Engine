use super::ShapeChanger;
use VOID::component::{Behaviour, ScriptContext};

/// A ShapeChanger that also moves up and down.
#[derive(Default, Behaviour)]
pub struct EcsTest {
    shape: ShapeChanger,
}

impl Behaviour for EcsTest {
    fn start(&mut self, ctx: &mut ScriptContext) {
        self.shape.start(ctx);
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        let time = ctx.engine.time.total();
        ctx.transform().position.y = (time * 3.0).sin() * 0.8;
        self.shape.update(ctx);
    }
}
