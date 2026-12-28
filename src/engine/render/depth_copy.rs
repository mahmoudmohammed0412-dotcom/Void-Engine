use crate::EngineError;

/// How far away each pixel of a picture is, as a texture that a shader can read.
pub(crate) struct DepthCopy {
    frame_id: u32,
    texture_id: u32,
    size: (u32, u32),
}

impl DepthCopy {
    pub fn new(size: (u32, u32)) -> Result<Self, EngineError> {
        let mut copy = Self { frame_id: 0, texture_id: 0, size };
        let status = unsafe {
            gl::GenTextures(1, &mut copy.texture_id);
            copy.bind(0);
            for (name, value) in [
                (gl::TEXTURE_MIN_FILTER, gl::NEAREST),
                (gl::TEXTURE_MAG_FILTER, gl::NEAREST),
                (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
            ] {
                gl::TexParameteri(gl::TEXTURE_2D, name, value as i32);
            }
            // the same format as in a FrameBuffer, or it can not be copied
            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::DEPTH24_STENCIL8 as i32,
                size.0 as i32,
                size.1 as i32,
                0,
                gl::DEPTH_STENCIL,
                gl::UNSIGNED_INT_24_8,
                std::ptr::null(),
            );
            let mut before = 0;
            gl::GetIntegerv(gl::DRAW_FRAMEBUFFER_BINDING, &mut before);
            gl::GenFramebuffers(1, &mut copy.frame_id);
            gl::BindFramebuffer(gl::FRAMEBUFFER, copy.frame_id);
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::DEPTH_STENCIL_ATTACHMENT,
                gl::TEXTURE_2D,
                copy.texture_id,
                0,
            );
            gl::DrawBuffer(gl::NONE);
            gl::ReadBuffer(gl::NONE);
            let status = gl::CheckFramebufferStatus(gl::FRAMEBUFFER);
            gl::BindFramebuffer(gl::FRAMEBUFFER, before as u32);
            status
        };
        if status != gl::FRAMEBUFFER_COMPLETE {
            return Err(EngineError::FrameBuffer(status));
        }
        Ok(copy)
    }

    /// Reads the depth of the frame buffer `from`, which has the same size.
    pub fn take(&self, from: u32) {
        let (width, height) = (self.size.0 as i32, self.size.1 as i32);
        unsafe {
            gl::BindFramebuffer(gl::READ_FRAMEBUFFER, from);
            gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, self.frame_id);
            let part = gl::DEPTH_BUFFER_BIT;
            gl::BlitFramebuffer(0, 0, width, height, 0, 0, width, height, part, gl::NEAREST);
            gl::BindFramebuffer(gl::FRAMEBUFFER, from);
        }
    }

    pub fn bind(&self, slot: u32) {
        unsafe {
            gl::ActiveTexture(gl::TEXTURE0 + slot);
            gl::BindTexture(gl::TEXTURE_2D, self.texture_id);
        }
    }
}

impl Drop for DepthCopy {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteFramebuffers(1, &self.frame_id);
            gl::DeleteTextures(1, &self.texture_id);
        }
    }
}
