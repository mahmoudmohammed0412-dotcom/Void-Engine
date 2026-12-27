use std::any::TypeId;
use std::time::Instant;

use glam::{Mat4, Vec3};

use super::SystemBase;
use super::render_system::{begin_blend, end_blend};
use crate::camera::{Frustum, Sight, WorldBox};
use crate::component::{Component, Transform};
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentListener, EngineObject};
use crate::particle::{ParticleBatch, ParticleBlend, ParticleSystem, ParticleView};
use crate::profiler::{DrawCounts, Section};
use crate::shader::Blend;
use crate::sprite::{PictureFiles, SpriteBatch, SpriteRender};
use crate::{EngineContext, EngineError};

/// Sprites that are closer together than this are at the same depth.
const DEPTH_STEP: f32 = 1e-3;

/// What is drawn on a layer.
#[derive(Clone, Copy)]
enum Item<'a> {
    /// And how solid an effect shows it.
    Sprite(&'a SpriteRender, f32),
    Particles(&'a ParticleSystem),
}

struct Batches {
    sprites: SpriteBatch,
    particles: ParticleBatch,
    pictures: PictureFiles,
}

/// Draws the sprites and the particles after everything else: by layer, then the farthest first,
/// then in the order they were created. Solid 3D objects still hide what is behind them.
#[derive(Default)]
pub struct SpriteSystem {
    /// Made for the first sprite, when there is a window. None inside when it failed.
    batches: Option<Option<Batches>>,
}

impl Batches {
    fn new() -> Result<Self, EngineError> {
        Ok(Self {
            sprites: SpriteBatch::new()?,
            particles: ParticleBatch::new()?,
            pictures: PictureFiles::default(),
        })
    }

    /// Returns the number of draw calls.
    fn draw_sprites(&mut self, view_projection: &Mat4, sharpness: u32) -> usize {
        if self.sprites.is_empty() {
            return 0;
        }
        begin_blend(Blend::Alpha);
        let draw_calls = self.sprites.draw(view_projection, sharpness);
        end_blend();
        draw_calls
    }

    /// The items come from the back to the front. Returns the number of draw calls.
    fn draw(&mut self, items: &[(Item, Mat4)], view: &ParticleView, ctx: &EngineContext) -> usize {
        let sharpness = ctx.graphics.sharpness(&ctx.graphics_limits);
        let cameras = &ctx.camera_pictures;
        let mut draw_calls = 0;
        for (item, matrix) in items {
            match item {
                Item::Sprite(sprite, strength) => {
                    let file = sprite.texture.as_deref();
                    let texture =
                        file.and_then(|file| self.pictures.get(file, sprite.pixel_art, cameras));
                    self.sprites.add(sprite, matrix, *strength, texture);
                }
                Item::Particles(system) => {
                    draw_calls += self.draw_sprites(&view.view_projection, sharpness);
                    let file = system.texture.as_deref();
                    let texture =
                        file.and_then(|file| self.pictures.get(file, system.pixel_art, cameras));
                    begin_blend(match system.blend {
                        ParticleBlend::Normal => Blend::Alpha,
                        ParticleBlend::Add => Blend::Add,
                    });
                    self.particles.draw(system, matrix, view, texture, sharpness);
                    end_blend();
                    draw_calls += 1;
                }
            }
        }
        draw_calls + self.draw_sprites(&view.view_projection, sharpness)
    }
}

/// A lower value is drawn first.
fn order(layer: i32, matrix: &Mat4, eye: Vec3, front: Vec3) -> (i32, i64) {
    let depth = (matrix.w_axis.truncate() - eye).dot(front);
    (layer, -((depth / DEPTH_STEP).round() as i64))
}

fn is_shown<T: Component>(scene: &Scene, object: EngineObject) -> bool {
    scene.is_active(object)
        && scene.is_component_active(object, TypeId::of::<T>())
        && scene.is_seen_by(object, &scene.camera)
}

impl SystemBase for SpriteSystem {
    fn render(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        if !scene.has_any::<SpriteRender>() && !scene.has_any::<ParticleSystem>() {
            return;
        }
        let batches = self.batches.get_or_insert_with(|| {
            Batches::new().inspect_err(|e| report!(Error, "[Sprite] {e}")).ok()
        });
        let Some(batches) = batches else { return };

        let started = Instant::now();
        let globals = scene.shader_globals(ctx);
        let (eye, front) = (globals.view_pos, scene.camera.front());
        let frustum = Frustum::new(globals.projection * globals.view);
        let is_seen = |place: WorldBox| place.is_finite() && frustum.look(place) != Sight::Outside;
        let mut counts = DrawCounts::default();
        let mut found = Vec::new();
        for (object, sprite) in scene.components_of::<SpriteRender>() {
            let look = scene.effect_look(object);
            if !look.shown || !is_shown::<SpriteRender>(scene, object) {
                continue;
            }
            let Some(transform) = scene.get_component::<Transform>(object) else { continue };
            let mut matrix = transform.world_matrix();
            if look.scale != 1.0 {
                matrix *= Mat4::from_scale(Vec3::splat(look.scale));
            }
            if !is_seen(WorldBox::new(sprite.bounds(), &matrix)) {
                counts.hidden += 1;
                continue;
            }
            let order = order(sprite.layer, &matrix, eye, front);
            counts.triangles += 2;
            found.push((order, object, (Item::Sprite(sprite, look.strength), matrix)));
        }
        for (object, system) in scene.components_of::<ParticleSystem>() {
            let Some(bounds) =
                system.live.bounds.filter(|_| is_shown::<ParticleSystem>(scene, object))
            else {
                continue;
            };
            let Some(transform) = scene.get_component::<Transform>(object) else { continue };
            let matrix = transform.world_matrix();
            let space = if system.local { matrix } else { Mat4::IDENTITY };
            if !is_seen(WorldBox::new(bounds, &space)) {
                counts.hidden += 1;
                continue;
            }
            let order = order(system.layer, &matrix, eye, front);
            counts.triangles += system.count() * 2;
            found.push((order, object, (Item::Particles(system), matrix)));
        }
        found.sort_by_key(|(order, object, _)| (*order, *object));
        let items: Vec<_> = found.into_iter().map(|(.., item)| item).collect();
        let view = ParticleView {
            view_projection: globals.drawn_projection * globals.view,
            right: scene.camera.right(),
            up: scene.camera.up(),
            front,
        };
        counts.draw_calls = batches.draw(&items, &view, ctx);
        counts.objects = items.len();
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
            let matrix = Mat4::from_translation(Vec3::new(x, 0.0, z));
            order(layer, &matrix, Vec3::Z * 10.0, Vec3::NEG_Z)
        };
        assert!(at(0, 0.0, 5.0) < at(1, 0.0, -5.0));
        assert!(at(0, 0.0, -5.0) < at(0, 0.0, 5.0));
        // then the order of the objects decides
        assert_eq!(at(0, -8.0, 0.0), at(0, 3.0, 0.00001));
    }
}
