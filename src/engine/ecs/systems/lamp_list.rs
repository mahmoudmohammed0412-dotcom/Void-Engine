use std::any::TypeId;

use glam::{Vec3, Vec4};

use super::sun_view::LightView;
use crate::camera::{Frustum, Sight, WorldBox};
use crate::component::Transform;
use crate::ecs::Scene;
use crate::lamp::{Lamp, LampKind, LampRay};
use crate::shader::Uniform;

/// How many lamps one picture can have. `lamp.glsl` has the same number.
const MOST_LAMPS: usize = 32;
/// How many of them can throw shadows. `lamp.glsl` has the same number.
const MOST_SHADOWS: usize = 8;
/// The place in `shadows` of a lamp without shadows.
const NO_SHADOW: Vec4 = Vec4::new(-1.0, 0.0, 0.0, 0.0);

/// The lamps that light something in the picture.
#[derive(Default)]
pub(super) struct LampList {
    places: Vec<Vec4>,
    colors: Vec<Vec4>,
    fronts: Vec<Vec4>,
    /// The number of the map, how dark it is, and how wide a pixel is one unit away.
    shadows: Vec<Vec4>,
    /// The light that is everywhere.
    global: Vec3,
    /// What the lamps with shadows see.
    pub views: Vec<LightView>,
}

impl LampList {
    /// When there are too many, the nearest ones to the eye stay. `shadow_size` is how wide a
    /// shadow map is, 0 is no shadows.
    pub fn update(&mut self, scene: &Scene, frustum: &Frustum, eye: Vec3, shadow_size: u32) {
        let shown = |lamp: &LampRay| {
            let half = Vec3::splat(lamp.place.w);
            let place = WorldBox { center: lamp.place.truncate(), half };
            place.is_finite() && frustum.look(place) != Sight::Outside
        };
        let mut lamps: Vec<_> = scene
            .components_of::<Lamp>()
            .filter(|(object, _)| {
                scene.is_active(*object) && scene.is_component_active(*object, TypeId::of::<Lamp>())
            })
            .filter_map(|(object, lamp)| {
                let transform = scene.get_component::<Transform>(object)?;
                let look = scene.effect_look(object);
                let mut ray = lamp.ray(&transform.world_matrix()).filter(shown)?;
                if !look.shown || look.strength <= 0.0 {
                    return None;
                }
                ray.color = (ray.color.truncate() * look.strength).extend(ray.color.w);
                let distance = ray.place.truncate().distance(eye) - ray.place.w;
                Some((distance, object, ray, lamp))
            })
            .collect();
        lamps.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        lamps.truncate(MOST_LAMPS);
        self.global = scene.global_light.shown();
        self.places.clear();
        self.colors.clear();
        self.fronts.clear();
        self.shadows.clear();
        self.views.clear();
        for (_, _, ray, lamp) in lamps {
            self.places.push(ray.place);
            self.colors.push(ray.color);
            self.fronts.push(ray.front);
            let shadow = self.add_view(lamp, &ray, shadow_size).unwrap_or(NO_SHADOW);
            self.shadows.push(shadow);
        }
    }

    fn add_view(&mut self, lamp: &Lamp, ray: &LampRay, size: u32) -> Option<Vec4> {
        let strength = lamp.shadow_strength.clamp(0.0, 1.0);
        let wanted = lamp.kind == LampKind::Spot && size > 0 && strength > 0.0;
        if !wanted || self.views.len() == MOST_SHADOWS {
            return None;
        }
        let (position, front) = (ray.place.truncate(), ray.front.truncate());
        let view = LightView::spot(position, front, lamp.half_angle(), lamp.range, size)?;
        self.views.push(view);
        Some(Vec4::new((self.views.len() - 1) as f32, strength, view.pixel, 0.0))
    }

    /// When there is no place for the maps.
    pub fn remove_shadows(&mut self) {
        self.views.clear();
        self.shadows.fill(NO_SHADOW);
    }

    pub fn upload(&self, uniforms: &Uniform) {
        // the shaders without the functions do not have it
        if !uniforms.has_uniform("_LampCount") {
            return;
        }
        uniforms.set_int("_LampCount", self.places.len() as i32);
        uniforms.set_vec3("_GlobalLight", self.global);
        if self.places.is_empty() {
            return;
        }
        uniforms.set_vec4s("_LampPlace", &self.places);
        uniforms.set_vec4s("_LampColor", &self.colors);
        uniforms.set_vec4s("_LampFront", &self.fronts);
        uniforms.set_vec4s("_LampShadow", &self.shadows);
        for (index, view) in self.views.iter().enumerate() {
            uniforms.set_mat4(&format!("_SpotMatrix[{index}]"), &view.matrix());
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::proj::opengl;

    use super::*;

    #[test]
    fn the_nearest_lamps_in_the_picture_stay() {
        let mut scene = Scene::for_tests();
        let mut add = |z: f32| {
            let object = scene.create_engine_object(&format!("lamp {z}"));
            scene.add_component(object, Lamp { range: 1.0, ..Lamp::default() });
            scene.transform_mut(object).position.z = z;
            object
        };
        // the farthest first, and one behind the camera
        for index in (1..=40).rev() {
            add(-2.0 * index as f32);
        }
        add(20.0);
        let off = add(-3.0);
        scene.set_component_active::<Lamp>(off, false);
        scene.update_transforms();

        let view_projection = opengl::perspective(1.0, 1.0, 0.1, 500.0);
        let mut list = LampList::default();
        list.update(&scene, &Frustum::new(view_projection), Vec3::ZERO, 1024);
        assert!(list.views.is_empty());
        let mut places: Vec<_> = list.places.iter().map(|place| -place.z as i32).collect();
        places.sort_unstable();
        assert_eq!(places, (1..=32).map(|index| index * 2).collect::<Vec<_>>());
    }

    #[test]
    fn only_the_nearest_spots_have_shadows() {
        let mut scene = Scene::for_tests();
        for index in 1..=10 {
            let object = scene.create_engine_object(&format!("spot {index}"));
            let shadow_strength = if index == 1 { 0.0 } else { 0.5 };
            scene.add_component(object, Lamp { range: 1.0, shadow_strength, ..Lamp::spot() });
            scene.transform_mut(object).position.z = -3.0 * index as f32;
        }
        scene.update_transforms();
        let frustum = Frustum::new(opengl::perspective(1.0, 1.0, 0.1, 500.0));
        let mut list = LampList::default();
        list.update(&scene, &frustum, Vec3::ZERO, 1024);
        let maps: Vec<_> = list.shadows.iter().map(|shadow| shadow.x as i32).collect();
        assert_eq!(maps, [-1, 0, 1, 2, 3, 4, 5, 6, 7, -1]);
        list.update(&scene, &frustum, Vec3::ZERO, 0);
        assert!(list.views.is_empty());
    }
}
