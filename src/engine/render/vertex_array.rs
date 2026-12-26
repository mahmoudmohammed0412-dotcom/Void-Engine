use std::ffi::c_void;

use glam::{Mat4, Vec4};

use super::{VertexBuffer, VertexLayout};

/// The first of the four places of `model`, see `vertex_code.rs`.
const MODEL_LOCATION: u32 = 12;

pub struct VertexArray {
    renderer_id: u32,
}

impl Default for VertexArray {
    fn default() -> Self {
        let mut renderer_id = 0;
        unsafe { gl::GenVertexArrays(1, &mut renderer_id) };
        Self { renderer_id }
    }
}

impl VertexArray {
    pub fn bind(&self) {
        unsafe { gl::BindVertexArray(self.renderer_id) }
    }

    pub fn unbind(&self) {
        unsafe { gl::BindVertexArray(0) }
    }

    pub fn add_buffer(&self, vbo: &VertexBuffer, layout: &VertexLayout, start_index: u32) {
        self.bind();
        vbo.bind();
        let mut offset = 0;
        for (index, element) in (start_index..).zip(layout.elements()) {
            unsafe {
                gl::EnableVertexAttribArray(index);
                gl::VertexAttribPointer(
                    index,
                    element.count,
                    element.gl_type,
                    element.normalized as u8,
                    layout.stride(),
                    offset as *const c_void,
                );
            }
            offset += element.size() as usize;
        }
    }

    /// The values are for a whole picture of `draw_repeated`, not for one corner.
    pub(crate) fn add_repeated_buffer(
        &self,
        vbo: &VertexBuffer,
        layout: &VertexLayout,
        start_index: u32,
    ) {
        self.add_buffer(vbo, layout, start_index);
        for index in (start_index..).take(layout.elements().len()) {
            unsafe { gl::VertexAttribDivisor(index, 1) };
        }
    }

    /// Draws the same `corners` many times, as triangles.
    pub(crate) fn draw_repeated(&self, corners: usize, times: usize) {
        self.bind();
        unsafe { gl::DrawArraysInstanced(gl::TRIANGLES, 0, corners as i32, times as i32) };
        self.unbind();
    }

    /// Draws triangles from the element buffer that was bound with this array.
    pub fn draw_elements(&self, count: usize) {
        self.bind();
        unsafe {
            gl::DrawElements(gl::TRIANGLES, count as i32, gl::UNSIGNED_INT, std::ptr::null());
        }
        self.unbind();
    }

    /// Gives each object of a group its own `model`, starting with the matrix number `first`.
    pub(crate) fn set_models(&self, models: &VertexBuffer, first: usize) {
        self.bind();
        models.bind();
        for column in 0..4 {
            let index = MODEL_LOCATION + column;
            let offset = first * size_of::<Mat4>() + column as usize * size_of::<Vec4>();
            let stride = size_of::<Mat4>() as i32;
            unsafe {
                gl::EnableVertexAttribArray(index);
                gl::VertexAttribPointer(
                    index,
                    4,
                    gl::FLOAT,
                    gl::FALSE,
                    stride,
                    offset as *const c_void,
                );
                // the next matrix is for the next object, not for the next vertex
                gl::VertexAttribDivisor(index, 1);
            }
        }
    }

    /// Draws the same triangles for `instances` objects.
    pub(crate) fn draw_instances(&self, count: usize, instances: usize) {
        self.bind();
        unsafe {
            gl::DrawElementsInstanced(
                gl::TRIANGLES,
                count as i32,
                gl::UNSIGNED_INT,
                std::ptr::null(),
                instances as i32,
            );
        }
        self.unbind();
    }

    /// `mode` is a GL primitive such as `gl::TRIANGLES` or `gl::LINES`.
    pub fn draw_arrays(&self, mode: u32, count: usize) {
        self.bind();
        unsafe { gl::DrawArrays(mode, 0, count as i32) };
        self.unbind();
    }

    /// Draws `count` vertices as triangles, starting with the vertex number `first`.
    pub(crate) fn draw_part(&self, first: usize, count: usize) {
        self.bind();
        unsafe { gl::DrawArrays(gl::TRIANGLES, first as i32, count as i32) };
        self.unbind();
    }
}

impl Drop for VertexArray {
    fn drop(&mut self) {
        unsafe { gl::DeleteVertexArrays(1, &self.renderer_id) }
    }
}
