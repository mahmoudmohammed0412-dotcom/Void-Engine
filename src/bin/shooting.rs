//! Shoot balls from the camera at stacks of objects.
//! Left click shoots, W A S D moves, R builds everything again, M frees the mouse.
use VOID::component::{Material, Mesh, MeshRender};
use VOID::core::{KeyCode, WindowProps};
use VOID::ecs::{EngineObject, Scene};
use VOID::geometry::Primitive;
use VOID::physics::{Collider, Rigidbody};
use VOID::render::{App, Render, SyncMode, enable_depth_test};
use VOID::{EngineContext, EngineError};
use glam::{Vec2, Vec3};
use imgui::Ui;
use opengl::scripts::BallShooter;

const HELP: &str = "Left click: shoot    W A S D: move    Space / Shift: up / down    \
                    R: build again    M: free the mouse";
const RED: Vec3 = Vec3::new(0.85, 0.35, 0.20);
const ORANGE: Vec3 = Vec3::new(0.90, 0.60, 0.20);
const GREEN: Vec3 = Vec3::new(0.30, 0.70, 0.35);
const BLUE: Vec3 = Vec3::new(0.25, 0.45, 0.85);
const WHITE: Vec3 = Vec3::splat(0.9);
const GRAY: Vec3 = Vec3::splat(0.4);

struct Shooting {
    scene: Scene,
}

/// Fills a scene with objects that can be knocked over.
struct Builder<'a> {
    scene: &'a mut Scene,
    ctx: &'a EngineContext,
}

impl Builder<'_> {
    /// An object that never moves.
    fn add_solid(
        &mut self,
        name: &str,
        shape: Primitive,
        color: Vec3,
        place: Vec3,
    ) -> EngineObject {
        let mut material = Material::stander(self.ctx);
        material.set_uniform("hasColor", false);
        material.set_uniform("color", color);
        let mesh = Mesh::from_primitive(shape);
        let object = self.scene.create_engine_object(&self.scene.unique_name(name));
        self.scene.add_component(object, Collider::fit_mesh(&mesh));
        self.scene.add_component(object, mesh);
        self.scene.add_component(object, material);
        self.scene.add_component(object, MeshRender::default());
        self.scene.transform_mut(object).position = place;
        object
    }

    fn add_body(&mut self, name: &str, shape: Primitive, color: Vec3, place: Vec3, mass: f32) {
        let object = self.add_solid(name, shape, color, place);
        self.scene.add_component(object, Rigidbody::with_mass(mass));
    }

    /// The middle of the lowest row is at `place`, on the ground.
    fn add_pyramid(&mut self, place: Vec3, rows: usize) {
        for row in 0..rows {
            let count = rows - row;
            let color = [RED, ORANGE][row % 2];
            for column in 0..count {
                let x = (column as f32 - (count - 1) as f32 / 2.0) * 1.05;
                let position = place + Vec3::new(x, row as f32 + 0.5, 0.0);
                self.add_body("Cube", Primitive::Cube, color, position, 1.0);
            }
        }
    }

    fn add_tower(&mut self, place: Vec3, floors: usize) {
        for floor in 0..floors {
            for (x, z) in [(-0.51, -0.51), (0.51, -0.51), (-0.51, 0.51), (0.51, 0.51)] {
                let color = [BLUE, WHITE][floor % 2];
                let position = place + Vec3::new(x, floor as f32 + 0.5, z);
                self.add_body("Block", Primitive::Cube, color, position, 0.7);
            }
        }
    }

    /// Ten pins in a triangle, like bowling.
    fn add_pins(&mut self, place: Vec3) {
        let pin = Primitive::Capsule { radius: 0.25, height: 0.9, segments: 16, rings: 6 };
        for row in 0..4 {
            for column in 0..=row {
                let x = (column as f32 - row as f32 / 2.0) * 0.95;
                let position = place + Vec3::new(x, 0.7, -(row as f32) * 0.8);
                self.add_body("Pin", pin, WHITE, position, 0.5);
            }
        }
    }

    fn add_table(&mut self, place: Vec3) {
        let table = self.add_solid("Table", Primitive::Cube, GRAY, place + Vec3::Y * 0.75);
        self.scene.transform_mut(table).scale = Vec3::new(6.0, 1.5, 2.0);
        let ball = Primitive::Sphere { radius: 0.45, segments: 20, rings: 14 };
        for index in 0..5 {
            let position = place + Vec3::new(index as f32 * 1.1 - 2.2, 1.95, 0.0);
            self.add_body("Sphere", ball, GREEN, position, 0.6);
        }
    }

    fn build(&mut self) {
        self.add_solid("Ground", Primitive::Plane { size: 60.0, segments: 1 }, GRAY, Vec3::ZERO);
        self.add_pyramid(Vec3::new(0.0, 0.0, -6.0), 6);
        self.add_tower(Vec3::new(-8.0, 0.0, -7.0), 6);
        self.add_table(Vec3::new(8.0, 0.0, -7.0));
        self.add_pins(Vec3::new(0.0, 0.0, 0.0));
        let shooter = self.scene.create_engine_object("Ball Shooter");
        self.scene.add_component(shooter, BallShooter::default());
    }
}

impl Shooting {
    /// Only the camera stays where it is.
    fn build_again(&mut self, ctx: &EngineContext) {
        for object in self.scene.root_objects() {
            self.scene.destroy_engine_object(object);
        }
        Builder { scene: &mut self.scene, ctx }.build();
    }
}

impl App for Shooting {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let mut scene = Scene::new(ctx);
        scene.camera.transform.position = Vec3::new(0.0, 3.0, 10.0);
        scene.camera.transform.rotation.x = 5.0;
        scene.light.transform.position = Vec3::new(6.0, 14.0, 12.0);
        let mut app = Self { scene };
        app.build_again(ctx);
        app.scene.start(ctx);
        enable_depth_test();
        ctx.mouse.hide_cursor();
        Ok(app)
    }

    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        if ctx.input.is_key_pressed(KeyCode::M) {
            ctx.mouse.toggle_cursor();
        }
        if ctx.input.is_key_pressed(KeyCode::R) {
            self.build_again(ctx);
        }
        self.scene.camera.enabled = !ctx.mouse.is_cursor_visible();
        self.scene.update(ctx);
        self.scene.render(ctx, ctx.aspect_ratio());

        let draw_list = ui.get_background_draw_list();
        let [width, height] = ui.calc_text_size(HELP);
        draw_list
            .add_rect([6.0, 5.0], [width + 18.0, height + 15.0], [0.0, 0.0, 0.0, 0.6])
            .filled(true)
            .rounding(4.0)
            .build();
        draw_list.add_text([12.0, 10.0], [1.0, 1.0, 1.0, 1.0], HELP);
        let middle = Vec2::from(ui.io().display_size) / 2.0;
        for side in [Vec2::X, Vec2::Y] {
            let [a, b] = [middle - side * 9.0, middle + side * 9.0].map(|p| p.to_array());
            draw_list.add_line(a, b, [1.0, 1.0, 1.0, 0.9]).thickness(2.0).build();
        }
    }
}

fn main() -> Result<(), EngineError> {
    Render::new(WindowProps::new("Shooting", 1280, 720), SyncMode::VsyncOn)?.run::<Shooting>()
}
