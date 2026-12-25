use std::any::TypeId;
use std::f32::consts::PI;

use glam::{Mat4, Vec4};
use serde::{Deserialize, Serialize};

use crate::camera::{Camera, ECamera, without_scale};
use crate::component::Component;
use crate::ecs::{EngineObject, Scene};

/// The mesh of its object is a window: it shows what is in front of another object.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Portal {
    /// The name of the other object. You look out of its front, which is its +Z side.
    pub exit: String,
}

impl Component for Portal {}

impl Portal {
    /// The other side. None when there is none, or when it is switched off.
    pub fn exit_of(scene: &Scene, object: EngineObject) -> Option<EngineObject> {
        let portal = scene.get_component::<Self>(object)?;
        let exit = scene.find_engine_object(&portal.exit)?;
        let works = scene.is_component_active(object, TypeId::of::<Self>());
        (works && exit != object).then_some(exit)
    }
}

/// The camera at the other side of a portal. It sees the exit as `camera` sees the entry.
pub(super) fn camera_behind(
    camera: &ECamera,
    entry: &Mat4,
    exit: &Mat4,
    exit_object: EngineObject,
) -> Option<ECamera> {
    let (entry, exit) = (without_scale(entry)?, without_scale(exit)?);
    let turn = Mat4::from_rotation_y(PI);
    let world = exit * turn * entry.inverse() * camera.view_matrix().inverse();
    let mut behind = camera.clone();
    behind.look_from(world);
    behind.hidden = Some(exit_object);

    // what is between this camera and the exit must not cover the view
    let position = exit.w_axis.truncate();
    let mut front = exit.z_axis.truncate();
    let side = (behind.position() - position).dot(front);
    if side > 0.0 {
        front = -front;
    }
    behind.clip = Some(Vec4::from((front, -front.dot(position))));
    Some(behind)
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn the_other_side_looks_out_of_the_exit() {
        let mut scene = Scene::empty(1.0);
        let exit_object = scene.create_engine_object("exit");
        let mut camera = ECamera::new(1.0);
        // 4 in front of the entry, and it looks at it
        camera.transform.position = Vec3::new(1.0, 2.0, 4.0);
        let entry = Mat4::from_scale(Vec3::new(2.0, 3.0, 0.1));
        let exit = Mat4::from_translation(Vec3::X * 50.0)
            * Mat4::from_rotation_y(PI / 2.0)
            * Mat4::from_scale(Vec3::splat(3.0));
        let behind = camera_behind(&camera, &entry, &exit, exit_object).unwrap();
        // the front of the exit is +X
        assert!(behind.front().abs_diff_eq(Vec3::X, 1e-4), "{}", behind.front());
        assert!(behind.position().abs_diff_eq(Vec3::new(46.0, 2.0, 1.0), 1e-4));
        let clip = behind.clip.unwrap();
        assert!(clip.dot(Vec3::new(51.0, 0.0, 0.0).extend(1.0)) > 0.0);
        assert!(clip.dot(Vec3::new(49.0, 0.0, 0.0).extend(1.0)) < 0.0);

        // from the back of the entry you look out of the back of the exit
        camera.transform.position.z = -4.0;
        camera.transform.rotation.y = 180.0;
        let behind = camera_behind(&camera, &entry, &exit, exit_object).unwrap();
        assert!(behind.front().abs_diff_eq(Vec3::NEG_X, 1e-4), "{}", behind.front());
        assert!(behind.clip.unwrap().dot(Vec3::new(49.0, 0.0, 0.0).extend(1.0)) > 0.0);
        assert!(camera_behind(&camera, &Mat4::ZERO, &exit, exit_object).is_none());
    }

    #[test]
    fn a_portal_needs_an_exit_and_keeps_it_when_the_name_changes() {
        let mut scene = Scene::empty(1.0);
        let [a, b] = ["a", "b"].map(|name| scene.create_engine_object(name));
        scene.add_component(a, Portal { exit: "b".into() });
        assert_eq!(Portal::exit_of(&scene, a), Some(b));
        assert!(scene.rename(b, "other"));
        assert_eq!(Portal::exit_of(&scene, a), Some(b));
        scene.set_component_active::<Portal>(a, false);
        assert_eq!(Portal::exit_of(&scene, a), None);
        scene.add_component(a, Portal { exit: "a".into() });
        assert_eq!(Portal::exit_of(&scene, a), None);
    }
}
