use std::rc::Rc;

use super::PortalViews;
use crate::EngineContext;
use crate::camera::{Camera, ECamera};
use crate::ecs::Scene;
use crate::render::{FrameBuffer, Moment, ScenePicture, SunSpot};
use crate::texture::Texture;

/// The finished picture of one camera, with the portals it sees.
#[derive(Default)]
pub struct CameraView {
    picture: ScenePicture,
    portals: PortalViews,
}

impl CameraView {
    /// `size` is the place on the screen in pixels.
    /// None when the graphics card can not make the picture.
    pub fn draw(
        &mut self,
        scene: &mut Scene,
        camera: &mut ECamera,
        engine: &mut EngineContext,
        size: (u32, u32),
    ) -> Option<Rc<Texture>> {
        camera.set_aspect(size.0 as f32 / size.1.max(1) as f32);
        let pixels = engine.graphics.picture_size(size);
        self.portals.prepare(scene, camera, engine, pixels);
        let effects = scene.effects;
        let to_sun = scene.light.source().normalize_or_zero().extend(0.0);
        let place = camera.projection_matrix() * camera.view_matrix() * to_sun;
        let sun = SunSpot::new(place).filter(|_| scene.light.enabled && !camera.is_orthographic());
        let moment = Moment { sun, time: engine.time.total() };
        let picture = self.picture.draw(engine, size, &effects, moment, |engine, aspect| {
            scene.render_from(camera, engine, aspect);
        });
        scene.portal_pictures.clear();
        picture
    }

    pub(super) fn finished(&self) -> Option<&FrameBuffer> {
        self.picture.finished()
    }
}
