use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

use glam::{Mat4, Vec2, Vec3Swizzles};
use rapier2d::prelude as rapier;

use super::collider_2d::{is_convex, triangles};
use super::rigidbody_2d::Push2D;
use super::world::{MAX_DELTA, MIN_SIZE, STEP, ancestors, parent_matrix, world_matrix};
use super::{Collider2D, Collider2DShape, Collision, Rigidbody, Rigidbody2D};
use crate::component::{Component, Transform};
use crate::ecs::EngineObject;
use crate::ecs::manager::{ComponentManager, EngineObjectManager, seek};

/// A difference below this comes from rounding.
const TOLERANCE: f32 = 1e-4;
/// Marks the colliders that others only land on.
const ONE_WAY: u128 = 1;
/// How much the floor of a one-way platform can lean, in radians.
const ONE_WAY_ANGLE: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastHit2D {
    /// The object with the collider.
    pub object: EngineObject,
    pub point: Vec2,
    pub normal: Vec2,
    pub distance: f32,
}

/// The active objects with this component, sorted, with a place in the world.
fn active_parts<'a, T: Component>(
    components: &'a ComponentManager,
    objects: &EngineObjectManager,
) -> Vec<(EngineObject, &'a T, &'a Transform)> {
    let mut parts = components.active_with_transform::<T>();
    parts.retain(|(object, _, transform)| {
        transform.world_matrix().is_finite() && objects.is_active(*object)
    });
    parts
}

/// The shortest way from one angle to another.
fn turn_between(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// A place in the world, without a scale and without z.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    position: Vec2,
    /// In radians, against the clock.
    angle: f32,
}

impl Pose {
    /// The matrix must be finite, see `active_parts`.
    fn from_matrix(matrix: Mat4) -> Self {
        let (_, rotation, position) = matrix.to_scale_rotation_translation();
        // only the part of the rotation around z
        let angle = 2.0 * rotation.z.atan2(rotation.w);
        let angle = if angle.is_finite() { angle } else { 0.0 };
        Self { position: position.xy(), angle }
    }

    fn from_rapier(pose: &rapier::Pose) -> Self {
        Self { position: from_vector(pose.translation), angle: pose.rotation.angle() }
    }

    fn to_rapier(self) -> rapier::Pose {
        rapier::Pose::new(vector(self.position), self.angle)
    }

    /// This place as seen from `other`.
    fn relative_to(self, other: Self) -> Self {
        let back = Vec2::from_angle(-other.angle);
        Self {
            position: back.rotate(self.position - other.position),
            angle: self.angle - other.angle,
        }
    }

    /// Adds the movement from `old` to `new`.
    fn moved(self, old: Self, new: Self) -> Self {
        Self {
            position: self.position + new.position - old.position,
            angle: self.angle + new.angle - old.angle,
        }
    }

    fn is_near(self, other: Self) -> bool {
        self.position.abs_diff_eq(other.position, TOLERANCE)
            && turn_between(self.angle, other.angle).abs() < TOLERANCE
    }
}

struct Body {
    handle: rapier::RigidBodyHandle,
    /// The component as it was after the last frame, to find what a script changed.
    known: Rigidbody2D,
    matrix: Mat4,
    pose: Pose,
    /// Where it was one step ago. The picture is between the two.
    previous: Pose,
    mass_changed: bool,
    is_new: bool,
    has_parent: bool,
    /// Since the last frame only the physics moved it, so its own shape is still right.
    untouched: bool,
}

struct Shape {
    /// What it was built from. It is built again when one of these changes.
    collider: Collider2D,
    body: Option<EngineObject>,
    scale: Vec2,
    /// Where the object and its body were when this was checked.
    matrix: Mat4,
    body_pose: Option<Pose>,
    pose: Pose,
    /// None when the shape could not be built.
    handle: Option<rapier::ColliderHandle>,
}

#[derive(Clone, Copy)]
struct Owner {
    object: EngineObject,
    body: Option<EngineObject>,
}

/// The objects in the 2D physics. It is a world of its own: nothing here touches the 3D physics.
/// It is filled while the scene plays and empty when it stops.
pub struct PhysicsWorld2D {
    pub gravity: Vec2,
    world: rapier::PhysicsWorld,
    bodies: BTreeMap<EngineObject, Body>,
    shapes: BTreeMap<EngineObject, Shape>,
    owners: HashMap<rapier::ColliderHandle, Owner>,
    removed: Vec<rapier::ColliderHandle>,
    collisions: Vec<Collision>,
    /// Objects with a 3D body too. Only the 3D one works.
    doubled: BTreeSet<EngineObject>,
    /// The time that is not simulated yet.
    waiting: f32,
}

