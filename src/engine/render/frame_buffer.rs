use std::rc::Rc;

use crate::EngineError;
use crate::texture::{FilterMode, Texture, TextureFormat, TextureSettings, WrapMode};

/// The OpenGL objects of one target.
#[derive(Default)]
struct Target {
    renderer_id: u32,
    depth_id: u32,
    /// 0 when the color is in a texture.
    color_id: u32,
}

impl Target {
    /// Draws into `color`.
    fn with_texture(color: &Texture) -> Self {
        let mut target = Self::default();
        unsafe {
            gl::GenFramebuffers(1, &mut target.renderer_id);
            gl::BindFramebuffer(gl::FRAMEBUFFER, target.renderer_id);
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                color.id(),
                0,
            );
        }
        target
    }

    /// Has several colors for each pixel, which are mixed later.
    fn with_samples(width: u32, height: u32, samples: u32, format: TextureFormat) -> Self {
        let mut target = Self::default();
        unsafe {
            gl::GenFramebuffers(1, &mut target.renderer_id);
            gl::BindFramebuffer(gl::FRAMEBUFFER, target.renderer_id);
        }
        target.color_id = add_buffer(gl::COLOR_ATTACHMENT0, format.sized(), width, height, samples);
        target
    }

    fn add_depth(&mut self, width: u32, height: u32, samples: u32) {
        let format = gl::DEPTH24_STENCIL8;
        self.depth_id = add_buffer(gl::DEPTH_STENCIL_ATTACHMENT, format, width, height, samples);
    }
}

/// For the frame buffer that is in use.
fn add_buffer(attachment: u32, format: u32, width: u32, height: u32, samples: u32) -> u32 {
    let mut id = 0;
    let (width, height, samples) = (width as i32, height as i32, samples as i32);
    unsafe {
        gl::GenRenderbuffers(1, &mut id);
        gl::BindRenderbuffer(gl::RENDERBUFFER, id);
        gl::RenderbufferStorageMultisample(gl::RENDERBUFFER, samples, format, width, height);
        gl::FramebufferRenderbuffer(gl::FRAMEBUFFER, attachment, gl::RENDERBUFFER, id);
    }
    id
}

/// Also goes back to the window.
fn check() -> Result<(), EngineError> {
    let status = unsafe {
        let status = gl::CheckFramebufferStatus(gl::FRAMEBUFFER);
        gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
        status
    };
    if status != gl::FRAMEBUFFER_COMPLETE {
        return Err(EngineError::FrameBuffer(status));
    }
    Ok(())
}

impl Drop for Target {
    fn drop(&mut self) {
        // OpenGL ignores a 0
        unsafe {
            gl::DeleteFramebuffers(1, &self.renderer_id);
            gl::DeleteRenderbuffers(1, &self.depth_id);
            gl::DeleteRenderbuffers(1, &self.color_id);
        }
    }
}

fn empty_picture(width: u32, height: u32, format: TextureFormat) -> Texture {
    let settings = TextureSettings {
        format,
        filter: FilterMode::Linear,
        wrap: WrapMode::Clamp,
        generate_mipmap: false,
        ..Default::default()
    };
    Texture::create_empty(width, height, settings)
}

/// All four sides of a picture.
fn whole((width, height): (u32, u32)) -> [u32; 4] {
    [0, 0, width, height]
}

/// An off-screen target with a color texture and a depth/stencil buffer.
pub struct FrameBuffer {
    picture: Target,
    /// For smooth edges: the scene is drawn here and then mixed into the picture.
    smooth: Option<Target>,
    color: Rc<Texture>,
    samples: u32,
}

impl FrameBuffer {
    pub fn new(width: u32, height: u32) -> Result<Self, EngineError> {
        Self::with_samples(width, height, 0)
    }

    /// Without depth, for work on a whole picture.
    pub(crate) fn only_color(
        width: u32,
        height: u32,
        format: TextureFormat,
    ) -> Result<Self, EngineError> {
        let color = empty_picture(width, height, format);
        let picture = Target::with_texture(&color);
        check()?;
        Ok(Self { picture, smooth: None, color: Rc::new(color), samples: 0 })
    }

    /// 2, 4 or 8 `samples` make the edges smooth, 0 does not.
    pub fn with_samples(width: u32, height: u32, samples: u32) -> Result<Self, EngineError> {
        Self::with_format(width, height, samples, TextureFormat::Rgba8)
    }

