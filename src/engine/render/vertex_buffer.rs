use std::mem::size_of_val;

/// GL objects are deleted when they are dropped, there is no `destroy()` to call.
pub struct VertexBuffer {
    renderer_id: u32,
}

impl Default for VertexBuffer {
    fn default() -> Self {
        let mut renderer_id = 0;
        unsafe { gl::GenBuffers(1, &mut renderer_id) };
        Self { renderer_id }
    }
}

impl VertexBuffer {
    pub fn new(vertices: &[f32]) -> Self {
        let buffer = Self::default();
        buffer.add_data(vertices);
        buffer
    }

    pub fn bind(&self) {
        unsafe { gl::BindBuffer(gl::ARRAY_BUFFER, self.renderer_id) }
    }

    pub fn unbind(&self) {
        unsafe { gl::BindBuffer(gl::ARRAY_BUFFER, 0) }
    }

    pub fn add_data(&self, vertices: &[f32]) {
        self.upload(vertices, gl::STATIC_DRAW);
    }

    /// Any plain vertex type. `usage` is a GL usage such as `gl::STREAM_DRAW`.
    pub fn upload<T: Copy>(&self, vertices: &[T], usage: u32) {
        self.bind();
        unsafe {
            gl::BufferData(
                gl::ARRAY_BUFFER,
                size_of_val(vertices) as isize,
                vertices.as_ptr().cast(),
                usage,
            );
        }
    }
}

impl Drop for VertexBuffer {
    fn drop(&mut self) {
        unsafe { gl::DeleteBuffers(1, &self.renderer_id) }
    }
}
