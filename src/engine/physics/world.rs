use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

use glam::{EulerRot, Mat4, Quat, Vec3};
use rapier3d::prelude as rapier;

use super::rigidbody::Push;
use super::{Collider, ColliderShape, Rigidbody};
use crate::component::{Component, Mesh, Parent, Transform};
use crate::ecs::EngineObject;
use crate::ecs::manager::{ComponentManager, EngineObjectManager};
use crate::geometry::Geometry;

/// Physics always moves in steps of this time, so it behaves the same on every computer.
const STEP: f32 = 1.0 / 60.0;
/// After a long pause the physics goes slower instead of catching up.
const MAX_DELTA: f32 = 0.1;
const MIN_SIZE: f32 = 1e-3;
/// A difference below this comes from rounding.
const TOLERANCE: f32 = 1e-4;
/// How far a 2D body can leave its z position in one step.
const PLANE_TOLERANCE: f32 = 1e-5;
/// For the dot product of two rotations. A smaller number is lost when it is taken from 1.
const ROTATION_TOLERANCE: f32 = 1e-6;

/// Two objects started or stopped touching. Each one gets its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Collision {
    pub object: EngineObject,
    /// The object with the Rigidbody, when the collider is on one of its children.
    pub other: EngineObject,
    pub started: bool,
    pub is_trigger: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastHit {
    /// The object with the collider.
    pub object: EngineObject,
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

/// A place in the world, without a scale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    position: Vec3,
    rotation: Quat,
}

impl Pose {
    fn from_matrix(matrix: Mat4) -> Option<Self> {
        let (_, rotation, position) = matrix.to_scale_rotation_translation();
        // an object with a scale of 0 has no rotation
        let rotation = if rotation.is_finite() { rotation.normalize() } else { Quat::IDENTITY };
        position.is_finite().then_some(Self { position, rotation })
    }

    fn from_rapier(pose: &rapier::Pose) -> Self {
        Self {
            position: Vec3::from_array(pose.translation.to_array()),
            rotation: Quat::from_array(pose.rotation.to_array()),
        }
    }

    fn to_rapier(self) -> rapier::Pose {
        let rotation = rapier::Rotation::from_array(self.rotation.to_array());
        rapier::Pose::from_parts(vector(self.position), rotation)
    }

    /// This place as seen from `other`.
    fn relative_to(self, other: Self) -> Self {
        let back = other.rotation.inverse();
        Self { position: back * (self.position - other.position), rotation: back * self.rotation }
    }

    /// Adds the movement from `old` to `new`.
    fn moved(self, old: Self, new: Self) -> Self {
        Self {
            position: self.position + new.position - old.position,
            rotation: (new.rotation * old.rotation.inverse() * self.rotation).normalize(),
        }
    }

    fn is_near(self, other: Self) -> bool {
        self.position.abs_diff_eq(other.position, TOLERANCE)
            && self.rotation.dot(other.rotation).abs() > 1.0 - ROTATION_TOLERANCE
    }
}

struct Body {
    handle: rapier::RigidBodyHandle,
    /// The component as it was after the last frame, to find what a script changed.
    known: Rigidbody,
    matrix: Mat4,
    pose: Pose,
    /// Where it was one step ago. The picture is between the two.
    previous: Pose,
    mass_changed: bool,
    /// The z position of a 2D body.
    plane: f32,
}

/// What a collider was built from. It is built again when this changes.
#[derive(PartialEq)]
struct ColliderKey {
    collider: Collider,
    body: Option<EngineObject>,
    /// Filled, because it moves or is a trigger.
    convex: bool,
    geometry: Option<*const Geometry>,
}

struct Shape {
    key: ColliderKey,
    /// Where the object and its body were when this was checked.
    matrix: Mat4,
    body_pose: Option<Pose>,
    scale: Vec3,
    pose: Pose,
    /// None when the shape could not be built.
    handle: Option<rapier::ColliderHandle>,
}

#[derive(Clone, Copy)]
struct Owner {
    object: EngineObject,
    body: Option<EngineObject>,
}

/// The objects that have physics. It is filled while the scene plays and empty when it stops.
pub struct PhysicsWorld {
    pub gravity: Vec3,
    world: rapier::PhysicsWorld,
    bodies: BTreeMap<EngineObject, Body>,
    shapes: BTreeMap<EngineObject, Shape>,
    owners: HashMap<rapier::ColliderHandle, Owner>,
    removed: Vec<rapier::ColliderHandle>,
    collisions: Vec<Collision>,
    /// The time that is not simulated yet.
    waiting: f32,
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self {
            gravity: Vec3::new(0.0, -9.81, 0.0),
            world: rapier::PhysicsWorld::default(),
            bodies: BTreeMap::new(),
            shapes: BTreeMap::new(),
            owners: HashMap::new(),
            removed: Vec::new(),
            collisions: Vec::new(),
            waiting: 0.0,
        }
    }
}

#[derive(Default)]
struct EventCollector(Mutex<Vec<rapier::CollisionEvent>>);

