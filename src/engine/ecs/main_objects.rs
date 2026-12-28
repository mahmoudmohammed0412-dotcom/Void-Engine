//! The main camera and the sun are normal objects. Scripts and the drawing use `scene.camera` and
//! `scene.light`, so this gives every change of one side to the other one.

use glam::{Mat4, Quat, Vec3};

use super::{EngineObject, Scene};
use crate::camera::{CameraOutput, ECamera, Projection, ViewCamera, ViewTarget, without_scale};
use crate::component::{Component, Parent, Transform};
use crate::lamp::{Lamp, LampKind};
use crate::light::{Light, looking_along};

/// What an object and its part in the scene have in common.
struct Link<T> {
    object: EngineObject,
    /// Both sides as they were the last time, to find which one changed.
    world: Mat4,
    known: T,
}

#[derive(Default)]
pub(super) struct MainObjects {
    camera: Option<Link<CameraState>>,
    light: Option<Link<LightState>>,
}

#[derive(Clone, PartialEq)]
struct CameraState {
    position: Vec3,
    rotation: Vec3,
    shown: bool,
    settings: CameraSettings,
}

#[derive(Clone, PartialEq)]
struct CameraSettings {
    projection: Projection,
    fov: f32,
    near: f32,
    far: f32,
    size: f32,
    output: CameraOutput,
    fly: bool,
    speed: f32,
    sensitivity: f32,
}

impl From<&ECamera> for CameraState {
    fn from(camera: &ECamera) -> Self {
        Self {
            position: camera.transform.position,
            rotation: camera.transform.rotation,
            shown: camera.shown,
            settings: CameraSettings {
                projection: camera.projection,
                fov: camera.fov(),
                near: camera.near,
                far: camera.far,
                size: camera.size,
                output: camera.output,
                fly: camera.enabled,
                speed: camera.speed,
                sensitivity: camera.sensitivity,
            },
        }
    }
}

impl CameraSettings {
    fn put_into(&self, camera: &mut ViewCamera) {
        camera.projection = self.projection;
        camera.fov = self.fov;
        (camera.near, camera.far) = (self.near, self.far);
        camera.size = self.size;
        camera.output = self.output;
        camera.fly = self.fly;
        camera.speed = self.speed;
        camera.sensitivity = self.sensitivity;
    }
}

#[derive(Clone, PartialEq)]
struct LightState {
    position: Vec3,
    rotation: Vec3,
    enabled: bool,
    color: Vec3,
    intensity: f32,
    shadow_strength: f32,
}

impl From<&Light> for LightState {
    fn from(light: &Light) -> Self {
        Self {
            position: light.transform.position,
            rotation: light.transform.rotation,
            enabled: light.enabled,
            color: light.color,
            intensity: light.intensity,
            shadow_strength: light.shadow_strength,
        }
    }
}

/// The first one that is switched on, or else the first one.
fn find_main<T: Component>(scene: &Scene, is_main: fn(&T) -> bool) -> Option<EngineObject> {
    let mut first = None;
    for (object, component) in scene.components_of::<T>() {
        if !is_main(component) {
            continue;
        }
        if is_on::<T>(scene, object) {
            return Some(object);
        }
        first = first.or(Some(object));
    }
    first
}

fn is_on<T: Component>(scene: &Scene, object: EngineObject) -> bool {
    scene.is_active(object) && scene.is_component_active(object, std::any::TypeId::of::<T>())
}

fn is_sun(lamp: &Lamp) -> bool {
    lamp.kind == LampKind::Sun
}

impl Scene {
    /// The object of `camera`. None when the scene has none, then nothing shows on the screen.
    pub fn main_camera(&self) -> Option<EngineObject> {
        self.main.camera.as_ref().map(|link| link.object).filter(|object| self.contains(*object))
    }

    /// The object of `light`.
    pub fn sun(&self) -> Option<EngineObject> {
        self.main.light.as_ref().map(|link| link.object).filter(|object| self.contains(*object))
    }

    /// Forgets the camera and the light, before another scene is loaded.
    pub(crate) fn clear_main_objects(&mut self) {
        self.main = MainObjects::default();
        self.camera = ECamera::new(self.camera.aspect());
        (self.camera.shown, self.camera.enabled) = (false, false);
        self.light = Light::new(Vec3::ZERO, Vec3::ONE, 1.0);
        self.light.enabled = false;
    }