impl Default for PhysicsWorld2D {
    fn default() -> Self {
        Self {
            gravity: Vec2::new(0.0, -9.81),
            world: rapier::PhysicsWorld::default(),
            bodies: BTreeMap::new(),
            shapes: BTreeMap::new(),
            owners: HashMap::new(),
            removed: Vec::new(),
            collisions: Vec::new(),
            doubled: BTreeSet::new(),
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

/// Lets objects pass through a one-way platform from below.
struct OneWay;

impl rapier::PhysicsHooks for OneWay {
    fn modify_solver_contacts(&self, context: &mut rapier::ContactModificationContext) {
        let (Some(first), Some(second)) =
            (context.colliders.get(context.collider1), context.colliders.get(context.collider2))
        else {
            return;
        };
        let up = |collider: &rapier::Collider| {
            let angle = collider.position().rotation.angle();
            Vec2::from_angle(angle).rotate(Vec2::Y)
        };
        // Rapier wants the direction out of the first collider, as this one sees it
        let direction = if first.user_data == ONE_WAY {
            up(first)
        } else if second.user_data == ONE_WAY {
            -up(second)
        } else {
            return;
        };
        let angle = first.position().rotation.angle();
        let direction = Vec2::from_angle(-angle).rotate(direction);
        context.update_as_oneway_platform(vector(direction), ONE_WAY_ANGLE);
    }
}

/// Rapier has its own version of glam, so the values are copied.
fn vector(value: Vec2) -> rapier::Vector {
    rapier::Vector::from_array(value.to_array())
}

fn from_vector(value: rapier::Vector) -> Vec2 {
    Vec2::from_array(value.to_array())
}

fn build_shape(shape: &Collider2DShape, scale: Vec2) -> Result<rapier::ColliderBuilder, String> {
    let size = |value: f32| value.abs().max(MIN_SIZE);
    match shape {
        Collider2DShape::Box { size: sides } => {
            let half = (*sides * scale / 2.0).map(size);
            Ok(rapier::ColliderBuilder::cuboid(half.x, half.y))
        }
        Collider2DShape::Circle { radius } => {
            Ok(rapier::ColliderBuilder::ball(size(radius * scale.abs().max_element())))
        }
        Collider2DShape::Capsule { radius, height } => Ok(rapier::ColliderBuilder::capsule_y(
            size(height * scale.y / 2.0),
            size(radius * scale.x),
        )),
        Collider2DShape::Polygon { points } => {
            let points: Vec<_> = points.iter().map(|point| *point * scale).collect();
            let error = "a Polygon needs 3 corners or more, and its sides must not cross";
            let parts = triangles(&points).ok_or(error)?;
            if is_convex(&points) {
                let points: Vec<_> = points.into_iter().map(vector).collect();
                return rapier::ColliderBuilder::convex_hull(&points).ok_or(error.into());
            }
            let parts = parts.into_iter().map(|corners| {
                let [a, b, c] = corners.map(vector);
                (rapier::Pose::IDENTITY, rapier::SharedShape::triangle(a, b, c))
            });
            Ok(rapier::ColliderBuilder::compound(parts.collect()))
        }
    }
}

fn apply_settings(rigid: &mut rapier::RigidBody, settings: &Rigidbody2D) {
    let body_type = if settings.is_kinematic {
        rapier::RigidBodyType::KinematicPositionBased
    } else {
        rapier::RigidBodyType::Dynamic
    };
    if rigid.body_type() != body_type {
        rigid.set_body_type(body_type, true);
        rigid.set_next_kinematic_position(*rigid.position());
    }
    rigid.set_gravity_scale(settings.gravity_scale, true);
    rigid.set_linear_damping(settings.drag.max(0.0));
    rigid.set_angular_damping(settings.angular_drag.max(0.0));
    rigid.enable_ccd(settings.continuous);

    use rapier::LockedAxes;
    let mut locked = LockedAxes::empty();
    locked.set(LockedAxes::TRANSLATION_LOCKED_X, settings.freeze_position[0]);
    locked.set(LockedAxes::TRANSLATION_LOCKED_Y, settings.freeze_position[1]);
    locked.set(LockedAxes::ROTATION_LOCKED_Z, settings.freeze_rotation);
    rigid.set_locked_axes(locked, true);
}

impl PhysicsWorld2D {
    /// The first `Collider2D` on the way, without triggers. `ignore` is often the object that asks.
    /// Nothing is found before the first frame of physics.
    pub fn raycast(
        &self,
        origin: Vec2,
        direction: Vec2,
        max_distance: f32,
        ignore: Option<EngineObject>,
    ) -> Option<RaycastHit2D> {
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
        Some(RaycastHit2D {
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
        self.doubled.clear();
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
        let mut active = active_parts::<Rigidbody2D>(components, objects);
        if components.has_any::<Rigidbody>() {
            active.retain(|(object, ..)| {
                let is_double = components.get::<Rigidbody>(*object).is_some();
                if is_double && self.doubled.insert(*object) {
                    report!(
                        Warning,
                        "[Physics] {} has a Rigidbody and a Rigidbody2D. Only the Rigidbody works",
                        objects.name(*object)
                    );
                }
                !is_double
            });
        }
        let world = &mut self.world;
        if !self.bodies.keys().eq(active.iter().map(|(object, ..)| object)) {
            self.bodies.retain(|object, body| {
                let keep = active.binary_search_by_key(object, |(object, ..)| *object).is_ok();
                if !keep {
                    // the colliders are built again without a body
                    world.remove_body_with_colliders(body.handle, false);
                }
                keep
            });
            for (object, _, transform) in &active {
                self.bodies.entry(*object).or_insert_with(|| {
                    let matrix = transform.world_matrix();
                    let pose = Pose::from_matrix(matrix);
                    let builder = rapier::RigidBodyBuilder::dynamic().pose(pose.to_rapier());
                    Body {
                        handle: world.insert_body(builder),
                        known: Rigidbody2D::default(),
                        matrix,
                        pose,
                        previous: pose,
                        mass_changed: true,
                        is_new: true,
                        has_parent: false,
                        untouched: false,
                    }
                });
            }
        }

        // both have the same objects in the same order now
        for (body, (_, settings, transform)) in self.bodies.values_mut().zip(active) {
            let matrix = transform.world_matrix();
            let is_new = std::mem::take(&mut body.is_new);
            body.has_parent = transform.parent().is_some();
            let same_settings = settings.same_settings(&body.known);
            body.untouched = !is_new && body.matrix == matrix;
            if body.untouched && same_settings {
                continue;
            }
            // Rapier checks a body again after `get_mut`, so only ask when it changed
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };

            if is_new || !same_settings {
                apply_settings(rigid, settings);
                body.mass_changed = true;
                let Rigidbody2D { velocity, angular_velocity, .. } = body.known;
                body.known = Rigidbody2D { velocity, angular_velocity, ..settings.clone() };
            }
            if body.matrix != matrix {
                // a script moved the object
                let pose = Pose::from_matrix(matrix);
                if settings.is_kinematic {
                    rigid.set_next_kinematic_position(pose.to_rapier());
                } else if !pose.is_near(body.pose) {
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
        let active = active_parts::<Collider2D>(components, objects);
        if !self.shapes.keys().eq(active.iter().map(|(object, ..)| object)) {
            let is_gone = |object: &EngineObject| {
                active.binary_search_by_key(object, |(object, ..)| *object).is_err()
            };
            let old: Vec<_> = self.shapes.keys().copied().filter(is_gone).collect();
            for object in old {
                self.remove_shape(object);
            }
        }

        let mut checked = Vec::new();
        let mut bodies = self.bodies.iter().map(|(object, body)| (*object, body)).peekable();
        let mut shapes = self.shapes.iter_mut().map(|(object, shape)| (*object, shape)).peekable();
        for (object, collider, transform) in active {
            let matrix = transform.world_matrix();
            let body = seek(&mut bodies, object);
            // most shapes are on the object of their body and only move with it
            if let Some(shape) = seek(&mut shapes, object)
                && shape.collider == *collider
                && let Some(body) = body.filter(|body| body.untouched)
                && shape.body == Some(object)
            {
                shape.matrix = matrix;
                shape.body_pose = Some(body.pose);
                continue;
            }
            checked.push((object, collider, matrix));
        }

        for (object, collider, matrix) in checked {
            let body =
                ancestors(components, object).find(|object| self.bodies.contains_key(object));
            let body_pose = body.and_then(|body| self.bodies.get(&body)).map(|body| body.pose);
            let old = self
                .shapes
                .get_mut(&object)
                .filter(|shape| shape.body == body && shape.collider == *collider);
            if old.as_ref().is_some_and(|s| s.matrix == matrix && s.body_pose == body_pose) {
                continue;
            }

            let mut pose = Pose::from_matrix(matrix);
            pose.position = matrix.transform_point3(collider.center.extend(0.0)).xy();
            let scale = matrix.to_scale_rotation_translation().0.xy();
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
            let handle = self.add_collider(object, collider, body, scale, pose);
            let collider = collider.clone();
            self.shapes
                .insert(object, Shape { collider, body, scale, matrix, body_pose, pose, handle });
        }
    }

    fn move_shape(&mut self, object: EngineObject) {
        let Some(shape) = self.shapes.get(&object) else { return };
        let Some(collider) = shape.handle.and_then(|handle| self.world.colliders.get_mut(handle))
        else {
            return;
        };
        match shape.body {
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
        collider: &Collider2D,
        body: Option<EngineObject>,
        scale: Vec2,
        pose: Pose,
    ) -> Option<rapier::ColliderHandle> {
        let parent = body.and_then(|body| self.bodies.get_mut(&body)).map(|body| {
            body.mass_changed = true;
            body.handle
        });
        let builder = build_shape(&collider.shape, scale)
            .inspect_err(|e| report!(Error, "[Physics] {e}"))
            .ok()?;
        // only triggers tell when something without physics enters
        let types = if collider.is_trigger {
            rapier::ActiveCollisionTypes::all()
        } else {
            rapier::ActiveCollisionTypes::default()
        };
        let (hooks, mark) = if collider.one_way {
            (rapier::ActiveHooks::MODIFY_SOLVER_CONTACTS, ONE_WAY)
        } else {
            (rapier::ActiveHooks::empty(), 0)
        };
        let builder = builder
            .position(pose.to_rapier())
            .sensor(collider.is_trigger)
            .friction(collider.friction.max(0.0))
            .restitution(collider.bounciness.clamp(0.0, 1.0))
            .active_events(rapier::ActiveEvents::COLLISION_EVENTS)
            .active_collision_types(types)
            .active_hooks(hooks)
            .user_data(mark)
            // `share_mass` sets it
            .density(0.0);
        let handle = self.world.insert_collider(builder, parent);
        self.owners.insert(handle, Owner { object, body });
        Some(handle)
    }

    fn remove_shape(&mut self, object: EngineObject) {
        let Some(shape) = self.shapes.remove(&object) else { return };
        if let Some(handle) = shape.handle {
            self.world.remove_collider(handle);
            // the next step still tells that it stopped touching
            self.removed.push(handle);
        }
        if let Some(body) = shape.body.and_then(|body| self.bodies.get_mut(&body)) {
            body.mass_changed = true;
        }
    }

    /// Divides the mass of a body between its colliders, by their area.
    fn share_mass(&mut self) {
        let changed: BTreeSet<_> =
            self.bodies.iter().filter(|(_, b)| b.mass_changed).map(|(o, _)| *o).collect();
        if changed.is_empty() {
            return;
        }
        let mut parts: BTreeMap<EngineObject, Vec<(rapier::ColliderHandle, f32)>> = BTreeMap::new();
        for shape in self.shapes.values().filter(|shape| !shape.collider.is_trigger) {
            if let (Some(body), Some(handle)) = (shape.body, shape.handle)
                && changed.contains(&body)
                && let Some(collider) = self.world.colliders.get(handle)
            {
                let area = collider.shape().mass_properties(1.0).mass();
                parts.entry(body).or_default().push((handle, area));
            }
        }

        for object in changed {
            let Some(body) = self.bodies.get_mut(&object) else { continue };
            body.mass_changed = false;
            let mass = body.known.mass.max(MIN_SIZE);
            let parts = parts.remove(&object).unwrap_or_default();
            let area: f32 = parts.iter().map(|(_, area)| area).sum();
            let has_area = area.is_finite() && area > 0.0;
            for (handle, part) in parts {
                if let Some(collider) = self.world.colliders.get_mut(handle) {
                    collider.set_mass(if has_area { mass * part / area } else { 0.0 });
                }
            }
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };
            // without a shape it turns like a disc with a radius of about 0.5
            let mass = if has_area { 0.0 } else { mass };
            let properties = rapier::MassProperties::new(rapier::Vector::ZERO, mass, mass * 0.1);
            rigid.set_additional_mass_properties(properties, true);
            // impulses need it before the next step
            rigid.recompute_mass_properties_from_colliders(&self.world.colliders);
        }
    }

    /// Gives the velocities and forces of the scripts to the bodies.
    fn push_bodies(&mut self, components: &mut ComponentManager, delta: f32) {
        for (object, body) in &mut self.bodies {
            let Some(settings) = components.get_mut::<Rigidbody2D>(*object) else { continue };
            let push = std::mem::take(&mut settings.push);
            let same_movement = settings.velocity == body.known.velocity
                && settings.angular_velocity == body.known.angular_velocity;
            if settings.is_kinematic || (same_movement && push == Push2D::default()) {
                continue;
            }
            let Some(rigid) = self.world.bodies.get_mut(body.handle) else { continue };
            if settings.velocity != body.known.velocity && settings.velocity.is_finite() {
                rigid.set_linvel(vector(settings.velocity), true);
            }
            if settings.angular_velocity != body.known.angular_velocity
                && settings.angular_velocity.is_finite()
            {
                rigid.set_angvel(settings.angular_velocity, true);
            }
            // a force works for the time of this frame, so the frame rate does not matter
            let impulse = push.impulse + push.force * delta;
            let torque = push.torque_impulse + push.torque * delta;
            if impulse.is_finite() {
                rigid.apply_impulse(vector(impulse), true);
            }
            if torque.is_finite() {
                rigid.apply_torque_impulse(torque, true);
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
        self.world.step_with_events(&OneWay, &events);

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
                // the scripts are often on the object with the Rigidbody2D
                if let Some(body) = owner.body.filter(|body| *body != owner.object) {
                    tell(body);
                }
            }
        }
        for handle in self.removed.drain(..) {
            self.owners.remove(&handle);
        }
    }

    /// Moves the objects to their bodies. Their z position and the other rotations stay.
    fn write_back(&mut self, components: &mut ComponentManager, light: &Mat4) {
        let part = self.waiting / STEP;
        for (object, body) in self.bodies.iter_mut().filter(|(_, body)| !body.has_parent) {
            let Some(rigid) = self.world.bodies.get(body.handle) else { continue };
            Self::move_object(components, light, *object, body, rigid, part);
        }
        // a parent first, because it also moves its children
        let children = self.bodies.iter().filter(|(_, body)| body.has_parent);
        let mut children: Vec<_> =
            children.map(|(o, _)| (ancestors(components, *o).count(), *o)).collect();
        children.sort_unstable();
        for (_, object) in children {
            if let Some(body) = self.bodies.get_mut(&object)
                && let Some(rigid) = self.world.bodies.get(body.handle)
            {
                Self::move_object(components, light, object, body, rigid, part);
            }
        }
    }

    fn move_object(
        components: &mut ComponentManager,
        light: &Mat4,
        object: EngineObject,
        body: &mut Body,
        rigid: &rapier::RigidBody,
        part: f32,
    ) {
        let velocity = from_vector(rigid.linvel());
        let is_settled = body.untouched
            && !body.has_parent
            && velocity == body.known.velocity
            && rigid.angvel() == body.known.angular_velocity;
        if is_settled
            && !rigid.is_moving()
            && Pose::from_rapier(rigid.position()) == body.previous
            && body.previous.is_near(body.pose)
        {
            return;
        }
        let Some(settings) = components.get_mut::<Rigidbody2D>(object) else { return };
        if !settings.is_kinematic {
            settings.velocity = velocity;
            settings.angular_velocity = rigid.angvel();
        }
        body.known = settings.clone();
        if settings.is_kinematic {
            return;
        }

        let current = Pose::from_rapier(rigid.position());
        let turn = turn_between(body.previous.angle, current.angle);
        let shown = Pose {
            position: body.previous.position.lerp(current.position, part),
            angle: body.previous.angle + turn * part,
        };
        if !shown.position.is_finite() || !shown.angle.is_finite() {
            return;
        }
        // nothing else moved it since the start of this update
        let matrix =
            if body.has_parent { world_matrix(components, light, object) } else { body.matrix };
        // an object at rest keeps its exact values
        if matrix == body.matrix && shown.is_near(body.pose) && !rigid.is_moving() {
            return;
        }
        if !body.has_parent {
            let Some(transform) = components.get_mut::<Transform>(object) else { return };
            transform.position = shown.position.extend(matrix.w_axis.z);
            transform.rotation.z = turn_between(0.0, shown.angle).to_degrees();
            body.matrix = transform.local_matrix();
            body.pose = shown;
            return;
        }
        let Some(transform) = components.get::<Transform>(object) else { return };
        let parent = parent_matrix(components, light, transform);
        if !parent.is_finite() || parent.determinant() == 0.0 {
            return;
        }
        let parent_pose = Pose::from_matrix(parent);
        let place = shown.position.extend(matrix.w_axis.z);
        let angle = turn_between(0.0, shown.angle - parent_pose.angle).to_degrees();
        let Some(transform) = components.get_mut::<Transform>(object) else { return };
        transform.position = parent.inverse().transform_point3(place);
        transform.rotation.z = angle;
        body.matrix = world_matrix(components, light, object);
        body.pose = shown;
    }
}