impl rapier::EventHandler for EventCollector {
    fn handle_collision_event(
        &self,
        _bodies: &rapier::RigidBodySet,
        _colliders: &rapier::ColliderSet,
        event: rapier::CollisionEvent,
        _pair: Option<&rapier::ContactPair>,
    ) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(event);
    }

    fn handle_contact_force_event(
        &self,
        _delta: f32,
        _bodies: &rapier::RigidBodySet,
        _colliders: &rapier::ColliderSet,
        _pair: &rapier::ContactPair,
        _force: f32,
    ) {
    }

    fn handle_soft_body_tear_event(
        &self,
        _soft_bodies: &rapier::SoftBodySet,
        _event: &rapier::SoftBodyTearEvent,
    ) {
    }
}

/// Rapier has its own version of glam, so the values are copied.
fn vector(value: Vec3) -> rapier::Vector {
    rapier::Vector::from_array(value.to_array())
}

fn from_vector(value: rapier::Vector) -> Vec3 {
    Vec3::from_array(value.to_array())
}

fn world_matrix(components: &ComponentManager, light: &Mat4, object: EngineObject) -> Mat4 {
    let Some(transform) = components.get::<Transform>(object) else { return Mat4::IDENTITY };
    parent_matrix(components, light, transform) * transform.local_matrix()
}

fn parent_matrix(components: &ComponentManager, light: &Mat4, transform: &Transform) -> Mat4 {
    match transform.parent() {
        Some(Parent::Object(parent)) => world_matrix(components, light, parent),
        Some(Parent::Light) => *light,
        None => Mat4::IDENTITY,
    }
}

fn parent_object(components: &ComponentManager, object: EngineObject) -> Option<EngineObject> {
    match components.get::<Transform>(object)?.parent()? {
        Parent::Object(parent) => Some(parent),
        Parent::Light => None,
    }
}

/// The object and its parents.
fn ancestors(
    components: &ComponentManager,
    object: EngineObject,
) -> impl Iterator<Item = EngineObject> {
    std::iter::successors(Some(object), |object| parent_object(components, *object))
}

fn active_with<T: Component>(
    components: &ComponentManager,
    objects: &EngineObjectManager,
) -> BTreeSet<EngineObject> {
    components
        .all_of_type::<T>()
        .map(|(object, _)| object)
        .filter(|object| {
            objects.is_active(*object)
                && components.is_active(*object, std::any::TypeId::of::<T>())
                && components
                    .get::<Transform>(*object)
                    .is_some_and(|transform| transform.world_matrix().is_finite())
        })
        .collect()
}

fn build_shape(
    collider: &Collider,
    mesh: Option<&Mesh>,
    scale: Vec3,
    convex: bool,
) -> Result<rapier::ColliderBuilder, String> {
    let size = |value: f32| value.abs().max(MIN_SIZE);
    match collider.shape {
        ColliderShape::Box { size: sides } => {
            let half = (sides * scale / 2.0).map(size);
            Ok(rapier::ColliderBuilder::cuboid(half.x, half.y, half.z))
        }
        ColliderShape::Sphere { radius } => {
            Ok(rapier::ColliderBuilder::ball(size(radius * scale.max_element())))
        }
        ColliderShape::Capsule { radius, height } => Ok(rapier::ColliderBuilder::capsule_y(
            size(height * scale.y / 2.0),
            size(radius * scale.x.max(scale.z)),
        )),
        ColliderShape::Mesh => {
            let mesh = mesh.ok_or("a Mesh collider needs a Mesh")?;
            let vertices = mesh.geometry().vertex.iter().map(|v| vector(*v * scale)).collect();
            if convex {
                return rapier::ColliderBuilder::convex_hull(&vertices as &Vec<_>)
                    .ok_or("this mesh is flat, use a Box collider".to_string());
            }
            let (triangles, _) = mesh.indices().as_chunks::<3>();
            let flags = rapier::TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
            rapier::ColliderBuilder::trimesh_with_flags(vertices, triangles.to_vec(), flags)
                .map_err(|e| e.to_string())
        }
    }
}

fn apply_settings(rigid: &mut rapier::RigidBody, settings: &Rigidbody) {
    let body_type = if settings.is_kinematic {
        rapier::RigidBodyType::KinematicPositionBased
    } else {
        rapier::RigidBodyType::Dynamic
    };
    if rigid.body_type() != body_type {
        rigid.set_body_type(body_type, true);
        rigid.set_next_kinematic_position(*rigid.position());
    }
    rigid.set_gravity_scale(if settings.use_gravity { 1.0 } else { 0.0 }, true);
    rigid.set_linear_damping(settings.drag.max(0.0));
    rigid.set_angular_damping(settings.angular_drag.max(0.0));
    rigid.enable_ccd(settings.continuous);

    use rapier::LockedAxes;
    let mut locked = LockedAxes::empty();
    for (axis, position, rotation) in [
        (0, LockedAxes::TRANSLATION_LOCKED_X, LockedAxes::ROTATION_LOCKED_X),
        (1, LockedAxes::TRANSLATION_LOCKED_Y, LockedAxes::ROTATION_LOCKED_Y),
        (2, LockedAxes::TRANSLATION_LOCKED_Z, LockedAxes::ROTATION_LOCKED_Z),
    ] {
        locked.set(position, settings.freeze_position[axis]);
        locked.set(rotation, settings.freeze_rotation[axis]);
    }
    // the friction is too weak when all of these are locked, so `hold_in_plane` does the z axis
    if settings.is_flat() {
        locked.remove(LockedAxes::TRANSLATION_LOCKED_Z);
    }
    rigid.set_locked_axes(locked, true);
}