    /// Makes objects for a camera and a light that were only set in the code.
    pub fn make_main_objects(&mut self) {
        self.sync_main_objects();
        if self.main.camera.is_none() && self.camera.shown {
            let object = self.create_engine_object(&self.unique_name("Main Camera"));
            let state = CameraState::from(&self.camera);
            let mut camera = ViewCamera::main();
            state.settings.put_into(&mut camera);
            let transform = self.transform_mut(object);
            transform.position = state.position;
            transform.set_local_rotation(ECamera::turned(state.rotation));
            self.add_component(object, camera);
        }
        if self.main.light.is_none() && self.light.enabled {
            let object = self.create_engine_object(&self.unique_name("Directional Light"));
            let followers = self.roots().filter(|(_, t)| t.parent() == Some(Parent::Light));
            let followers: Vec<_> = followers.map(|(object, _)| object).collect();
            let light = &self.light;
            let turned = looking_along(-light.position()).filter(|_| followers.is_empty());
            let from_position = turned.is_none();
            let lamp = Lamp {
                color: light.color,
                intensity: light.intensity,
                shadow_strength: light.shadow_strength,
                // objects that follow the light must not turn
                from_position,
                ..Lamp::sun()
            };
            let Transform { position, rotation, scale, .. } = light.transform;
            let transform = self.transform_mut(object);
            (transform.position, transform.rotation, transform.scale) = (position, rotation, scale);
            if let Some(turned) = turned {
                transform.set_local_rotation(turned);
            }
            self.add_component(object, lamp);
            for follower in followers {
                self.attach_below(follower, object);
            }
        }
        self.sync_main_objects();
        self.update_transforms();
    }

    /// The child keeps its numbers, so it moves to the parent.
    pub(super) fn attach_below(&mut self, child: EngineObject, parent: EngineObject) {
        let Transform { position, rotation, scale, .. } = *self.transform(child);
        self.set_parent(child, Some(parent));
        let transform = self.transform_mut(child);
        (transform.position, transform.rotation, transform.scale) = (position, rotation, scale);
    }

    /// True when a script moved an object through `camera` or `light`.
    pub(crate) fn sync_main_objects(&mut self) -> bool {
        let camera = self.sync_camera();
        self.sync_light() || camera
    }

    fn sync_camera(&mut self) -> bool {
        let old = self.main.camera.take();
        let Some(object) = find_main::<ViewCamera>(self, |camera| camera.main) else {
            // it was deleted. Without an object from the start the code owns the camera
            if old.is_some() {
                (self.camera.shown, self.camera.enabled) = (false, false);
            }
            return false;
        };
        let old = old.filter(|link| link.object == object);
        let state = CameraState::from(&self.camera);
        let mut moved = false;
        if let Some(Link { known, .. }) = &old
            && *known != state
        {
            moved = self.push_camera(object, known, &state);
        }

        let world = self.fresh_matrix(object);
        if moved && self.camera.is_rolled() {
            self.camera.place(&world);
        } else if !moved
            && old.is_none_or(|link| link.world != world)
            && let Some(world) = without_scale(&world)
        {
            self.camera.place(&world);
        }
        let is_on = is_on::<ViewCamera>(self, object);
        if let Some(settings) = self.get_component::<ViewCamera>(object).cloned() {
            let camera = &mut self.camera;
            camera.projection = settings.projection;
            camera.set_fov(settings.fov.clamp(1.0, 175.0));
            (camera.near, camera.far) = (settings.near, settings.far);
            camera.size = settings.size;
            camera.output = settings.output;
            camera.enabled = settings.fly;
            camera.speed = settings.speed;
            camera.sensitivity = settings.sensitivity;
            camera.shown = is_on && settings.target == ViewTarget::Screen;
        }
        let known = CameraState::from(&self.camera);
        self.main.camera = Some(Link { object, world, known });
        moved
    }