    pub(crate) fn with_format(
        width: u32,
        height: u32,
        samples: u32,
        format: TextureFormat,
    ) -> Result<Self, EngineError> {
        let color = empty_picture(width, height, format);
        let mut picture = Target::with_texture(&color);
        if samples == 0 {
            picture.add_depth(width, height, 0);
        }
        check()?;

        let smooth = if samples > 0 {
            let mut target = Target::with_samples(width, height, samples, format);
            target.add_depth(width, height, samples);
            check()?;
            Some(target)
        } else {
            None
        };
        Ok(Self { picture, smooth, color: Rc::new(color), samples })
    }

    /// Runs `draw` into this buffer, then goes back to the window.
    pub fn render(&self, window_size: (u32, u32), draw: impl FnOnce()) {
        let target = self.smooth.as_ref().unwrap_or(&self.picture);
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, target.renderer_id);
            gl::Viewport(0, 0, self.color.width() as i32, self.color.height() as i32);
            gl::ClearColor(0.1, 0.1, 0.1, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        }
        draw();
        if self.smooth.is_some() {
            let size = (self.color.width(), self.color.height());
            self.copy(target, self.picture.renderer_id, whole(size), gl::NEAREST);
        }
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
            gl::Viewport(0, 0, window_size.0 as i32, window_size.1 as i32);
        }
    }

    /// Runs `draw`, which must cover the whole picture. The buffer stays in use.
    pub(crate) fn fill(&self, draw: impl FnOnce()) {
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.picture.renderer_id);
            gl::Viewport(0, 0, self.color.width() as i32, self.color.height() as i32);
        }
        draw();
    }

    /// Fills the window with the picture.
    pub fn show(&self, window_size: (u32, u32)) {
        self.copy(&self.picture, 0, whole(window_size), gl::LINEAR);
        unsafe { gl::BindFramebuffer(gl::FRAMEBUFFER, 0) }
    }

    /// Fills a part of another buffer: the left, lower, right and upper side.
    pub(crate) fn copy_to(&self, target: &Self, sides: [u32; 4]) {
        let same =
            [sides[2] - sides[0], sides[3] - sides[1]] == [self.color.width(), self.color.height()];
        let filter = if same { gl::NEAREST } else { gl::LINEAR };
        self.copy(&self.picture, target.picture.renderer_id, sides, filter);
    }

    /// Fills a part of the texture that is in use, such as one side of a cube.
    pub(crate) fn copy_to_bound(&self, target: u32) {
        let (width, height) = (self.color.width() as i32, self.color.height() as i32);
        unsafe {
            gl::BindFramebuffer(gl::READ_FRAMEBUFFER, self.picture.renderer_id);
            gl::CopyTexSubImage2D(target, 0, 0, 0, 0, 0, width, height);
            gl::BindFramebuffer(gl::READ_FRAMEBUFFER, 0);
        }
    }

    pub(crate) fn copy_to_texture(&self, texture: &Texture) {
        unsafe { gl::BindFramebuffer(gl::READ_FRAMEBUFFER, self.picture.renderer_id) }
        texture.copy_frame(self.color.settings().format, (self.color.width(), self.color.height()));
        unsafe { gl::BindFramebuffer(gl::READ_FRAMEBUFFER, 0) }
    }

    /// Goes back to the window.
    pub(crate) fn leave(window_size: (u32, u32)) {
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
            gl::Viewport(0, 0, window_size.0 as i32, window_size.1 as i32);
        }
    }

    pub(crate) fn fits(&self, size: (u32, u32), samples: u32, format: TextureFormat) -> bool {
        let color = &self.color;
        (color.width(), color.height()) == size
            && self.samples == samples
            && color.settings().format == format
    }

    fn copy(&self, from: &Target, to: u32, sides: [u32; 4], filter: u32) {
        let (own_width, own_height) = (self.color.width() as i32, self.color.height() as i32);
        let [left, low, right, high] = sides.map(|side| side as i32);
        unsafe {
            gl::BindFramebuffer(gl::READ_FRAMEBUFFER, from.renderer_id);
            gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, to);
            gl::BlitFramebuffer(
                0,
                0,
                own_width,
                own_height,
                left,
                low,
                right,
                high,
                gl::COLOR_BUFFER_BIT,
                filter,
            );
        }
    }

    pub fn color(&self) -> &Texture {
        &self.color
    }

    pub(crate) fn shared_color(&self) -> Rc<Texture> {
        self.color.clone()
    }

    pub fn samples(&self) -> u32 {
        self.samples
    }
}
