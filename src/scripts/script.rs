use glam::Vec3;

use VOID::component::{Behaviour, ScriptContext};

#[derive(Behaviour)]
pub struct Script {
    pub position: Vec3,
    #[hide]
    pub speed: i32,
    #[show]
    rotation: Vec3,
    pub rotation_speed: f32,
    pub abdo: i32,
    pub r#box: bool,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            speed: 5,
            rotation: Vec3::ZERO,
            rotation_speed: 5.0,
            abdo: 5,
            r#box: false,
        }
    }
}

impl Behaviour for Script {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.transform().position.x = -5.0;
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        let time = ctx.engine.time.total();
        ctx.transform().position.y = (time * 2.0).sin() * 0.5;
    }
}
