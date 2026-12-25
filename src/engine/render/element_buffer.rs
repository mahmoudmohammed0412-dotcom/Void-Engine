use std::mem::size_of_val;

pub struct ElementBuffer {
    renderer_id: u32,
}

impl Default for ElementBuffer {
    fn default() -> Self {
        let mut renderer_id = 0;
        unsafe { gl::GenBuffers(1, &mut renderer_id) };
        Self { renderer_id }
    }
}

impl ElementBuffer {
    pub fn new(indices: &[u32]) -> Self {
        let buffer = Self::default();
        buffer.add_data(indices);
        buffer
    }

    pub fn bind(&self) {
        unsafe { gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, self.renderer_id) }
    }

    pub fn unbind(&self) {
        unsafe { gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, 0) }
    }

    pub fn add_data(&self, indices: &[u32]) {
        self.upload(indices, gl::STATIC_DRAW);
    }

    pub fn upload<T: Copy>(&self, indices: &[T], usage: u32) {
        self.bind();
        unsafe {
            gl::BufferData(
                gl::ELEMENT_ARRAY_BUFFER,
                size_of_val(indices) as isize,
                indices.as_ptr().cast(),
                usage,
            );
        }
    }
}

impl Drop for ElementBuffer {
    fn drop(&mut self) {
        unsafe { gl::DeleteBuffers(1, &self.renderer_id) }
    }
}
