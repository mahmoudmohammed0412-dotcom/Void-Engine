use std::collections::HashMap;
use std::rc::Rc;

use glam::Vec3;

use super::{CameraView, ScreenArea, screen_areas};
use crate::EngineContext;
use crate::camera::ECamera;
use crate::ecs::{EngineObject, Scene};
use crate::render::{FrameBuffer, clear_color};
use crate::texture::{Texture, TextureFormat};

/// The whole screen of the game, with the picture of every camera.
#[derive(Default)]
pub struct GameView {
    views: HashMap<Option<EngineObject>, CameraView>,
    /// Only when one camera does not fill the screen.
    screen: Option<FrameBuffer>,
    /// The graphics card could not do it, so it is not tried in every frame.
    failed: bool,
}

fn draw_area(
    view: &mut CameraView,
    scene: &mut Scene,
    area: &ScreenArea,
    engine: &mut EngineContext,
    size: (u32, u32),
) -> Option<Rc<Texture>> {
    if area.camera.is_some() {
        let mut camera = area.view_camera(scene)?;
        return view.draw(scene, &mut camera, engine, size);
    }
    let mut camera = std::mem::replace(&mut scene.camera, ECamera::new(1.0));
    let picture = view.draw(scene, &mut camera, engine, size);
    scene.camera = camera;
    picture
}

impl GameView {
    /// `size` is the place on the screen in pixels.
    /// None when the graphics card can not make the picture.
    pub fn draw(
        &mut self,
        scene: &mut Scene,
        engine: &mut EngineContext,
        size: (u32, u32),
    ) -> Option<Rc<Texture>> {
        // an editor can change the objects after the last update
        scene.sync_main_objects();
        let areas = screen_areas(scene);
        self.views.retain(|camera, _| areas.iter().any(|area| area.camera == *camera));
        if let [area] = &areas[..]
            && area.is_full()
        {
            self.screen = None;
            return draw_area(
                self.views.entry(area.camera).or_default(),
                scene,
                area,
                engine,
                size,
            );
        }

        self.make_screen(size);
        let screen = self.screen.as_ref()?;
        screen.fill(|| clear_color(Vec3::ZERO));
        for area in &areas {
            let [left, top, right, bottom] = area.pixels(size);
            if right <= left || bottom <= top {
                continue;
            }
            let view = self.views.entry(area.camera).or_default();
            draw_area(view, scene, area, engine, (right - left, bottom - top));
            if let Some(picture) = view.finished() {
                // OpenGL starts at the lower side
                picture.copy_to(screen, [left, size.1 - bottom, right, size.1 - top]);
            }
        }
        FrameBuffer::leave(engine.size());
        Some(screen.shared_color())
    }

    /// Fills the window with the last picture.
    pub fn show(&self, engine: &EngineContext) {
        let only = || self.views.values().next().and_then(CameraView::finished);
        if let Some(picture) = self.screen.as_ref().or_else(only) {
            picture.show(engine.size());
        }
    }

    fn make_screen(&mut self, size: (u32, u32)) {
        let fits = |screen: &FrameBuffer| screen.fits(size, 0, TextureFormat::Rgba8);
        if self.failed || self.screen.as_ref().is_some_and(fits) {
            return;
        }
        self.screen = None;
        match FrameBuffer::only_color(size.0, size.1, TextureFormat::Rgba8) {
            Ok(screen) => self.screen = Some(screen),
            Err(e) => {
                report!(Error, "{e}");
                self.failed = true;
            }
        }
    }
}
