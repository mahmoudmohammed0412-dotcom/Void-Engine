use crate::EngineError;

/// How many maps cover the view. The first is for the things close to the camera.
pub(crate) const CASCADES: usize = 3;

/// Which light a map is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShadowKind {
    /// One picture for each part of the view.
    Sun,
    /// One picture for each spotlight.
    Spot,
}

impl ShadowKind {
    pub const ALL: [Self; 2] = [Self::Sun, Self::Spot];

    /// The last texture slots that every graphics card has, so materials do not use them.
    pub fn slot(self) -> u32 {
        match self {
            Self::Sun => 15,
            Self::Spot => 14,
        }
    }

    /// The name of the map in the shaders.
    pub fn uniform(self) -> &'static str {
        match self {
            Self::Sun => "_ShadowMap",
            Self::Spot => "_SpotMap",
        }
    }
}

/// How far away from the light everything is, in some pictures of the same size.
pub(crate) struct ShadowMap {
    kind: ShadowKind,
    layers: usize,
    renderer_id: u32,
    texture_id: u32,
    size: u32,
}

/// What was in use before the shadows, to put it back.
struct Before {
    frame_buffer: i32,
    viewport: [i32; 4],
    depth_test: bool,
}

impl ShadowMap {
    pub fn new(kind: ShadowKind, size: u32, layers: usize) -> Result<Self, EngineError> {
        const TARGET: u32 = gl::TEXTURE_2D_ARRAY;
        let mut map = Self { kind, layers, renderer_id: 0, texture_id: 0, size };
        let before = Before::read();
        let status = unsafe {
            gl::GenTextures(1, &mut map.texture_id);
            map.bind();
            gl::TexImage3D(
                TARGET,
                0,
                gl::DEPTH_COMPONENT24 as i32,
                size as i32,
                size as i32,
                layers as i32,
                0,
                gl::DEPTH_COMPONENT,
                gl::FLOAT,
                std::ptr::null(),
            );
            for (name, value) in [
                (gl::TEXTURE_MIN_FILTER, gl::LINEAR),
                (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
                (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_COMPARE_MODE, gl::COMPARE_REF_TO_TEXTURE),
                (gl::TEXTURE_COMPARE_FUNC, gl::LEQUAL),
            ] {
                gl::TexParameteri(TARGET, name, value as i32);
            }
            gl::GenFramebuffers(1, &mut map.renderer_id);
            gl::BindFramebuffer(gl::FRAMEBUFFER, map.renderer_id);
            // there is only depth
            gl::DrawBuffer(gl::NONE);
            gl::ReadBuffer(gl::NONE);
            map.attach(0);
            gl::CheckFramebufferStatus(gl::FRAMEBUFFER)
        };
        before.put_back();
        if status != gl::FRAMEBUFFER_COMPLETE {
            return Err(EngineError::FrameBuffer(status));
        }
        Ok(map)
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn layers(&self) -> usize {
        self.layers
    }

    fn attach(&self, layer: usize) {
        unsafe {
            gl::FramebufferTextureLayer(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                self.texture_id,
                0,
                layer as i32,
            );
        }
    }

    /// Runs `draw` for the first `count` pictures, then goes back to the target that was in use.
    pub fn render(&self, count: usize, mut draw: impl FnMut(usize)) {
        let before = Before::read();
        unsafe {
            // a shader must not read the picture that it draws
            gl::ActiveTexture(gl::TEXTURE0 + self.kind.slot());
            gl::BindTexture(gl::TEXTURE_2D_ARRAY, 0);
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.renderer_id);
            gl::Viewport(0, 0, self.size as i32, self.size as i32);
            gl::Enable(gl::DEPTH_TEST);
            if self.kind == ShadowKind::Sun {
                // things between the light and the view still throw a shadow
                gl::Enable(gl::DEPTH_CLAMP);
            }
            gl::Enable(gl::POLYGON_OFFSET_FILL);
            gl::PolygonOffset(1.5, 2.0);
        }
        for layer in 0..count.min(self.layers) {
            self.attach(layer);
            unsafe { gl::Clear(gl::DEPTH_BUFFER_BIT) };
            draw(layer);
        }
        unsafe {
            gl::Disable(gl::POLYGON_OFFSET_FILL);
            gl::Disable(gl::DEPTH_CLAMP);
        }
        before.put_back();
    }

    pub fn bind(&self) {
        unsafe {
            gl::ActiveTexture(gl::TEXTURE0 + self.kind.slot());
            gl::BindTexture(gl::TEXTURE_2D_ARRAY, self.texture_id);
        }
    }
}

impl Before {
    fn read() -> Self {
        let mut before = Self { frame_buffer: 0, viewport: [0; 4], depth_test: false };
        unsafe {
            gl::GetIntegerv(gl::DRAW_FRAMEBUFFER_BINDING, &mut before.frame_buffer);
            gl::GetIntegerv(gl::VIEWPORT, before.viewport.as_mut_ptr());
            before.depth_test = gl::IsEnabled(gl::DEPTH_TEST) == gl::TRUE;
        }
        before
    }

    fn put_back(self) {
        let [x, y, width, height] = self.viewport;
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.frame_buffer as u32);
            gl::Viewport(x, y, width, height);
            if !self.depth_test {
                gl::Disable(gl::DEPTH_TEST);
            }
        }
    }
}

impl Drop for ShadowMap {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteFramebuffers(1, &self.renderer_id);
            gl::DeleteTextures(1, &self.texture_id);
        }
    }
}
