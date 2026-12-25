//! One colored triangle (Java: mincraft.Demo).
use VOID::camera::{Camera, FPSCamera};
use VOID::core::WindowProps;
use VOID::render::{App, ElementBuffer, Render, SyncMode, VertexArray, VertexBuffer, VertexLayout};
use VOID::shader::Shader;
use VOID::{EngineContext, EngineError};
use glam::{Mat4, Vec3};
use imgui::Ui;

#[rustfmt::skip]
const VERTICES: [f32; 18] = [
     0.5, -0.5, 0.0,  1.0, 0.0, 0.0, // bottom right
    -0.5, -0.5, 0.0,  0.0, 1.0, 0.0, // bottom left
    -0.5,  0.5, 0.0,  0.0, 0.0, 1.0, // top
];

struct Demo {
    camera: FPSCamera,
    shader: Shader,
    vao: VertexArray,
    _vbo: VertexBuffer,
    _ebo: ElementBuffer,
}

impl App for Demo {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let shader =
            Shader::from_files("defuilt", "ShadersFiles/cvertex", "ShadersFiles/cfragment")?;
        let vao = VertexArray::default();
        let vbo = VertexBuffer::new(&VERTICES);
        vao.add_buffer(&vbo, &VertexLayout::floats(&[3, 3]), 0);
        let ebo = ElementBuffer::new(&[0, 1, 2]);
        vao.unbind();
        let camera = FPSCamera::new(ctx, Vec3::new(0.0, 0.0, 3.0), 5.0);
        Ok(Self { camera, shader, vao, _vbo: vbo, _ebo: ebo })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, _ui: &Ui) {
        self.camera.update(ctx);
        self.shader.bind();
        let uniforms = self.shader.uniforms();
        uniforms.set_mat4("model", &Mat4::IDENTITY);
        uniforms.set_mat4("view", &self.camera.view_matrix());
        uniforms.set_mat4("projection", &self.camera.projection_matrix());
        self.vao.draw_elements(3);
    }
}

fn main() -> Result<(), EngineError> {
    Render::new(WindowProps::new("Demo", 800, 600), SyncMode::VsyncOn)?.run::<Demo>()
}
