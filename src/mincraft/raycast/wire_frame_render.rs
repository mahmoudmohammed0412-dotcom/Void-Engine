use glam::{Mat4, Vec3, Vec3Swizzles};

use VOID::EngineError;
use VOID::render::{VertexArray, VertexBuffer, VertexLayout};
use VOID::shader::Shader;

/// Draws the edges of a block.
pub struct WireFrameRender {
    shader: Shader,
    vao: VertexArray,
    _vbo: VertexBuffer,
    vertex_count: usize,
    pub line_width: f32,
}

/// The 12 edges of a cube with a side of 1, two points for each.
fn cube_edges() -> Vec<f32> {
    let mut points = Vec::new();
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let (side, other) = (axis.zxy(), axis.yzx());
        for (a, b) in [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)] {
            let middle = side * a + other * b;
            points.extend((middle - axis * 0.5).to_array());
            points.extend((middle + axis * 0.5).to_array());
        }
    }
    points
}

impl WireFrameRender {
    pub fn new(line_width: f32) -> Result<Self, EngineError> {
        let shader = Shader::from_file("wire", "ShadersFiles/WireShader")?;
        let vertices = cube_edges();
        let vao = VertexArray::default();
        let vbo = VertexBuffer::new(&vertices);
        vao.add_buffer(&vbo, &VertexLayout::floats(&[3]), 0);
        vao.unbind();
        Ok(Self { shader, vao, _vbo: vbo, vertex_count: vertices.len() / 3, line_width })
    }

    pub fn render_wire_cube(&self, center: Vec3, view: &Mat4, projection: &Mat4) {
        // a little bigger than the block, so the lines are not hidden by its faces
        let model = Mat4::from_translation(center) * Mat4::from_scale(Vec3::splat(1.005));
        self.shader.bind();
        let uniforms = self.shader.uniforms();
        uniforms.set_mat4("model", &model);
        uniforms.set_mat4("view", view);
        uniforms.set_mat4("projection", projection);
        uniforms.set_vec3("color", Vec3::new(1.0, 1.0, 0.0));
        unsafe { gl::LineWidth(self.line_width) };
        self.vao.draw_arrays(gl::LINES, self.vertex_count);
        unsafe { gl::LineWidth(1.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cube_has_12_edges() {
        let points = cube_edges();
        assert_eq!(points.len(), 12 * 2 * 3);
        assert!(points.iter().all(|value| value.abs() == 0.5));
    }
}