impl PhysicsWorld {
    /// The first collider on the way, without triggers. `ignore` is often the object that asks.
    /// Nothing is found before the first frame of physics.
    pub fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        ignore: Option<EngineObject>,
    ) -> Option<RaycastHit> {
        let direction = direction.try_normalize()?;
        let is_other = |handle: rapier::ColliderHandle, _: &rapier::Collider| {
            self.owners.get(&handle).is_some_and(|owner| {
                ignore.is_none() || (Some(owner.object) != ignore && owner.body != ignore)
            })
        };
        let filter = rapier::QueryFilter::default().exclude_sensors().predicate(&is_other);
        let ray = rapier::Ray::new(vector(origin), vector(direction));
        let (handle, hit) = self.world.query_pipeline_with_filter(filter).cast_ray_and_get_normal(
            &ray,
            max_distance,
            true,
        )?;
        Some(RaycastHit {
            object: self.owners.get(&handle)?.object,
            point: origin + direction * hit.time_of_impact,
            normal: from_vector(hit.normal),
            distance: hit.time_of_impact,
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.bodies.is_empty() && self.shapes.is_empty() && self.collisions.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        if !self.bodies.is_empty() || !self.shapes.is_empty() {
            *self = Self { gravity: self.gravity, ..Self::default() };
        }
        self.collisions.clear();
        self.waiting = 0.0;
    }

    pub(crate) fn take_collisions(&mut self) -> Vec<Collision> {
        std::mem::take(&mut self.collisions)
    }

    /// The world matrices must be up to date.
    pub(crate) fn update(
        &mut self,
        components: &mut ComponentManager,
        objects: &EngineObjectManager,
        light: &Mat4,
        delta: f32,
    ) {
        let delta = delta.clamp(0.0, MAX_DELTA);
        self.sync_bodies(components, objects);
        self.sync_colliders(components, objects);
        self.share_mass();
        self.push_bodies(components, delta);

        self.waiting += delta;
        while self.waiting >= STEP {
            self.waiting -= STEP;
            self.step();
        }
        self.write_back(components, light);
    }

    fn sync_bodies(&mut self, components: &ComponentManager, objects: &EngineObjectManager) {
        let active = active_with::<Rigidbody>(components, objects);
        let world = &mut self.world;
        self.bodies.retain(|object, body| {
            let keep = active.contains(object);
            if !keep {
                // the colliders are built again without a body
                world.remove_body_with_colliders(body.handle, false);
            }
            keep
        });

        for object in active {
            let (Some(settings), Some(transform)) =
                (components.get::<Rigidbody>(object), components.get::<Transform>(object))
            else {
                continue;
            };
            let matrix = transform.world_matrix();
            let Some(pose) = Pose::from_matrix(matrix) else { continue };
            let is_new = !self.bodies.contains_key(&object);
            let body = self.bodies.entry(object).or_insert_with(|| Body {
                handle: self
                    .world
                    .insert_body(rapier::RigidBodyBuilder::dynamic().pose(pose.to_rapier())),
                known: Rigidbody::default(),
                matrix,
                pose,
                previous: pose,
                mass_changed: true,
                plane: pose.position.z,
            });
            if !is_new && body.matrix == matrix && settings.same_settings(&body.known) {
                continue;
            }
            body.plane = pose.position.z;
            // Rapier checks a body again after `get_mut`, so only ask when it changed
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };

            if is_new || !settings.same_settings(&body.known) {
                apply_settings(rigid, settings);
                body.mass_changed = true;
                let Rigidbody { velocity, angular_velocity, .. } = body.known;
                body.known = Rigidbody { velocity, angular_velocity, ..settings.clone() };
            }
            if body.matrix != matrix {
                // a script moved the object
                if settings.is_kinematic {
                    rigid.set_next_kinematic_position(pose.to_rapier());
                } else {
                    let current = Pose::from_rapier(rigid.position());
                    let moved = current.moved(body.pose, pose);
                    body.previous = body.previous.moved(body.pose, pose);
                    rigid.set_position(moved.to_rapier(), true);
                }
                body.matrix = matrix;
                body.pose = pose;
            }
        }
    }

    fn sync_colliders(&mut self, components: &ComponentManager, objects: &EngineObjectManager) {
        let active = active_with::<Collider>(components, objects);
        let old: Vec<_> =
            self.shapes.keys().copied().filter(|object| !active.contains(object)).collect();
        for object in old {
            self.remove_shape(object);
        }

        for object in active {
            let (Some(collider), Some(transform)) =
                (components.get::<Collider>(object), components.get::<Transform>(object))
            else {
                continue;
            };
            let matrix = transform.world_matrix();
            let is_mesh = collider.shape == ColliderShape::Mesh;
            let body =
                ancestors(components, object).find(|object| self.bodies.contains_key(object));
            let mut convex = collider.is_trigger;
            let mut body_pose = None;
            if let Some(body) = body.and_then(|body| self.bodies.get(&body)) {
                body_pose = Some(body.pose);
                convex |= !body.known.is_kinematic;
            }
            let mesh = components.get::<Mesh>(object).filter(|_| is_mesh);
            let key = ColliderKey {
                collider: collider.clone(),
                body,
                convex,
                geometry: mesh.map(|mesh| std::rc::Rc::as_ptr(mesh.geometry())),
            };
            let old = self.shapes.get_mut(&object).filter(|shape| shape.key == key);
            if old.as_ref().is_some_and(|s| s.matrix == matrix && s.body_pose == body_pose) {
                continue;
            }

            let Some(mut pose) = Pose::from_matrix(matrix) else { continue };
            let scale = matrix.to_scale_rotation_translation().0;
            if !is_mesh {
                pose.position = matrix.transform_point3(collider.center);
            }
            if let Some(body_pose) = body_pose {
                pose = pose.relative_to(body_pose);
            }
            if let Some(shape) = old
                && shape.scale.abs_diff_eq(scale, TOLERANCE * scale.abs().max_element().max(1.0))
            {
                shape.matrix = matrix;
                shape.body_pose = body_pose;
                if !shape.pose.is_near(pose) {
                    shape.pose = pose;
                    self.move_shape(object);
                }
                continue;
            }
            self.remove_shape(object);
            let handle = self.add_collider(object, &key, mesh, scale, pose);
            self.shapes.insert(object, Shape { key, matrix, body_pose, scale, pose, handle });
        }
    }

    fn move_shape(&mut self, object: EngineObject) {
        let Some(shape) = self.shapes.get(&object) else { return };
        let Some(collider) = shape.handle.and_then(|handle| self.world.colliders.get_mut(handle))
        else {
            return;
        };
        match shape.key.body {
            Some(body) => {
                collider.set_position_wrt_parent(shape.pose.to_rapier());
                if let Some(body) = self.bodies.get_mut(&body) {
                    body.mass_changed = true;
                }
            }
            None => collider.set_position(shape.pose.to_rapier()),
        }
    }

    fn add_collider(
        &mut self,
        object: EngineObject,
        key: &ColliderKey,
        mesh: Option<&Mesh>,
        scale: Vec3,
        pose: Pose,
    ) -> Option<rapier::ColliderHandle> {
        let body = key.body.and_then(|body| self.bodies.get_mut(&body)).map(|body| {
            body.mass_changed = true;
            body.handle
        });
        match build_shape(&key.collider, mesh, scale, key.convex) {
            Ok(builder) => {
                // only triggers tell when something without physics enters
                let types = if key.collider.is_trigger {
                    rapier::ActiveCollisionTypes::all()
                } else {
                    rapier::ActiveCollisionTypes::default()
                };
                let builder = builder
                    .position(pose.to_rapier())
                    .sensor(key.collider.is_trigger)
                    .friction(key.collider.friction.max(0.0))
                    .restitution(key.collider.bounciness.clamp(0.0, 1.0))
                    .active_events(rapier::ActiveEvents::COLLISION_EVENTS)
                    .active_collision_types(types)
                    // `share_mass` sets it
                    .density(0.0);
                let handle = self.world.insert_collider(builder, body);
                self.owners.insert(handle, Owner { object, body: key.body });
                Some(handle)
            }
            Err(e) => {
                report!(Error, "[Physics] {e}");
                None
            }
        }
    }

    fn remove_shape(&mut self, object: EngineObject) {
        let Some(shape) = self.shapes.remove(&object) else { return };
        if let Some(handle) = shape.handle {
            self.world.remove_collider(handle);
            // the next step still tells that it stopped touching
            self.removed.push(handle);
        }
        if let Some(body) = shape.key.body.and_then(|body| self.bodies.get_mut(&body)) {
            body.mass_changed = true;
        }
    }

    /// Divides the mass of a body between its colliders, by their volume.
    fn share_mass(&mut self) {
        let changed: BTreeSet<_> =
            self.bodies.iter().filter(|(_, b)| b.mass_changed).map(|(o, _)| *o).collect();
        if changed.is_empty() {
            return;
        }
        let mut parts: BTreeMap<EngineObject, Vec<(rapier::ColliderHandle, f32)>> = BTreeMap::new();
        for shape in self.shapes.values().filter(|shape| !shape.key.collider.is_trigger) {
            if let (Some(body), Some(handle)) = (shape.key.body, shape.handle)
                && changed.contains(&body)
                && let Some(collider) = self.world.colliders.get(handle)
            {
                let volume = collider.shape().mass_properties(1.0).mass();
                parts.entry(body).or_default().push((handle, volume));
            }
        }

        for object in changed {
            let Some(body) = self.bodies.get_mut(&object) else { continue };
            body.mass_changed = false;
            let mass = body.known.mass.max(MIN_SIZE);
            let parts = parts.remove(&object).unwrap_or_default();
            let volume: f32 = parts.iter().map(|(_, volume)| volume).sum();
            let has_volume = volume.is_finite() && volume > 0.0;
            for (handle, part) in parts {
                if let Some(collider) = self.world.colliders.get_mut(handle) {
                    collider.set_mass(if has_volume { mass * part / volume } else { 0.0 });
                }
            }
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };
            // without a shape it turns like a ball with a radius of 0.5
            let mass = if has_volume { 0.0 } else { mass };
            let inertia = rapier::Vector::splat(mass * 0.1);
            let center = rapier::Vector::ZERO;
            rigid.set_additional_mass_properties(
                rapier::MassProperties::new(center, mass, inertia),
                true,
            );
            // impulses need it before the next step
            rigid.recompute_mass_properties_from_colliders(&self.world.colliders);
        }
    }

    /// Gives the velocities and forces of the scripts to the bodies.
    fn push_bodies(&mut self, components: &mut ComponentManager, delta: f32) {
        for (object, body) in &mut self.bodies {
            let Some(settings) = components.get_mut::<Rigidbody>(*object) else { continue };
            let push = std::mem::take(&mut settings.push);
            let same_movement = settings.velocity == body.known.velocity
                && settings.angular_velocity == body.known.angular_velocity;
            if settings.is_kinematic || (same_movement && push == Push::default()) {
                continue;
            }
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };
            if settings.velocity != body.known.velocity && settings.velocity.is_finite() {
                rigid.set_linvel(vector(settings.velocity), true);
            }
            if settings.angular_velocity != body.known.angular_velocity
                && settings.angular_velocity.is_finite()
            {
                rigid.set_angvel(vector(settings.angular_velocity), true);
            }
            // a force works for the time of this frame, so the frame rate does not matter
            let impulse = push.impulse + push.force * delta;
            let torque = push.torque_impulse + push.torque * delta;
            if impulse.is_finite() {
                rigid.apply_impulse(vector(impulse), true);
            }
            if torque.is_finite() {
                rigid.apply_torque_impulse(vector(torque), true);
            }
        }
    }

    fn step(&mut self) {
        for body in self.bodies.values_mut() {
            if let Some(rigid) = self.world.bodies.get(body.handle) {
                body.previous = Pose::from_rapier(rigid.position());
            }
        }
        self.world.gravity = vector(self.gravity);
        self.world.integration_parameters.dt = STEP;
        let events = EventCollector::default();
        self.world.step_with_events(&(), &events);
        self.hold_in_plane();

        for event in events.0.into_inner().unwrap_or_else(|e| e.into_inner()) {
            let (first, second, flags, started) = match event {
                rapier::CollisionEvent::Started(a, b, flags) => (a, b, flags, true),
                rapier::CollisionEvent::Stopped(a, b, flags) => (a, b, flags, false),
            };
            let (Some(&first), Some(&second)) = (self.owners.get(&first), self.owners.get(&second))
            else {
                continue;
            };
            let is_trigger = flags.contains(rapier::CollisionEventFlags::SENSOR);
            for (owner, other) in [(first, second), (second, first)] {
                let other = other.body.unwrap_or(other.object);
                let mut tell = |object| {
                    self.collisions.push(Collision { object, other, started, is_trigger });
                };
                tell(owner.object);
                // the scripts are often on the object with the Rigidbody
                if let Some(body) = owner.body.filter(|body| *body != owner.object) {
                    tell(body);
                }
            }
        }
        for handle in self.removed.drain(..) {
            self.owners.remove(&handle);
        }
    }

    /// 2D bodies stay at their z position.
    fn hold_in_plane(&mut self) {
        for body in self.bodies.values().filter(|body| body.known.is_flat()) {
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };
            let (mut position, mut velocity) = (rigid.translation(), rigid.linvel());
            let moved = (position.z - body.plane).abs().max(velocity.z.abs()) > PLANE_TOLERANCE;
            if !moved || !rigid.is_dynamic() {
                continue;
            }
            (position.z, velocity.z) = (body.plane, 0.0);
            rigid.set_translation(position, false);
            rigid.set_linvel(velocity, false);
        }
    }

    /// Moves the objects to their bodies.
    fn write_back(&mut self, components: &mut ComponentManager, light: &Mat4) {
        let part = self.waiting / STEP;
        // a parent first, because it also moves its children
        let mut order: Vec<_> = self
            .bodies
            .keys()
            .map(|object| (ancestors(components, *object).count(), *object))
            .collect();
        order.sort_unstable();

        for (_, object) in order {
            let Some(body) = self.bodies.get_mut(&object) else { continue };
            let Some(rigid) = self.world.bodies.get(body.handle) else { continue };
            let Some(settings) = components.get_mut::<Rigidbody>(object) else { continue };
            if !settings.is_kinematic {
                settings.velocity = from_vector(rigid.linvel());
                settings.angular_velocity = from_vector(rigid.angvel());
            }
            body.known = settings.clone();
            if settings.is_kinematic {
                continue;
            }

            let current = Pose::from_rapier(rigid.position());
            let shown = Pose {
                position: body.previous.position.lerp(current.position, part),
                rotation: body.previous.rotation.slerp(current.rotation, part),
            };
            if !shown.position.is_finite() || !shown.rotation.is_finite() {
                continue;
            }
            let matrix = world_matrix(components, light, object);
            // an object at rest keeps its exact values
            if matrix == body.matrix && shown.is_near(body.pose) && !rigid.is_moving() {
                continue;
            }
            let Some(transform) = components.get::<Transform>(object) else { continue };
            let parent = parent_matrix(components, light, transform);
            let Some(parent_pose) = Pose::from_matrix(parent) else { continue };
            if parent.determinant() == 0.0 {
                continue;
            }
            let position = parent.inverse().transform_point3(shown.position);
            let rotation = parent_pose.rotation.inverse() * shown.rotation;
            let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
            let Some(transform) = components.get_mut::<Transform>(object) else { continue };
            transform.position = position;
            transform.rotation = Vec3::new(x, y, z).map(f32::to_degrees);
            body.matrix = world_matrix(components, light, object);
            body.pose = shown;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::systems::TransformSystem;
    use crate::geometry::Primitive;
    use crate::sprite::SpriteRender;

    /// A scene without a window.
    #[derive(Default)]
    struct World {
        objects: EngineObjectManager,
        components: ComponentManager,
        physics: PhysicsWorld,
        collisions: Vec<Collision>,
    }

    impl World {
        fn add(&mut self, position: Vec3, shape: ColliderShape) -> EngineObject {
            let object = self.objects.create_engine_object("object");
            self.components.add(object, Transform::at(position));
            self.components.add(object, Collider::new(shape));
            object
        }

        fn add_body(&mut self, position: Vec3, shape: ColliderShape) -> EngineObject {
            let object = self.add(position, shape);
            self.components.add(object, Rigidbody::default());
            object
        }

        fn add_ground(&mut self) -> EngineObject {
            let size = Vec3::new(50.0, 1.0, 50.0);
            self.add(Vec3::new(0.0, -0.5, 0.0), ColliderShape::Box { size })
        }

        fn run(&mut self, seconds: f32, delta: f32) {
            for _ in 0..(seconds / delta).round() as usize {
                TransformSystem::update_all(&mut self.components, &Mat4::IDENTITY);
                let Self { objects, components, physics, .. } = self;
                physics.update(components, objects, &Mat4::IDENTITY, delta);
                self.collisions.extend(self.physics.take_collisions());
            }
            TransformSystem::update_all(&mut self.components, &Mat4::IDENTITY);
        }

        fn transform(&mut self, object: EngineObject) -> &mut Transform {
            self.components.get_mut(object).unwrap()
        }

        fn body(&mut self, object: EngineObject) -> &mut Rigidbody {
            self.components.get_mut(object).unwrap()
        }

        fn position(&mut self, object: EngineObject) -> Vec3 {
            self.transform(object).world_matrix().w_axis.truncate()
        }
    }

    const CUBE: ColliderShape = ColliderShape::Box { size: Vec3::ONE };
    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn every_shape_falls_and_rests_on_the_ground() {
        let mut world = World::default();
        let ground = world.add_ground();
        let ball = ColliderShape::Sphere { radius: 0.25 };
        let capsule = ColliderShape::Capsule { radius: 0.5, height: 1.0 };
        let objects = [
            (world.add_body(Vec3::new(0.0, 4.0, 0.0), CUBE), 0.5),
            (world.add_body(Vec3::new(5.0, 4.0, 0.0), ball), 0.5),
            (world.add_body(Vec3::new(10.0, 4.0, 0.0), capsule), 1.0),
            (world.add_body(Vec3::new(15.0, 4.0, 0.0), ColliderShape::Mesh), 0.5),
        ];
        world.transform(objects[1].0).scale = Vec3::splat(2.0);
        // a capsule does not stay on its round end
        world.body(objects[2].0).freeze_rotation = [true; 3];
        world.components.add(objects[3].0, Mesh::from_primitive(Primitive::Cube));
        world.run(5.0, FRAME);
        for (object, height) in objects {
            let position = world.position(object);
            assert!((position.y - height).abs() < 0.02, "{object:?} is at {position}");
            let velocity = world.body(object).velocity;
            assert!(velocity.length() < 0.01, "{object:?} {position} moves {velocity}");
            for (object, other) in [(object, ground), (ground, object)] {
                let collision = Collision { object, other, started: true, is_trigger: false };
                assert_eq!(world.collisions.iter().filter(|c| **c == collision).count(), 1);
            }
        }
        // the scale is not touched
        assert_eq!(world.transform(objects[1].0).scale, Vec3::splat(2.0));

        // without the ground they fall again
        world.components.remove(ground, std::any::TypeId::of::<Collider>());
        world.run(1.0, FRAME);
        assert!(objects.into_iter().all(|(object, _)| world.position(object).y < -1.0));
    }

    #[test]
    fn a_mesh_ground_holds_a_cube() {
        let mut world = World::default();
        let ground = world.add(Vec3::ZERO, ColliderShape::Mesh);
        world
            .components
            .add(ground, Mesh::from_primitive(Primitive::Plane { size: 10.0, segments: 1 }));
        let cube = world.add_body(Vec3::new(0.3, 3.0, 0.2), CUBE);
        world.run(4.0, FRAME);
        assert!((world.position(cube).y - 0.5).abs() < 0.03);
    }

    #[test]
    fn the_frame_rate_does_not_change_the_result() {
        let places = [30.0, 60.0, 144.0].map(|frames| {
            let mut world = World::default();
            let cube = world.add_body(Vec3::ZERO, CUBE);
            world.body(cube).use_gravity = false;
            world.body(cube).mass = 2.0;
            for _ in 0..frames as usize {
                world.body(cube).add_force(Vec3::X * 4.0);
                world.run(1.0 / frames, 1.0 / frames);
            }
            world.position(cube).x
        });
        // half of a * t * t
        assert!(places.iter().all(|x| (x - 1.0).abs() < 0.06), "{places:?}");
    }

    #[test]
    fn the_mass_is_shared_between_the_colliders() {
        let mut world = World::default();
        let cube = world.add_body(Vec3::ZERO, CUBE);
        let child = world.add(Vec3::X * 2.0, CUBE);
        let light = Mat4::IDENTITY;
        TransformSystem::set_parent(
            &mut world.components,
            &light,
            child,
            Some(Parent::Object(cube)),
        );
        let empty = world.add_body(Vec3::Z * 9.0, CUBE);
        world.components.remove(empty, std::any::TypeId::of::<Collider>());
        for object in [cube, empty] {
            world.body(object).mass = 2.0;
            world.body(object).use_gravity = false;
            world.body(object).add_impulse(Vec3::Y * 10.0);
        }
        world.run(FRAME, FRAME);
        for object in [cube, empty] {
            assert!((world.body(object).velocity.y - 5.0).abs() < 1e-3);
        }
        // the child is part of the body
        assert_eq!(world.transform(child).position, Vec3::X * 2.0);
        assert!(world.collisions.is_empty());
    }

    #[test]
    fn a_child_of_a_turned_and_scaled_parent_falls_down() {
        let mut world = World::default();
        let parent = world.objects.create_engine_object("parent");
        let mut transform = Transform::at(Vec3::new(3.0, 1.0, 0.0));
        transform.rotation = Vec3::new(0.0, 0.0, 90.0);
        transform.scale = Vec3::splat(2.0);
        world.components.add(parent, transform);
        let cube = world.add_body(Vec3::new(3.0, 11.0, 0.0), CUBE);
        let light = Mat4::IDENTITY;
        TransformSystem::set_parent(
            &mut world.components,
            &light,
            cube,
            Some(Parent::Object(parent)),
        );
        world.run(1.0, FRAME);
        let position = world.position(cube);
        assert!((position.x - 3.0).abs() < 1e-3 && (5.5..6.6).contains(&position.y), "{position}");
        assert!(world.transform(cube).scale.abs_diff_eq(Vec3::splat(0.5), 1e-4));
    }

    #[test]
    fn a_trigger_tells_who_enters_and_leaves() {
        let mut world = World::default();
        let zone = world.add(Vec3::ZERO, CUBE);
        world.components.get_mut::<Collider>(zone).unwrap().is_trigger = true;
        let ball = world.add_body(Vec3::Y * 3.0, ColliderShape::Sphere { radius: 0.2 });
        world.run(2.0, FRAME);
        assert!(world.position(ball).y < -5.0);
        let told: Vec<_> = world.collisions.iter().filter(|c| c.object == zone).collect();
        assert_eq!(told.iter().map(|c| c.started).collect::<Vec<_>>(), [true, false]);
        assert!(told.iter().all(|c| c.is_trigger && c.other == ball));
    }

    #[test]
    fn scripts_can_move_bodies() {
        let mut world = World::default();
        world.add_ground();
        let cube = world.add_body(Vec3::Y * 0.5, CUBE);
        let wall = world.add_body(Vec3::new(-3.0, 0.5, 0.0), CUBE);
        world.body(wall).is_kinematic = true;
        world.run(1.0, FRAME);
        // a kinematic body pushes the cube
        for _ in 0..120 {
            world.transform(wall).position.x += 0.03;
            world.run(FRAME, FRAME);
        }
        assert!((world.position(wall).x - 0.6).abs() < 1e-3);
        assert!(world.position(cube).x > 1.5);

        world.transform(cube).position = Vec3::new(10.0, 5.0, 0.0);
        world.run(FRAME, FRAME);
        assert!(world.position(cube).abs_diff_eq(Vec3::new(10.0, 5.0, 0.0), 0.05));
        world.run(3.0, FRAME);
        assert!((world.position(cube).y - 0.5).abs() < 0.02);
    }

    #[test]
    fn frozen_axes_do_not_move() {
        let mut world = World::default();
        let cube = world.add_body(Vec3::ZERO, CUBE);
        world.body(cube).freeze_position = [false, true, false];
        world.body(cube).freeze_rotation = [true; 3];
        world.body(cube).velocity = Vec3::X;
        world.body(cube).add_torque_impulse(Vec3::ONE);
        world.run(1.0, FRAME);
        let position = world.position(cube);
        assert!(position.y.abs() < 1e-4 && (position.x - 1.0).abs() < 0.05, "{position}");
        assert!(world.transform(cube).rotation.length() < 1e-3);
    }

    #[test]
    fn flat_bodies_stay_in_their_plane() {
        let mut world = World::default();
        let sprite = SpriteRender::default();
        let shape = Collider::fit_bounds(sprite.bounds()).shape;
        assert_eq!(shape, CUBE);
        world
            .add(Vec3::new(0.0, -0.5, 0.0), ColliderShape::Box { size: Vec3::new(50.0, 1.0, 1.0) });
        // a leaning pile that falls apart, a little out of line
        let pile: Vec<_> = (0..8)
            .map(|index| {
                let place = index as f32;
                let position = Vec3::new(place * 0.3, 0.6 + place * 1.1, place * 0.02);
                let object = world.add_body(position, shape);
                *world.body(object) = Rigidbody::flat();
                (object, position)
            })
            .collect();
        world.body(pile[0].0).add_torque_impulse(Vec3::ONE);
        world.body(pile[7].0).add_impulse(Vec3::Z);
        world.run(6.0, FRAME);
        for (object, start) in pile {
            let position = world.position(object);
            assert!((position.z - start.z).abs() < 1e-3 && position.y > 0.4, "{position}");
            // the friction stopped it near the pile
            let speed = world.body(object).velocity.length();
            assert!(position.x.abs() < 20.0 && speed < 0.1, "{position} {speed}");
            let rotation = world.transform(object).rotation;
            assert!(rotation.truncate().length() < 0.1, "{rotation}");
        }
    }

    #[test]
    fn a_ray_finds_the_nearest_collider() {
        let mut world = World::default();
        let ground = world.add_ground();
        let cube = world.add(Vec3::Y * 3.0, CUBE);
        world.run(FRAME, FRAME);
        let from = Vec3::Y * 10.0;
        let hit = world.physics.raycast(from, Vec3::NEG_Y * 5.0, 100.0, None).unwrap();
        assert_eq!((hit.object, hit.normal), (cube, Vec3::Y));
        assert!((hit.distance - 6.5).abs() < 1e-3 && (hit.point.y - 3.5).abs() < 1e-3);
        let hit = world.physics.raycast(from, Vec3::NEG_Y, 100.0, Some(cube)).unwrap();
        assert_eq!(hit.object, ground);
        assert_eq!(world.physics.raycast(from, Vec3::NEG_Y, 5.0, None), None);
        assert_eq!(world.physics.raycast(from, Vec3::ZERO, 5.0, None), None);
    }

    #[test]
    fn objects_at_rest_sleep_and_wake_up() {
        let mut world = World::default();
        world.add_ground();
        let [low, high] = [0.5, 1.5].map(|y| world.add_body(Vec3::Y * y, CUBE));
        // colliders on a turned child must not count as moving
        world.transform(low).rotation.y = 33.0;
        let child = world.add(Vec3::new(0.0, 0.5, 0.0), ColliderShape::Sphere { radius: 0.2 });
        TransformSystem::update_all(&mut world.components, &Mat4::IDENTITY);
        TransformSystem::set_parent(
            &mut world.components,
            &Mat4::IDENTITY,
            child,
            Some(Parent::Object(low)),
        );
        let sleeping = |world: &World| {
            world.physics.world.bodies.iter().filter(|(_, body)| body.is_sleeping()).count()
        };
        world.run(4.0, FRAME);
        assert_eq!(sleeping(&world), 2);
        let place = world.transform(high).position;
        world.run(1.0, FRAME);
        assert_eq!(world.transform(high).position, place);

        world.body(high).add_impulse(Vec3::Y * 4.0);
        world.run(0.2, FRAME);
        assert!(world.position(high).y > 1.8);
    }
}
