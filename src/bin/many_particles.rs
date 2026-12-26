//! One effect with very many particles, to measure how fast the engine moves and draws them.
//! `cargo run --bin many_particles 50000` sets how many. `add` after it needs no sorting.
use VOID::core::WindowProps;
use VOID::ecs::Scene;
use VOID::particle::{EmitShape, ParticleBlend, ParticleSystem};
use VOID::profiler::Section;
use VOID::render::{App, Render, SyncMode, enable_depth_test};
use VOID::{EngineContext, EngineError};
use glam::Vec3;
use imgui::Ui;

const LIFETIME: f32 = 2.0;
/// Until there are as many particles as there will be.
const SKIPPED_SECONDS: f32 = LIFETIME * 1.5;

struct ManyParticles {
    scene: Scene,
    frames: u32,
    time: f32,
    seconds: f32,
}

impl App for ManyParticles {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let mut arguments = std::env::args().skip(1);
        let count = arguments.next().and_then(|n| n.parse().ok()).unwrap_or(10_000);
        let is_add = arguments.next().is_some_and(|word| word == "add");
        let mut scene = Scene::new(ctx);
        scene.camera.transform.position = Vec3::new(0.0, 0.0, 20.0);
        let effect = scene.create_engine_object("Effect");
        scene.add_component(
            effect,
            ParticleSystem {
                rate: count as f32 / LIFETIME,
                max_particles: ParticleSystem::MAX_PARTICLES,
                shape: EmitShape::Box,
                box_size: Vec3::splat(12.0),
                lifetime: LIFETIME,
                size: 0.06,
                blend: if is_add { ParticleBlend::Add } else { ParticleBlend::Normal },
                ..Default::default()
            },
        );
        scene.start(ctx);
        enable_depth_test();
        Ok(Self { scene, frames: 0, time: 0.0, seconds: 0.0 })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, _ui: &Ui) {
        self.seconds += ctx.time.delta();
        if self.seconds > SKIPPED_SECONDS {
            self.frames += 1;
            self.time += ctx.time.delta();
        }
        self.scene.update(ctx);
        self.scene.render(ctx, ctx.aspect_ratio());
    }

    fn on_end(&mut self, ctx: &mut EngineContext) {
        let count: usize =
            self.scene.components_of::<ParticleSystem>().map(|(_, system)| system.count()).sum();
        let frame = self.time / self.frames.max(1) as f32;
        println!("{count} particles: {:.2} ms, {:.0} FPS", frame * 1000.0, 1.0 / frame);
        let average = ctx.profiler.average(100);
        for section in [Section::Particles, Section::Drawing] {
            println!("  {section:?}: {:.2} ms", average.section(section).as_secs_f32() * 1000.0);
        }
        println!("  graphics card: {:.2} ms", average.gpu.as_secs_f32() * 1000.0);
    }
}

fn main() -> Result<(), EngineError> {
    let window = WindowProps::new("Many Particles", 1280, 720);
    Render::new(window, SyncMode::VsyncOff)?.run::<ManyParticles>()
}
