use std::any::TypeId;
use std::time::Instant;

use glam::{Mat4, Vec3};

use super::SystemBase;
use super::render_system::{begin_blend, end_blend};
use crate::EngineContext;
use crate::camera::{Frustum, Sight, WorldBox};
use crate::component::Transform;
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentListener, EngineObject};
use crate::profiler::{DrawCounts, Section};
use crate::shader::Blend;
use crate::sprite::{SpriteBatch, SpriteRender};

/// Sprites that are closer together than this are at the same depth.
const DEPTH_STEP: f32 = 1e-3;

/// Draws the sprites after everything else: by layer, then the farthest first, then in the order
/// they were created. Solid 3D objects still hide the sprites behind them.
#[derive(Default)]
pub struct SpriteSystem {
    /// Made for the first sprite, when there is a window. None inside when it failed.
    batch: Option<Option<SpriteBatch>>,
}

/// A lower value is drawn first.
fn order(sprite: &SpriteRender, matrix: &Mat4, eye: Vec3, front: Vec3) -> (i32, i64) {
    let depth = (matrix.w_axis.truncate() - eye).dot(front);
    (sprite.layer, -((depth / DEPTH_STEP).round() as i64))
}

fn is_shown(scene: &Scene, object: EngineObject) -> bool {
    scene.is_active(object)
        && scene.is_component_active(object, TypeId::of::<SpriteRender>())
        && scene.is_seen_by(object, &scene.camera)
}

impl SystemBase for SpriteSystem {
    fn render(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        if !scene.components().has_any::<SpriteRender>() {
            return;
        }
        let batch = self.batch.get_or_insert_with(|| {
            SpriteBatch::new().inspect_err(|e| report!(Error, "[Sprite] {e}")).ok()
        });
        let Some(batch) = batch else { return };

        let started = Instant::now();
        let globals = scene.shader_globals(ctx);
        let view_projection = globals.projection * globals.view;
        let (eye, front) = (globals.view_pos, scene.camera.front());
        let frustum = Frustum::new(view_projection);
        let mut counts = DrawCounts::default();
        let mut sprites = Vec::new();
        for (object, sprite) in scene.components_of::<SpriteRender>() {
            if !is_shown(scene, object) {
                continue;
            }
            let Some(transform) = scene.get_component::<Transform>(object) else { continue };
            let matrix = transform.world_matrix();
            let place = WorldBox::new(sprite.bounds(), &matrix);
            if !place.is_finite() || frustum.look(place) == Sight::Outside {
                counts.hidden += 1;
                continue;
            }
            sprites.push((order(sprite, &matrix, eye, front), object, sprite, matrix));
        }
        sprites.sort_unstable_by_key(|(order, object, ..)| (*order, *object));
        for (_, _, sprite, matrix) in &sprites {
            batch.add(sprite, matrix, &ctx.camera_pictures);
        }

        if !sprites.is_empty() {
            let sharpness = ctx.graphics.sharpness(&ctx.graphics_limits);
            begin_blend(Blend::Alpha);
            counts.draw_calls = batch.draw(&(globals.drawn_projection * globals.view), sharpness);
            end_blend();
        }
        counts.objects = sprites.len();
        counts.triangles = sprites.len() * 2;
        ctx.profiler.add_counts(counts);
        ctx.profiler.add(Section::Drawing, started);
    }
}

impl ComponentListener for SpriteSystem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_more_important_than_the_depth() {
        let at = |layer, x: f32, z: f32| {
            let sprite = SpriteRender { layer, ..Default::default() };
            let matrix = Mat4::from_translation(Vec3::new(x, 0.0, z));
            order(&sprite, &matrix, Vec3::Z * 10.0, Vec3::NEG_Z)
        };
        assert!(at(0, 0.0, 5.0) < at(1, 0.0, -5.0));
        assert!(at(0, 0.0, -5.0) < at(0, 0.0, 5.0));
        // then the order of the objects decides
        assert_eq!(at(0, -8.0, 0.0), at(0, 3.0, 0.00001));
    }
}
