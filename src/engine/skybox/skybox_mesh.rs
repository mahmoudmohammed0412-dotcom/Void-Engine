use crate::render::{VertexArray, VertexBuffer, VertexLayout};

#[rustfmt::skip]
const VERTICES: [f32; 108] = [
    -1.0, 1.0, -1.0,
    -1.0, -1.0, -1.0,
    1.0, -1.0, -1.0,
    1.0, -1.0, -1.0,
    1.0, 1.0, -1.0,
    -1.0, 1.0, -1.0,
    -1.0, -1.0, 1.0,
    -1.0, -1.0, -1.0,
    -1.0, 1.0, -1.0,
    -1.0, 1.0, -1.0,
    -1.0, 1.0, 1.0,
    -1.0, -1.0, 1.0,
    1.0, -1.0, -1.0,
    1.0, -1.0, 1.0,
    1.0, 1.0, 1.0,
    1.0, 1.0, 1.0,
    1.0, 1.0, -1.0,
    1.0, -1.0, -1.0,
    -1.0, -1.0, 1.0,
    -1.0, 1.0, 1.0,
    1.0, 1.0, 1.0,
    1.0, 1.0, 1.0,
    1.0, -1.0, 1.0,
    -1.0, -1.0, 1.0,
    -1.0, 1.0, -1.0,
    1.0, 1.0, -1.0,
    1.0, 1.0, 1.0,
    1.0, 1.0, 1.0,
    -1.0, 1.0, 1.0,
    -1.0, 1.0, -1.0,
    -1.0, -1.0, -1.0,
    -1.0, -1.0, 1.0,
    1.0, -1.0, -1.0,
    1.0, -1.0, -1.0,
    -1.0, -1.0, 1.0,
    1.0, -1.0, 1.0,
];

pub struct SkyboxMesh {
    vao: VertexArray,
    _vbo: VertexBuffer,
}

impl Default for SkyboxMesh {
    fn default() -> Self {
        let vao = VertexArray::default();
        let vbo = VertexBuffer::new(&VERTICES);
        vao.add_buffer(&vbo, &VertexLayout::floats(&[3]), 0);
        vao.unbind();
        Self { vao, _vbo: vbo }
    }
}

impl SkyboxMesh {
    pub fn render(&self) {
        self.vao.draw_arrays(gl::TRIANGLES, VERTICES.len() / 3);
    }
}
