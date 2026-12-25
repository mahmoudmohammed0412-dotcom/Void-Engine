use glam::Vec3;

use VOID::component::{Behaviour, ObjectRef, ScriptContext};

/// Moves its object to another one. Drag that object on Target in the Inspector.
#[derive(Behaviour)]
pub struct Follow {
    pub target: ObjectRef,
    /// From the target.
    pub offset: Vec3,
    pub speed: f32,
}

impl Default for Follow {
    fn default() -> Self {
        Self { target: ObjectRef::default(), offset: Vec3::new(0.0, 1.5, 0.0), speed: 3.0 }
    }
}

impl Behaviour for Follow {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let Some(target) = self.target.get(ctx.scene) else { return };
        let goal = ctx.scene.transform(target).world_matrix().w_axis.truncate() + self.offset;
        // the same speed at every frame rate
        let part = 1.0 - (-self.speed * ctx.engine.time.delta()).exp();
        let transform = ctx.transform();
        transform.position = transform.position.lerp(goal, part);
    }
}
