use glam::Vec3;

use crate::ecs::Scene;
use crate::render::PROBES;
use crate::shader::{Uniform, probe_slot};
use crate::view::ProbeLight;

/// The reflection probes of one picture, the smallest box first.
#[derive(Default)]
pub(super) struct ProbeList {
    probes: Vec<ProbeLight>,
}

impl ProbeList {
    /// Keeps the ones that are the nearest to the eye.
    pub fn update(&mut self, scene: &Scene, eye: Vec3) {
        self.probes = scene.probes.clone();
        self.probes.sort_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
        self.probes.truncate(PROBES);
        self.probes.sort_by(|a, b| a.space().total_cmp(&b.space()));
    }

    /// Their slots are only for them, so once for each picture is enough.
    pub fn bind(&self) {
        for (index, probe) in self.probes.iter().enumerate() {
            probe.picture.bind(probe_slot(index));
        }
    }

    pub fn upload(&self, uniforms: &Uniform) {
        // the shaders without the function do not have it
        if !uniforms.has_uniform("_ProbeCount") {
            return;
        }
        uniforms.set_int("_ProbeCount", self.probes.len() as i32);
        if self.probes.is_empty() {
            return;
        }
        let places = self.probes.iter().map(|p| p.place.extend(p.probe.intensity.max(0.0)));
        uniforms.set_vec4s("_ProbePlace", &places.collect::<Vec<_>>());
        let edges = self.probes.iter().map(|p| {
            let is_room = if p.probe.box_projection { 1.0 } else { 0.0 };
            Vec3::new(p.probe.blend.clamp(0.0, 1.0), is_room, 0.0).extend(0.0)
        });
        uniforms.set_vec4s("_ProbeEdge", &edges.collect::<Vec<_>>());
        for (index, probe) in self.probes.iter().enumerate() {
            uniforms.set_mat4(&format!("_ProbeBox[{index}]"), &probe.to_box);
        }
    }
}
