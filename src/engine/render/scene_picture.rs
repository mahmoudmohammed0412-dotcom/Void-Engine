use std::rc::Rc;

use super::post::{Moment, Post};
use super::{Effects, FrameBuffer};
use crate::texture::{Texture, TextureFormat};
use crate::{EngineContext, EngineError};

/// The pictures for one size and one choice of settings.
struct Buffers {
    scene: FrameBuffer,
    /// None without HDR, then the scene is shown as it is.
    post: Option<Post>,
}

impl Buffers {
    fn new(size: (u32, u32), samples: u32, hdr: bool) -> Result<Self, EngineError> {
        // colors in it can be brighter than white
        let format = if hdr { TextureFormat::Rgba16F } else { TextureFormat::Rgba8 };
        Ok(Self {
            scene: FrameBuffer::with_format(size.0, size.1, samples, format)?,
            post: hdr.then(|| Post::new(size)).transpose()?,
        })
    }

    fn finished(&self) -> &FrameBuffer {
        self.post.as_ref().map_or(&self.scene, Post::finished)
    }
}

/// The picture of a scene, as the graphics settings want it.
#[derive(Default)]
pub struct ScenePicture {
    buffers: Option<Buffers>,
    /// The graphics card could not do it, so it is not tried in every frame.
    no_hdr: bool,
}

impl ScenePicture {
    fn update(&mut self, engine: &EngineContext, size: (u32, u32)) {
        let size = engine.graphics.picture_size(size);
        let samples = engine.graphics.samples(&engine.graphics_limits);
        let hdr = engine.graphics.hdr && !self.no_hdr;
        let fits = self.buffers.as_ref().is_some_and(|buffers| {
            let color = buffers.scene.color();
            let current = (color.width(), color.height());
            (current, buffers.scene.samples(), buffers.post.is_some()) == (size, samples, hdr)
        });
        if fits {
            return;
        }
        // the old one first, two big ones may not fit in the memory
        self.buffers = None;
        let make =
            |hdr| Buffers::new(size, samples, hdr).inspect_err(|e| report!(Error, "{e}")).ok();
        self.buffers = make(hdr);
        if self.buffers.is_none() && hdr {
            self.no_hdr = true;
            self.buffers = make(false);
        }
    }

    /// `size` is the place on the screen in pixels, and `render` gets its shape.
    /// None when the graphics card can not make the picture, then `render` did not run.
    pub(crate) fn draw(
        &mut self,
        engine: &mut EngineContext,
        size: (u32, u32),
        effects: &Effects,
        moment: Moment,
        render: impl FnOnce(&mut EngineContext, f32),
    ) -> Option<Rc<Texture>> {
        self.update(engine, size);
        let buffers = self.buffers.as_ref()?;
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        buffers.scene.render(engine.size(), || render(engine, aspect));
        if let Some(post) = &buffers.post {
            post.apply(buffers.scene.color(), effects, moment, engine.size());
        }
        Some(buffers.finished().shared_color())
    }

    pub(crate) fn finished(&self) -> Option<&FrameBuffer> {
        self.buffers.as_ref().map(Buffers::finished)
    }

    /// Fills the window with the last picture.
    pub fn show(&self, engine: &EngineContext) {
        if let Some(buffers) = &self.buffers {
            buffers.finished().show(engine.size());
        }
    }
}
