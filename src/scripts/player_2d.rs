use glam::Vec2;

use VOID::component::{Behaviour, ScriptContext};
use VOID::core::KeyCode;
use VOID::physics::Rigidbody2D;
use VOID::sprite::SpriteRender;

/// From the middle of the player to its feet, and a little more.
const GROUND_DISTANCE: f32 = 0.55;
/// Both feet can stand on something.
const FEET: [f32; 2] = [-0.4, 0.4];

/// Walks with A and D or the arrow keys, and jumps with Space. The camera follows it.
#[derive(Behaviour)]
pub struct Player2d {
    pub speed: f32,
    pub jump: f32,
}

impl Default for Player2d {
    fn default() -> Self {
        Self { speed: 6.0, jump: 7.0 }
    }
}

impl Behaviour for Player2d {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let input = &ctx.engine.input;
        let is_down = |keys: [KeyCode; 2]| keys.into_iter().any(|key| input.is_key_down(key));
        let right = is_down([KeyCode::D, KeyCode::Right]);
        let left = is_down([KeyCode::A, KeyCode::Left]);
        let jumps = input.is_key_pressed(KeyCode::Space) && self.is_on_ground(ctx);

        if left != right
            && let Some(sprite) = ctx.get_component_mut::<SpriteRender>()
        {
            sprite.flip_x = left;
        }
        if let Some(body) = ctx.get_component_mut::<Rigidbody2D>() {
            body.velocity.x = (f32::from(right) - f32::from(left)) * self.speed;
            if jumps {
                body.velocity.y = self.jump;
            }
        }

        let position = ctx.transform().position;
        let camera = &mut ctx.scene.camera.transform.position;
        // slower when it is near, so it looks smooth
        let part = 1.0 - (-5.0 * ctx.engine.time.delta()).exp();
        *camera = camera.lerp(position.with_z(camera.z), part);
    }
}

impl Player2d {
    fn is_on_ground(&self, ctx: &ScriptContext) -> bool {
        let position = ctx.scene.transform(ctx.object).world_matrix().w_axis.truncate().truncate();
        FEET.into_iter().any(|x| {
            let from = position + Vec2::X * x;
            let down = Vec2::NEG_Y;
            ctx.scene.physics_2d.raycast(from, down, GROUND_DISTANCE, Some(ctx.object)).is_some()
        })
    }
}
