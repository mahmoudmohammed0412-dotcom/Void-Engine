//! Thousands of objects around the camera, to measure how fast the engine draws.
//! `cargo run --bin many_objects 10000` sets how many. W A S D and the mouse move the camera.
use std::time::Instant;

use VOID::component::{Material, Mesh, MeshRender};
use VOID::core::WindowProps;
use VOID::ecs::Scene;
use VOID::geometry::Primitive;
use VOID::profiler::Section;
use VOID::render::{App, Render, SyncMode, enable_depth_test};
use VOID::{EngineContext, EngineError};
use glam::Vec3;
use imgui::Ui;

const COLORS: [Vec3; 4] = [
    Vec3::new(0.85, 0.35, 0.20),
    Vec3::new(0.90, 0.60, 0.20),
    Vec3::new(0.30, 0.70, 0.35),
    Vec3::new(0.25, 0.45, 0.85),
];
/// The first frames also load things, so they do not count.
const SKIPPED_FRAMES: u32 = 20;

struct ManyObjects {
    scene: Scene,
    count: usize,
    frames: u32,
    time: f32,
}

impl App for ManyObjects {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let count = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5000);
        let started = Instant::now();
        let mut scene = Scene::new(ctx);
        scene.camera.transform.position = Vec3::ZERO;
        let shapes = [Primitive::Cube, Primitive::Sphere { radius: 0.5, segments: 16, rings: 12 }];
        // a block of objects with the camera in the middle
        let side = (count as f32).cbrt().ceil() as usize;
        for index in 0..count {
            let cell = [index % side, index / side % side, index / side / side];
            let place = Vec3::from_array(cell.map(|c| c as f32 - side as f32 / 2.0 + 0.5)) * 3.0;
            let mut material = Material::stander(ctx);
            material.set_uniform("hasColor", false);
            material.set_uniform("color", COLORS[index % COLORS.len()]);
            let object = scene.create_engine_object(&format!("Object {index}"));
            let shape = shapes[index / COLORS.len() % shapes.len()];
            scene.add_component(object, Mesh::from_primitive(shape));
            scene.add_component(object, material);
            scene.add_component(object, MeshRender::default());
            scene.transform_mut(object).position = place;
        }
        // DETAIL_ERROR=0 always draws the full models, to compare the pictures
        if let Some(error) = std::env::var("DETAIL_ERROR").ok().and_then(|n| n.parse().ok()) {
            scene.detail_error = error;
        }
        println!("made in {:.2} s", started.elapsed().as_secs_f32());
        scene.start(ctx);
        enable_depth_test();
        ctx.mouse.hide_cursor();
        Ok(Self { scene, count, frames: 0, time: 0.0 })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, _ui: &Ui) {
        self.frames += 1;
        if self.frames > SKIPPED_FRAMES {
            self.time += ctx.time.delta();
        }
        self.scene.update(ctx);
        self.scene.render(ctx, ctx.aspect_ratio());
    }

    fn on_end(&mut self, ctx: &mut EngineContext) {
        let frames = self.frames.saturating_sub(SKIPPED_FRAMES).max(1) as f32;
        let frame = self.time / frames;
        println!("{} objects: {:.2} ms, {:.0} FPS", self.count, frame * 1000.0, 1.0 / frame);
        let average = ctx.profiler.average(100);
        for section in Section::ALL {
            println!("  {section:?}: {:.2} ms", average.section(section).as_secs_f32() * 1000.0);
        }
        println!("  graphics card: {:.2} ms", average.gpu.as_secs_f32() * 1000.0);
        println!("  {:?}", average.counts);
    }
}

fn main() -> Result<(), EngineError> {
    let window = WindowProps::new("Many Objects", 1280, 720);
    Render::new(window, SyncMode::VsyncOff)?.run::<ManyObjects>()
}
