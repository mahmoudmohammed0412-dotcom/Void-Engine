use glam::Vec3;

use VOID::component::{Behaviour, ScriptContext};
use VOID::core::KeyCode;

const MOVE_SPEED: f32 = 12.0;
const TURN_SPEED: f32 = 600.0;

/// Moves the object with X Z C V and turns it with E Q.
#[derive(Default, Behaviour)]
pub struct MoveMent;

impl Behaviour for MoveMent {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let delta = ctx.engine.time.delta();
        for (key, movement, turn) in [
            (KeyCode::X, Vec3::X, 0.0),
            (KeyCode::Z, Vec3::NEG_X, 0.0),
            (KeyCode::C, Vec3::Z, 0.0),
            (KeyCode::V, Vec3::NEG_Z, 0.0),
            (KeyCode::E, Vec3::ZERO, 1.0),
            (KeyCode::Q, Vec3::ZERO, -1.0),
        ] {
            if ctx.engine.input.is_key_down(key) {
                let transform = ctx.transform();
                transform.position += movement * MOVE_SPEED * delta;
                transform.rotation.y += turn * TURN_SPEED * delta;
            }
        }
    }
}
