#[derive(Clone, Copy, Debug)]
pub struct VertexBufferElement {
    pub gl_type: u32,
    pub count: i32,
    pub normalized: bool,
}

impl VertexBufferElement {
    pub fn size(&self) -> i32 {
        let type_size = if self.gl_type == gl::UNSIGNED_BYTE { 1 } else { 4 };
        self.count * type_size
    }
}

#[derive(Default)]
pub struct VertexLayout {
    elements: Vec<VertexBufferElement>,
    stride: i32,
}

impl VertexLayout {
    /// A layout made only of floats, such as `floats(&[3, 2, 3])`.
    pub fn floats(counts: &[i32]) -> Self {
        let mut layout = Self::default();
        for &count in counts {
            layout.push_float(count);
        }
        layout
    }

    pub fn push_float(&mut self, count: i32) {
        self.push(gl::FLOAT, count, false);
    }

    pub fn push_int(&mut self, count: i32) {
        self.push(gl::UNSIGNED_INT, count, false);
    }

    pub fn push_byte(&mut self, count: i32) {
        self.push(gl::UNSIGNED_BYTE, count, true);
    }

    fn push(&mut self, gl_type: u32, count: i32, normalized: bool) {
        let element = VertexBufferElement { gl_type, count, normalized };
        self.stride += element.size();
        self.elements.push(element);
    }

    pub fn elements(&self) -> &[VertexBufferElement] {
        &self.elements
    }

    pub fn stride(&self) -> i32 {
        self.stride
    }
}