    fn push_camera(&mut self, object: EngineObject, old: &CameraState, new: &CameraState) -> bool {
        if new.settings != old.settings
            && let Some(camera) = self.get_component_mut::<ViewCamera>(object)
        {
            new.settings.put_into(camera);
        }
        if new.shown != old.shown {
            self.set_component_active::<ViewCamera>(object, new.shown);
        }
        let position = (new.position != old.position).then_some(new.position);
        let turned = new.rotation != old.rotation;
        if turned {
            self.camera.stop_roll();
        }
        let rotation = turned.then(|| ECamera::turned(new.rotation));
        self.place_in_world(object, position, rotation)
    }

    fn sync_light(&mut self) -> bool {
        let old = self.main.light.take();
        let Some(object) = find_main::<Lamp>(self, is_sun) else {
            if old.is_some() {
                self.light.enabled = false;
            }
            return false;
        };
        let old = old.filter(|link| link.object == object);
        let state = LightState::from(&self.light);
        let mut moved = false;
        if let Some(Link { known, .. }) = &old
            && *known != state
        {
            moved = self.push_light(object, known, &state);
        }

        let world = self.fresh_matrix(object);
        let is_on = is_on::<Lamp>(self, object);
        let Some(lamp) = self.get_component::<Lamp>(object).cloned() else { return moved };
        let light = &mut self.light;
        if old.is_none_or(|link| link.world != world)
            && let Some(world) = without_scale(&world)
        {
            light.transform.position = world.w_axis.truncate();
            light.transform.set_local_rotation(Quat::from_mat4(&world));
        }
        let to_light = light.transform.local_rotation() * Vec3::Z;
        light.sun = (!lamp.from_position).then_some(to_light);
        light.color = lamp.color;
        light.intensity = lamp.intensity;
        light.shadow_strength = lamp.shadow_strength;
        light.enabled = is_on;
        let known = LightState::from(&*light);
        self.main.light = Some(Link { object, world, known });
        moved
    }

    fn push_light(&mut self, object: EngineObject, old: &LightState, new: &LightState) -> bool {
        let mut from_position = true;
        if let Some(lamp) = self.get_component_mut::<Lamp>(object) {
            lamp.color = new.color;
            lamp.intensity = new.intensity;
            lamp.shadow_strength = new.shadow_strength;
            from_position = lamp.from_position;
        }
        if new.enabled != old.enabled {
            self.set_component_active::<Lamp>(object, new.enabled);
        }
        let position = (new.position != old.position).then_some(new.position);
        let mut rotation =
            (new.rotation != old.rotation).then(|| self.light.transform.local_rotation());
        // scripts say where the light comes from with its position
        if let Some(position) = position
            && rotation.is_none()
            && !from_position
        {
            rotation = looking_along(-position);
        }
        self.place_in_world(object, position, rotation)
    }

    /// Also when a parent moved in this frame.
    fn fresh_matrix(&self, object: EngineObject) -> Mat4 {
        let transform = self.transform(object);
        self.fresh_parent(transform) * transform.local_matrix()
    }

    fn fresh_parent(&self, transform: &Transform) -> Mat4 {
        match transform.parent() {
            Some(Parent::Object(parent)) => self.fresh_matrix(parent),
            Some(Parent::Light) => self.light.transform.local_matrix(),
            None => Mat4::IDENTITY,
        }
    }

