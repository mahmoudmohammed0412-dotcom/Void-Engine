use std::any::TypeId;
use std::collections::HashMap;

use super::PortalViews;
use super::probe_views::ProbeViews;
use crate::EngineContext;
use crate::camera::{ViewCamera, ViewTarget};
use crate::ecs::{EngineObject, Scene};
use crate::render::FrameBuffer;
use crate::texture::TextureFormat;

#[derive(Default)]
struct TextureView {
    buffer: Option<FrameBuffer>,
    portals: PortalViews,
    failed: bool,
}

/// Draws the cameras that show in a texture, such as a mirror or a screen in the world, and the
/// pictures of the reflection probes.
#[derive(Default)]
pub struct TextureViews {
    views: HashMap<EngineObject, TextureView>,
    probes: ProbeViews,
}

impl TextureViews {
    /// Call it once per frame, before the pictures on the screen.
    pub fn update(&mut self, scene: &mut Scene, engine: &mut EngineContext) {
        self.probes.update(scene, engine);
        let cameras: Vec<_> = scene
            .components_of::<ViewCamera>()
            .filter(|(object, camera)| {
                camera.target == ViewTarget::Texture
                    && scene.is_active(*object)
                    && scene.is_component_active(*object, TypeId::of::<ViewCamera>())
            })
            .map(|(object, camera)| (object, camera.clone()))
            .collect();
        self.views.retain(|object, _| cameras.iter().any(|(other, _)| other == object));
        for (object, data) in cameras {
            let Some(texture) = engine.camera_pictures.used(&data.texture) else { continue };
            let camera = data.camera(&scene.transform(object).world_matrix());
            let Some(mut camera) = camera else { continue };
            let size = data.texture_size();
            let view = self.views.entry(object).or_default();
            view.make_buffer(engine, size);
            let Some(buffer) = &view.buffer else { continue };
            let aspect = size.0 as f32 / size.1 as f32;
            camera.set_aspect(aspect);
            view.portals.prepare(scene, &camera, engine, size);
            // not into the texture itself, because the scene can show it
            buffer.render(engine.size(), || scene.render_from(&mut camera, &mut *engine, aspect));
            scene.portal_pictures.clear();
            buffer.copy_to_texture(&texture);
        }
    }
}

impl TextureView {
    fn make_buffer(&mut self, engine: &EngineContext, size: (u32, u32)) {
        let samples = engine.graphics.samples(&engine.graphics_limits);
        let format =
            if engine.graphics.hdr { TextureFormat::Rgba16F } else { TextureFormat::Rgba8 };
        let fits = |buffer: &FrameBuffer| buffer.fits(size, samples, format);
        if self.failed || self.buffer.as_ref().is_some_and(fits) {
            return;
        }
        self.buffer = None;
        match FrameBuffer::with_format(size.0, size.1, samples, format) {
            Ok(buffer) => self.buffer = Some(buffer),
            Err(e) => {
                report!(Error, "[Camera] {e}");
                self.failed = true;
            }
        }
    }
}
