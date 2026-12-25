//! Compares the 2D physics with the 3D physics: `physics_speed 2000`.
//! The boxes fall on a ground, once as 3D objects that stay flat and once as 2D objects.

use std::time::Instant;

use VOID::ecs::Scene;
use VOID::physics::{Collider, Collider2D, Collider2DShape, ColliderShape, Rigidbody, Rigidbody2D};
use glam::{Vec2, Vec3};

const FRAMES: usize = 300;
const COLUMNS: usize = 50;

fn fall(count: usize, is_2d: bool) -> (f64, f64) {
    let mut scene = Scene::for_tests();
    let ground = scene.create_engine_object("ground");
    scene.transform_mut(ground).position.y = -1.0;
    let size = Vec3::new(500.0, 1.0, 1.0);
    if is_2d {
        let shape = Collider2DShape::Box { size: size.truncate() };
        scene.add_component(ground, Collider2D::new(shape));
    } else {
        scene.add_component(ground, Collider::new(ColliderShape::Box { size }));
    }
    for index in 0..count {
        let object = scene.create_engine_object(&format!("box {index}"));
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        // every second row is a little to the side, so they fall over
        let x = column as f32 * 1.5 + (row % 2) as f32 * 0.4;
        scene.transform_mut(object).position = Vec3::new(x, row as f32 * 1.2, 0.0);
        if is_2d {
            scene.add_component(object, Collider2D::new(Collider2DShape::Box { size: Vec2::ONE }));
            scene.add_component(object, Rigidbody2D::default());
        } else {
            scene.add_component(object, Collider::default());
            scene.add_component(object, Rigidbody::flat());
        }
    }
    scene.set_playing(true);
    let mut slowest = 0.0f64;
    let started = Instant::now();
    for _ in 0..FRAMES {
        let frame = Instant::now();
        scene.update_physics(1.0 / 60.0);
        slowest = slowest.max(frame.elapsed().as_secs_f64() * 1000.0);
    }
    (started.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64, slowest)
}

fn main() {
    let count = std::env::args().nth(1).and_then(|count| count.parse().ok()).unwrap_or(2000);
    for (name, is_2d) in [("3D, kept flat", false), ("2D", true)] {
        let (average, slowest) = fall(count, is_2d);
        println!("{name}: {count} boxes, {average:.2} ms a frame, the slowest {slowest:.2} ms");
    }
}
