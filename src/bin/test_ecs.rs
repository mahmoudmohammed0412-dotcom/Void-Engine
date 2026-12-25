//! The editor: docked panels around a preview of the scene (Java: org.example.TestECS).
//! Press M to switch between the camera and the panels.
use std::rc::Rc;

use VOID::component::{Material, Mesh, MeshRender};
use VOID::core::{KeyCode, WindowProps};
use VOID::ecs::Scene;
use VOID::geometry::{CapsuleGeo, CubeGeo, Geometry, IGeo, SphereGeo};
use VOID::imgui::DockingWindow;
use VOID::imgui::enginewindow::SceneHierarchyPanel;
use VOID::render::{App, FrameBuffer, Render, SyncMode, enable_depth_test};
use VOID::shader::Shader;
use VOID::{EngineContext, EngineError};
use glam::Vec3;
use imgui::{Image, TextureId, Ui};
use opengl::scripts::{EcsTest, LightFinder, Script, TestNewMaterial};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;

struct TestEcs {
    scene: Scene,
    docking_window: DockingWindow,
    frame_buffer: FrameBuffer,
}

fn add_reflecting_shape(
    scene: &mut Scene,
    name: &str,
    shader: &Rc<Shader>,
    shape: Geometry,
    z: f32,
) {
    let object = scene.create_engine_object(name);
    scene.add_component(object, Mesh::from_geometry(shape));
    scene.add_component(object, Material::new(shader.clone()));
    scene.add_component(object, MeshRender::default());
    scene.add_component(object, Script::default());
    let transform = scene.transform_mut(object);
    transform.scale = Vec3::splat(3.0);
    transform.position = Vec3::new(0.0, 0.0, z);
}

impl App for TestEcs {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let mut scene = Scene::new(ctx);

        let shape = scene.create_engine_object("Shape");
        scene.add_component(shape, Mesh::new(&SphereGeo::new(5.0, 30, 30)));
        scene.add_component(shape, TestNewMaterial);
        scene.add_component(shape, MeshRender::default());
        scene.add_component(shape, EcsTest::default());

        let light = scene.create_engine_object("Light");
        scene.add_component(light, LightFinder);

        let reflect = Shader::from_file("reflect", "ShadersFiles/ReflectShader")?;
        let reflect = ctx.shaders.add_shader(reflect);
        add_reflecting_shape(&mut scene, "abdo", &reflect, SphereGeo::default().build(), 3.0);
        add_reflecting_shape(&mut scene, "cube", &reflect, CubeGeo.build(), 9.0);
        add_reflecting_shape(&mut scene, "capsule", &reflect, CapsuleGeo::default().build(), 15.0);

        scene.start(ctx);
        enable_depth_test();
        let mut docking_window = DockingWindow::default();
        docking_window.add_window(SceneHierarchyPanel::default());
        Ok(Self { scene, docking_window, frame_buffer: FrameBuffer::new(WIDTH, HEIGHT)? })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        if ctx.input.is_key_pressed(KeyCode::M) {
            ctx.mouse.toggle_cursor();
        }
        self.scene.update(ctx);
        self.docking_window.render(ui, &mut self.scene);

        // the preview is stretched to its panel, so the camera uses the shape of the panel
        ui.window("OpenGL Preview").build(|| {
            let [width, height] = ui.content_region_avail();
            if width < 1.0 || height < 1.0 {
                return;
            }
            let window_size = ctx.size();
            self.frame_buffer.render(window_size, || self.scene.render(ctx, width / height));
            let texture = TextureId::new(self.frame_buffer.color().id() as usize);
            Image::new(texture, [width, height]).uv0([0.0, 1.0]).uv1([1.0, 0.0]).build(ui);
        });
    }
}

fn main() -> Result<(), EngineError> {
    let props = WindowProps::new("objectTest", WIDTH, HEIGHT);
    Render::new(props, SyncMode::VsyncOn)?.run::<TestEcs>()
}
