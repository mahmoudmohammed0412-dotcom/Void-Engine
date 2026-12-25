use glam::Vec3;

use VOID::component::{Behaviour, ScriptContext};
use VOID::core::KeyCode;
use VOID::physics::Rigidbody;

/// How far below the object the ground can be for a jump.
const GROUND_DISTANCE: f32 = 0.7;

/// Pushes a Rigidbody with the arrow keys, and jumps with Space.
#[derive(Behaviour)]
pub struct BallControl {
    pub force: f32,
    pub jump: f32,
}

impl Default for BallControl {
    fn default() -> Self {
        Self { force: 10.0, jump: 5.0 }
    }
}

impl Behaviour for BallControl {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let mut push = Vec3::ZERO;
        for (key, direction) in [
            (KeyCode::Left, Vec3::NEG_X),
            (KeyCode::Right, Vec3::X),
            (KeyCode::Up, Vec3::NEG_Z),
            (KeyCode::Down, Vec3::Z),
        ] {
            if ctx.engine.input.is_key_down(key) {
                push += direction;
            }
        }
        let jumps = ctx.engine.input.is_key_pressed(KeyCode::Space) && self.is_on_ground(ctx);

        let Some(body) = ctx.get_component_mut::<Rigidbody>() else { return };
        body.add_force(push.normalize_or_zero() * self.force);
        if jumps {
            body.add_impulse(Vec3::Y * self.jump * body.mass);
        }
    }
}

impl BallControl {
    fn is_on_ground(&self, ctx: &mut ScriptContext) -> bool {
        let position = ctx.transform().world_matrix().w_axis.truncate();
        let ray =
            ctx.scene.physics.raycast(position, Vec3::NEG_Y, GROUND_DISTANCE, Some(ctx.object));
        ray.is_some()
    }
}