    /// True when it moved. A parent without a size has no way back.
    fn place_in_world(
        &mut self,
        object: EngineObject,
        position: Option<Vec3>,
        rotation: Option<Quat>,
    ) -> bool {
        let parent = self.fresh_parent(self.transform(object));
        let Some(turn) = without_scale(&parent) else { return false };
        let transform = self.transform_mut(object);
        if let Some(position) = position {
            transform.position = parent.inverse().transform_point3(position);
        }
        if let Some(rotation) = rotation {
            transform.set_local_rotation(Quat::from_mat4(&turn).inverse() * rotation);
        }
        position.is_some() || rotation.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    fn scene() -> (Scene, EngineObject, EngineObject) {
        let mut scene = Scene::for_tests();
        scene.camera.transform.position = Vec3::new(1.0, 2.0, 3.0);
        scene.camera.transform.rotation = Vec3::new(20.0, 200.0, 0.0);
        let view = scene.camera.view_matrix();
        scene.make_main_objects();
        assert!(scene.camera.view_matrix().abs_diff_eq(view, 1e-4));
        let (camera, sun) = (scene.main_camera().unwrap(), scene.sun().unwrap());
        assert_eq!(scene.name(camera), "Main Camera");
        // it does not make them twice
        scene.make_main_objects();
        assert_eq!(scene.objects().len(), 2);
        (scene, camera, sun)
    }

    #[test]
    fn both_sides_of_the_camera_follow_each_other() {
        let (mut scene, object, _) = scene();
        scene.camera.transform.position.y = 7.0;
        scene.camera.set_fov(40.0);
        assert!(scene.sync_main_objects());
        assert_eq!(scene.transform(object).position, Vec3::new(1.0, 7.0, 3.0));
        assert_eq!(scene.get_component::<ViewCamera>(object).unwrap().fov, 40.0);

        // the camera of a player who moves
        let player = scene.create_engine_object("player");
        scene.set_parent(object, Some(player));
        scene.transform_mut(player).position.x = 10.0;
        assert!(!scene.sync_main_objects());
        assert_eq!(scene.camera.position(), Vec3::new(11.0, 7.0, 3.0));
        scene.camera.transform.position.x = 12.0;
        scene.camera.transform.rotation = Vec3::new(0.0, 90.0, 0.0);
        scene.sync_main_objects();
        assert_eq!(scene.transform(object).position.x, 2.0);
        let front = scene.fresh_matrix(object).transform_vector3(Vec3::NEG_Z);
        assert!(front.abs_diff_eq(Vec3::X, 1e-5) && scene.camera.front().abs_diff_eq(front, 1e-5));
        // the numbers of a script do not jump
        assert_eq!(scene.camera.transform.rotation.y, 90.0);

        // a camera that leans to the side
        scene.transform_mut(object).rotation = Vec3::new(0.0, 0.0, 30.0);
        scene.sync_main_objects();
        let up = scene.fresh_matrix(object).transform_vector3(Vec3::Y);
        assert!(scene.camera.up().abs_diff_eq(up, 1e-5));
    }

    #[test]
    fn a_camera_can_be_switched_off_replaced_and_deleted() {
        let (mut scene, object, _) = scene();
        scene.camera.shown = false;
        scene.sync_main_objects();
        assert!(!is_on::<ViewCamera>(&scene, object) && !scene.camera.shown);
        scene.camera.shown = true;
        scene.sync_main_objects();
        assert!(is_on::<ViewCamera>(&scene, object));

        let other = scene.create_engine_object("other");
        scene.add_component(other, ViewCamera { fov: 30.0, ..ViewCamera::main() });
        scene.sync_main_objects();
        assert_eq!(scene.main_camera(), Some(object));
        scene.set_active(object, false);
        scene.sync_main_objects();
        assert_eq!((scene.main_camera(), scene.camera.fov()), (Some(other), 30.0));
        scene.destroy_engine_object(other);
        scene.destroy_engine_object(object);
        scene.sync_main_objects();
        assert!(scene.main_camera().is_none() && !scene.camera.shown);
    }

    #[test]
    fn the_sun_shines_where_it_looks_or_from_its_place() {
        let (mut scene, _, sun) = scene();
        // from the same side as the code of a game set it
        let side = Vec3::new(0.0, 5.0, 3.0).normalize();
        assert!(scene.light.source().normalize().abs_diff_eq(side, 1e-5));
        scene.get_component_mut::<Lamp>(sun).unwrap().from_position = true;
        scene.sync_main_objects();
        assert_eq!(scene.light.source(), scene.transform(sun).position);
        scene.get_component_mut::<Lamp>(sun).unwrap().from_position = false;
        scene.transform_mut(sun).rotation = Vec3::new(-90.0, 0.0, 0.0);
        scene.sync_main_objects();
        assert!(scene.light.source().normalize().abs_diff_eq(Vec3::Y, 1e-5));
        // a script that only knows the position
        scene.light.transform.position = Vec3::new(4.0, 0.0, 0.0);
        scene.light.enabled = false;
        scene.sync_main_objects();
        assert!(scene.light.source().normalize().abs_diff_eq(Vec3::X, 1e-5));
        assert!(!is_on::<Lamp>(&scene, sun) && !scene.light.enabled);
    }
}
