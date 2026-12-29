use std::any::TypeId;
use std::collections::HashMap;
use std::rc::Rc;

use glam::{Mat4, Vec3};

use crate::EngineContext;
use crate::camera::ECamera;
use crate::ecs::{EngineObject, Scene};
use crate::render::{CubePicture, ReflectionProbe};

/// A finished picture for the shaders.
#[derive(Clone)]
pub(crate) struct ProbeLight {
    pub picture: Rc<CubePicture>,
    pub place: Vec3,
    pub to_box: Mat4,
    pub probe: ReflectionProbe,
}

impl ProbeLight {
    /// The space inside the box. In two boxes, the smaller one is the better one.
    pub fn space(&self) -> f32 {
        1.0 / self.to_box.determinant().abs()
    }

    /// How far a place is from the box. 0 is inside.
    pub fn distance(&self, place: Vec3) -> f32 {
        let inside = self.to_box.transform_point3(place).clamp(Vec3::NEG_ONE, Vec3::ONE);
        self.to_box.inverse().transform_point3(inside).distance(place)
    }
}

struct ProbeView {
    light: ProbeLight,
    /// Which side is drawn again next.
    side: usize,
}

/// Takes the pictures of the reflection probes.
#[derive(Default)]
pub(super) struct ProbeViews {
    views: HashMap<EngineObject, ProbeView>,
    /// The sky in the pictures.
    sky: String,
    /// The graphics card could not do it, so it is not tried in every frame.
    failed: bool,
}

fn draw_side(
    scene: &mut Scene,
    engine: &mut EngineContext,
    light: &ProbeLight,
    object: EngineObject,
    side: usize,
) {
    let mut camera = ECamera::new(1.0);
    camera.set_fov(90.0);
    (camera.near, camera.far) = (scene.camera.near.max(0.05), scene.camera.far);
    camera.look_from(CubePicture::camera_place(light.place, side));
    // a mirror ball does not see itself
    camera.hidden = Some(object);
    camera.for_probe = true;
    light.picture.render(side, engine.size(), || {
        scene.render_from(&mut camera, &mut *engine, 1.0);
    });
}

impl ProbeViews {
    /// A new probe is finished at once, but only one in each frame. Of the others only one side is
    /// drawn, when they are realtime or while the scene is edited.
    pub fn update(&mut self, scene: &mut Scene, engine: &mut EngineContext) {
        // they are not in their own pictures
        scene.probes.clear();
        if self.failed || !scene.has_any::<ReflectionProbe>() {
            self.views.clear();
            return;
        }
        let is_on = |object| {
            scene.is_active(object)
                && scene.is_component_active(object, TypeId::of::<ReflectionProbe>())
        };
        let probes = scene.components_of::<ReflectionProbe>();
        let probes: Vec<_> = probes
            .filter(|(object, _)| is_on(*object))
            .filter_map(|(object, probe)| {
                let world = scene.transform(object).world_matrix();
                Some((object, *probe, world.w_axis.truncate(), probe.to_box(&world)?))
            })
            .collect();
        self.views.retain(|object, _| probes.iter().any(|(other, ..)| other == object));

        if self.sky != scene.sky {
            self.sky.clone_from(&scene.sky);
            self.views.clear();
        }

        let hdr = engine.graphics.hdr;
        let mut has_time = true;
        for (object, probe, place, to_box) in &probes {
            let fits = |view: &&mut ProbeView| {
                let picture = &view.light.picture;
                (picture.size(), picture.is_hdr()) == (probe.resolution(), hdr)
                    && (view.light.place == *place || !scene.is_playing())
            };
            if let Some(view) = self.views.get_mut(object).filter(fits) {
                view.light = ProbeLight {
                    place: *place,
                    to_box: *to_box,
                    probe: *probe,
                    picture: view.light.picture.clone(),
                };
                continue;
            }
            if !std::mem::take(&mut has_time) {
                continue;
            }
            let picture = match CubePicture::new(probe.resolution(), hdr) {
                Ok(picture) => Rc::new(picture),
                Err(e) => {
                    report!(Error, "[Probe] {e}");
                    self.failed = true;
                    return;
                }
            };
            let light = ProbeLight { picture, place: *place, to_box: *to_box, probe: *probe };
            for side in 0..CubePicture::SIDES {
                draw_side(scene, engine, &light, *object, side);
            }
            light.picture.finish();
            self.views.insert(*object, ProbeView { light, side: 0 });
        }

        let editing = !scene.is_playing();
        for (object, view) in &mut self.views {
            if !has_time || !(editing || view.light.probe.realtime) {
                continue;
            }
            draw_side(scene, engine, &view.light, *object, view.side);
            view.light.picture.finish();
            view.side = (view.side + 1) % CubePicture::SIDES;
        }
        scene.probes = self.views.values().map(|view| view.light.clone()).collect();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_has_a_place_for_every_probe() {
        let code = include_str!("../shader/reflection.glsl");
        for index in 0..crate::render::PROBES {
            assert!(code.contains(&format!("uniform samplerCube _Probe{index};")));
        }
        assert!(code.contains(&format!("_ProbeBox[{}]", crate::render::PROBES)));
    }
}
