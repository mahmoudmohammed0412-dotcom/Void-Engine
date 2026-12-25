use glam::{Mat4, Vec2, Vec3};

use super::*;
use crate::component::{Parent, Transform};
use crate::ecs::EngineObject;
use crate::ecs::manager::{ComponentManager, EngineObjectManager};
use crate::ecs::systems::TransformSystem;

const FRAME: f32 = 1.0 / 60.0;

/// A scene without a window.
#[derive(Default)]
struct World {
    objects: EngineObjectManager,
    components: ComponentManager,
    physics: PhysicsWorld2D,
    collisions: Vec<Collision>,
}

fn square(size: f32) -> Collider2DShape {
    Collider2DShape::Box { size: Vec2::splat(size) }
}

impl World {
    fn add(&mut self, position: Vec3, shape: Collider2DShape) -> EngineObject {
        let object = self.objects.create_engine_object("object");
        self.components.add(object, Transform::at(position));
        self.components.add(object, Collider2D::new(shape));
        object
    }

    fn add_body(&mut self, position: Vec3, shape: Collider2DShape) -> EngineObject {
        let object = self.add(position, shape);
        self.components.add(object, Rigidbody2D::default());
        object
    }

    /// Its upper side is at 0.
    fn add_ground(&mut self) -> EngineObject {
        let shape = Collider2DShape::Box { size: Vec2::new(100.0, 1.0) };
        self.add(Vec3::new(0.0, -0.5, 0.0), shape)
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / FRAME).round() as usize {
            TransformSystem::update_all(&mut self.components, &Mat4::IDENTITY);
            let Self { objects, components, physics, .. } = self;
            physics.update(components, objects, &Mat4::IDENTITY, FRAME);
            self.collisions.extend(self.physics.take_collisions());
        }
        TransformSystem::update_all(&mut self.components, &Mat4::IDENTITY);
    }

    fn get<T: crate::component::Component>(&mut self, object: EngineObject) -> &mut T {
        self.components.get_mut(object).unwrap()
    }

    fn position(&mut self, object: EngineObject) -> Vec3 {
        self.get::<Transform>(object).world_matrix().w_axis.truncate()
    }
}

#[test]
fn every_shape_rests_on_the_ground_at_any_z() {
    let mut world = World::default();
    let ground = world.add_ground();
    let [_, circle, capsule, pentagon] = Collider2DShape::all();
    // an L that stands on its long side
    let l = [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 2.0), (-1.0, 2.0)];
    let l = Collider2DShape::Polygon { points: l.map(Vec2::from).to_vec() };
    let objects = [
        (world.add_body(Vec3::new(0.0, 3.0, 50.0), square(1.0)), 0.5),
        (world.add_body(Vec3::new(5.0, 3.0, -7.0), circle), 0.5),
        (world.add_body(Vec3::new(10.0, 3.0, 0.0), capsule), 1.0),
        (world.add_body(Vec3::new(15.0, 3.0, 0.0), pentagon), 0.5 * 36f32.to_radians().cos()),
        (world.add_body(Vec3::new(20.0, 3.0, 0.0), l), 0.0),
    ];
    world.get::<Rigidbody2D>(objects[2].0).freeze_rotation = true;
    world.run(4.0);
    for (index, (object, height)) in objects.into_iter().enumerate() {
        let position = world.position(object);
        assert!((position.y - height).abs() < 0.03, "{index} is at {position}");
        assert_eq!(position.z, [50.0, -7.0, 0.0, 0.0, 0.0][index]);
        let collision = Collision { object, other: ground, started: true, is_trigger: false };
        assert!(world.collisions.contains(&collision), "{index}");
    }
}

#[test]
fn a_one_way_platform_only_stops_what_falls() {
    let mut world = World::default();
    let shape = Collider2DShape::Box { size: Vec2::new(10.0, 0.5) };
    let platform = world.add(Vec3::new(0.0, 3.0, 0.0), shape);
    world.get::<Collider2D>(platform).one_way = true;
    let ball = world.add_body(Vec3::ZERO, Collider2DShape::Circle { radius: 0.4 });
    world.get::<Rigidbody2D>(ball).velocity = Vec2::new(0.0, 11.0);
    let mut highest = 0.0f32;
    for _ in 0..180 {
        world.run(FRAME);
        highest = highest.max(world.position(ball).y);
    }
    assert!(highest > 4.5, "it only came to {highest}");
    let rests = world.position(ball).y;
    assert!((rests - 3.65).abs() < 0.03, "it is at {rests}");
}

#[test]
fn scripts_push_throw_and_find_objects() {
    let mut world = World::default();
    let ground = world.add_ground();
    let cube = world.add_body(Vec3::new(0.0, 5.0, 2.0), square(1.0));
    let body = world.get::<Rigidbody2D>(cube);
    (body.mass, body.gravity_scale, body.angular_drag) = (2.0, 0.0, 0.0);
    body.add_impulse(Vec2::new(4.0, 0.0));
    body.angular_velocity = 1.0;
    world.run(1.0);
    let position = world.position(cube);
    assert!((position.x - 2.0).abs() < 0.05 && (position.y - 5.0).abs() < 1e-3, "{position}");
    let angle = world.get::<Transform>(cube).rotation;
    assert!((angle.z - 57.3).abs() < 2.0 && angle.x == 0.0, "{angle}");

    let down = |world: &World, x, ignore| {
        world.physics.raycast(Vec2::new(x, 8.0), Vec2::NEG_Y, 100.0, ignore)
    };
    let x = position.x;
    assert_eq!(down(&world, x, None).unwrap().object, cube);
    let hit = down(&world, x, Some(cube)).unwrap();
    assert_eq!((hit.object, hit.normal), (ground, Vec2::Y));
    assert!((hit.distance - 8.0).abs() < 1e-3);
}

#[test]
fn a_child_gives_its_shape_to_the_body() {
    let mut world = World::default();
    world.add_ground();
    let parent = world.objects.create_engine_object("parent");
    world.components.add(parent, Transform::at(Vec3::new(3.0, 4.0, 1.0)));
    world.components.add(parent, Rigidbody2D::default());
    let child = world.add(Vec3::new(3.0, 3.0, 1.0), square(2.0));
    TransformSystem::set_parent(
        &mut world.components,
        &Mat4::IDENTITY,
        child,
        Some(Parent::Object(parent)),
    );
    world.run(3.0);
    let (above, below) = (world.position(parent), world.position(child));
    assert!((below.y - 1.0).abs() < 0.03 && (above.y - 2.0).abs() < 0.03, "{above} {below}");
    // the body also hears it
    assert!(world.collisions.iter().any(|c| c.object == parent && c.started));
}

#[test]
fn a_trigger_tells_and_lets_through() {
    let mut world = World::default();
    let area = world.add(Vec3::ZERO, square(2.0));
    world.get::<Collider2D>(area).is_trigger = true;
    let ball = world.add_body(Vec3::new(0.0, 3.0, 0.0), square(0.5));
    world.run(2.0);
    assert!(world.position(ball).y < -5.0);
    for started in [true, false] {
        let collision = Collision { object: area, other: ball, started, is_trigger: true };
        assert_eq!(world.collisions.iter().filter(|c| **c == collision).count(), 1);
    }
}

#[test]
fn the_3d_body_wins_on_the_same_object() {
    let mut world = World::default();
    let object = world.add_body(Vec3::new(0.0, 3.0, 0.0), square(1.0));
    world.components.add(object, Rigidbody::default());
    world.run(0.5);
    assert_eq!(world.position(object).y, 3.0);
}
