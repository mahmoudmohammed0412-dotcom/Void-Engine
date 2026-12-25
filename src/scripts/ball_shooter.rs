use std::collections::VecDeque;

use glam::Vec3;

use VOID::camera::Camera;
use VOID::component::{Behaviour, Material, Mesh, MeshRender, ScriptContext};
use VOID::core::MouseCode;
use VOID::ecs::EngineObject;
use VOID::geometry::Primitive;
use VOID::physics::{Collider, Rigidbody};

use super::Abdo;

/// The oldest ball disappears when there are more.
const MAX_BALLS: usize = 60;
const COLORS: [Vec3; 4] = [
    Vec3::new(0.95, 0.75, 0.15),
    Vec3::new(0.20, 0.65, 0.95),
    Vec3::new(0.90, 0.30, 0.55),
    Vec3::new(0.95, 0.95, 0.95),
];

/// The left mouse button shoots a ball where the camera looks, while the mouse turns the camera.
/// Put it on any object, one for each scene.
#[derive(Behaviour)]
pub struct BallShooter {
    pub speed: f32,
    pub radius: f32,
    pub mass: f32,
    pub bounciness: f32,
    balls: VecDeque<EngineObject>,
    shots: usize,
}

impl Default for BallShooter {
    fn default() -> Self {
        Self {
            speed: 28.0,
            radius: 0.3,
            mass: 3.0,
            bounciness: 0.3,
            balls: VecDeque::new(),
            shots: 0,
        }
    }
}

impl Behaviour for BallShooter {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let mouse = &ctx.engine.mouse;
        if !mouse.is_cursor_visible() && mouse.is_button_pressed(MouseCode::LEFT) {
            self.shoot(ctx);
        }
    }
}

impl BallShooter {
    fn shoot(&mut self, ctx: &mut ScriptContext) {
        let direction = ctx.scene.camera.front();
        let position = ctx.scene.camera.position() + direction * (self.radius + 0.5);
        let mut material = Material::stander(ctx.engine);
        material.set_uniform("hasColor", false);
        material.set_uniform("color", COLORS[self.shots % COLORS.len()]);
        let radius = self.radius.max(0.01);
        let mesh = Mesh::from_primitive(Primitive::Sphere { radius, segments: 20, rings: 14 });

        self.shots += 1;
        let name = ctx.scene.unique_name(&format!("Ball {}", self.shots));
        let ball = ctx.scene.create_engine_object(&name);
        ctx.scene.transform_mut(ball).position = position;
        let collider = Collider { bounciness: self.bounciness, ..Collider::fit_mesh(&mesh) };
        ctx.scene.add_component(ball, collider);
        ctx.scene.add_component(ball, mesh);
        ctx.scene.add_component(ball, material);
        ctx.scene.add_component(ball, MeshRender::default());
        let mut body = Rigidbody::with_mass(self.mass);
        body.velocity = direction * self.speed;
        // it is fast and small
        body.continuous = true;
        ctx.scene.add_component(ball, body);
        // what the ball hits turns red
        ctx.scene.add_component(ball, Abdo::default());

        self.balls.push_back(ball);
        if self.balls.len() > MAX_BALLS
            && let Some(oldest) = self.balls.pop_front()
        {
            ctx.scene.destroy_engine_object(oldest);
        }
    }
}
