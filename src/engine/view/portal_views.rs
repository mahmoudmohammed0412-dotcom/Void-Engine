use std::any::TypeId;
use std::collections::{HashMap, HashSet};

use super::portal::{Portal, camera_behind};
use crate::EngineContext;
use crate::camera::{Camera, ECamera, Frustum, Sight, WorldBox};
use crate::component::{Material, Mesh, MeshRender};
use crate::ecs::{EngineObject, Scene};
use crate::render::FrameBuffer;
use crate::texture::TextureFormat;

/// How many portals behind each other show something.
const DEPTH: usize = 2;
/// The nearest ones. Each portal draws the scene one more time.
const MAX_PORTALS: usize = 4;

/// The pictures in the portals that one camera sees.
#[derive(Default)]
pub(crate) struct PortalViews {
    /// One for each portal and depth.
    buffers: HashMap<(EngineObject, usize), FrameBuffer>,
    used: HashSet<(EngineObject, usize)>,
    /// The graphics card could not do it, so it is not tried in every frame.
    failed: bool,
}

/// The portals in the picture, and where they lead.
fn visible_portals(scene: &Scene, camera: &ECamera) -> Vec<(EngineObject, EngineObject)> {
    let frustum = Frustum::new(camera.projection_matrix() * camera.view_matrix());
    let mut portals = Vec::new();
    for (object, _) in scene.components_of::<Portal>() {
        let Some(mesh) = scene.get_component::<Mesh>(object) else { continue };
        let is_drawn = scene.is_active(object)
            && scene.is_component_active(object, TypeId::of::<MeshRender>())
            && scene.get_component::<Material>(object).is_some()
            && scene.is_seen_by(object, camera);
        let Some(exit) = Portal::exit_of(scene, object).filter(|_| is_drawn) else { continue };
        let place = WorldBox::new(mesh.bounds(), &scene.transform(object).world_matrix());
        // the other side of the portal that this camera looks through
        let is_cut = camera.clip.is_some_and(|clip| {
            clip.dot(place.center.extend(1.0)) + place.half.dot(clip.truncate().abs()) < 0.0
        });
        if place.is_finite() && !is_cut && frustum.look(place) != Sight::Outside {
            portals.push((place.center.distance(camera.position()), object, exit));
        }
    }
    portals.sort_by(|a, b| a.0.total_cmp(&b.0));
    portals.truncate(MAX_PORTALS);
    portals.into_iter().map(|(_, object, exit)| (object, exit)).collect()
}

impl PortalViews {
    /// Draws the pictures in the portals. The scene has them until `portal_pictures` is empty.
    /// `size` is the one of the picture of this camera.
    pub fn prepare(
        &mut self,
        scene: &mut Scene,
        camera: &ECamera,
        engine: &mut EngineContext,
        size: (u32, u32),
    ) {
        self.used.clear();
        if scene.has_any::<Portal>() && !self.failed {
            self.draw(scene, camera, engine, size, 0);
        }
        let used = &self.used;
        self.buffers.retain(|key, _| used.contains(key));
    }

    fn draw(
        &mut self,
        scene: &mut Scene,
        camera: &ECamera,
        engine: &mut EngineContext,
        size: (u32, u32),
        depth: usize,
    ) {
        let mut pictures = HashMap::new();
        let portals = if depth < DEPTH { visible_portals(scene, camera) } else { Vec::new() };
        for (object, exit) in portals {
            let entry_place = scene.transform(object).world_matrix();
            let exit_place = scene.transform(exit).world_matrix();
            let behind = camera_behind(camera, &entry_place, &exit_place, exit);
            let Some(mut behind) = behind else { continue };
            self.draw(scene, &behind, engine, size, depth + 1);
            let Some(buffer) = self.buffer((object, depth), engine, size) else { break };
            let aspect = camera.aspect();
            buffer.render(engine.size(), || scene.render_from(&mut behind, &mut *engine, aspect));
            pictures.insert(object, buffer.shared_color());
        }
        scene.portal_pictures = pictures;
    }

    fn buffer(
        &mut self,
        key: (EngineObject, usize),
        engine: &EngineContext,
        size: (u32, u32),
    ) -> Option<&FrameBuffer> {
        let samples = engine.graphics.samples(&engine.graphics_limits);
        let format =
            if engine.graphics.hdr { TextureFormat::Rgba16F } else { TextureFormat::Rgba8 };
        self.used.insert(key);
        if !self.buffers.get(&key).is_some_and(|buffer| buffer.fits(size, samples, format)) {
            self.buffers.remove(&key);
            match FrameBuffer::with_format(size.0, size.1, samples, format) {
                Ok(buffer) => {
                    self.buffers.insert(key, buffer);
                }
                Err(e) => {
                    report!(Error, "[Portal] {e}");
                    self.failed = true;
                }
            }
        }
        self.buffers.get(&key)
    }
}
