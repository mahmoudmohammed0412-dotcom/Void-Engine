use std::cell::Cell;
use std::path::Path;

use super::{FilterMode, TextureFormat, TextureSettings};
use crate::EngineError;
use crate::assets::asset_path;
use crate::graphics::sharpen_texture;

pub struct Texture {
    texture_id: u32,
    /// Only the picture of a camera gets another size.
    size: Cell<(u32, u32)>,
    settings: TextureSettings,
    sharpness: Cell<u32>,
}

fn premultiply(image: &mut image::RgbaImage) {
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let [r, g, b] = [r, g, b].map(|c| (u32::from(c) * u32::from(a)).div_ceil(255) as u8);
        pixel.0 = [r, g, b, a];
    }
}

impl Texture {
    pub fn load(
        path: impl AsRef<Path>,
        settings: TextureSettings,
        flip: bool,
    ) -> Result<Self, EngineError> {
        let path = asset_path(path);
        let image =
            image::open(&path).map_err(|e| EngineError::Image { path, reason: e.to_string() })?;
        Ok(Self::from_image(image, settings, flip))
    }

    /// `bytes` is a whole png, jpg... file. `name` is only for the error.
    pub fn from_memory(
        name: &str,
        bytes: &[u8],
        settings: TextureSettings,
        flip: bool,
    ) -> Result<Self, EngineError> {
        let image = image::load_from_memory(bytes)
            .map_err(|e| EngineError::Image { path: name.into(), reason: e.to_string() })?;
        Ok(Self::from_image(image, settings, flip))
    }

    fn from_image(image: image::DynamicImage, mut settings: TextureSettings, flip: bool) -> Self {
        let mut image = image.into_rgba8();
        if flip {
            image::imageops::flip_vertical_in_place(&mut image);
        }
        if settings.premultiply {
            premultiply(&mut image);
        }
        // the decoded image is always RGBA
        if settings.format != TextureFormat::Srgb8A8 {
            settings.format = TextureFormat::Rgba8;
        }
        Self::create(image.width(), image.height(), settings, Some(&image))
    }

    /// Not on the graphics card.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self {
            texture_id: 0,
            size: Cell::new((1, 1)),
            settings: TextureSettings::default(),
            sharpness: Cell::new(1),
        }
    }

    /// One byte per pixel, shown as gray.
    pub fn from_gray(bytes: &[u8], width: u32, height: u32, filter: FilterMode) -> Self {
        let settings = TextureSettings {
            format: TextureFormat::Red8,
            filter,
            generate_mipmap: filter == FilterMode::Mipmap,
            ..Default::default()
        };
        let texture = Self::create(width, height, settings, Some(bytes));
        let swizzle = [gl::RED, gl::RED, gl::RED, gl::ONE].map(|channel| channel as i32);
        texture.bind(0);
        unsafe {
            gl::TexParameteriv(gl::TEXTURE_2D, gl::TEXTURE_SWIZZLE_RGBA, swizzle.as_ptr());
        }
        texture.unbind();
        texture
    }

    pub fn from_rgba(bytes: &[u8], width: u32, height: u32, settings: TextureSettings) -> Self {
        Self::create(width, height, settings, Some(bytes))
    }

    pub fn create_empty(width: u32, height: u32, settings: TextureSettings) -> Self {
        Self::create(width, height, settings, None)
    }

    fn create(width: u32, height: u32, settings: TextureSettings, data: Option<&[u8]>) -> Self {
        let channels = match settings.format {
            TextureFormat::Rgba8 | TextureFormat::Srgb8A8 => 4,
            TextureFormat::Rgb8 => 3,
            TextureFormat::Red8 => 1,
            TextureFormat::Rgba16F => 4,
            TextureFormat::Rgb11F => 3,
        };
        if let Some(data) = data {
            let expected = width as usize * height as usize * channels;
            assert_eq!(data.len(), expected, "texture data does not match its size");
        }

        let size = Cell::new((width, height));
        let mut texture = Self { texture_id: 0, size, settings, sharpness: Cell::new(1) };
        unsafe { gl::GenTextures(1, &mut texture.texture_id) };
        texture.bind(0);
        let target = settings.texture_type as u32;
        let format = settings.format;
        unsafe {
            gl::TexParameteri(target, gl::TEXTURE_WRAP_S, settings.wrap as i32);
            gl::TexParameteri(target, gl::TEXTURE_WRAP_T, settings.wrap as i32);
            gl::TexParameteri(target, gl::TEXTURE_MIN_FILTER, settings.filter.min_filter() as i32);
            gl::TexParameteri(target, gl::TEXTURE_MAG_FILTER, settings.filter.mag_filter() as i32);
            // rows are not padded to 4 bytes
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(
                target,
                0,
                format.sized() as i32,
                width as i32,
                height as i32,
                0,
                format.format(),
                gl::UNSIGNED_BYTE,
                data.map_or(std::ptr::null(), |data| data.as_ptr().cast()),
            );
            if settings.generate_mipmap {
                gl::GenerateMipmap(target);
            }
        }
        texture.unbind();
        texture
    }

    pub fn bind(&self, slot: u32) {
        unsafe {
            gl::ActiveTexture(gl::TEXTURE0 + slot);
            gl::BindTexture(self.settings.texture_type as u32, self.texture_id);
        }
    }

    /// Binds it, with the sharpness of the graphics settings.
    pub(crate) fn bind_sharp(&self, slot: u32, sharpness: u32) {
        self.bind(slot);
        // pixel art and pictures without smaller copies do not need it
        let is_smooth = self.settings.filter == FilterMode::Mipmap;
        if is_smooth && self.sharpness.replace(sharpness) != sharpness {
            sharpen_texture(sharpness);
        }
    }

    /// Takes the size and the colors of the frame buffer that is in use for reading.
    pub(crate) fn copy_frame(&self, format: TextureFormat, (width, height): (u32, u32)) {
        self.bind(0);
        let swizzle = [gl::RED, gl::GREEN, gl::BLUE, gl::ONE].map(|channel| channel as i32);
        let (sized, target) = (format.sized(), gl::TEXTURE_2D);
        unsafe {
            gl::CopyTexImage2D(target, 0, sized, 0, 0, width as i32, height as i32, 0);
            // a picture of the world is never see-through
            gl::TexParameteriv(target, gl::TEXTURE_SWIZZLE_RGBA, swizzle.as_ptr());
        }
        self.unbind();
        self.size.set((width, height));
    }

    pub fn unbind(&self) {
        unsafe { gl::BindTexture(self.settings.texture_type as u32, 0) }
    }

    pub fn id(&self) -> u32 {
        self.texture_id
    }

    pub fn width(&self) -> u32 {
        self.size.get().0
    }

    pub fn height(&self) -> u32 {
        self.size.get().1
    }

    pub fn settings(&self) -> &TextureSettings {
        &self.settings
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        // the one of a test
        if self.texture_id == 0 {
            return;
        }
        unsafe { gl::DeleteTextures(1, &self.texture_id) }
    }
}
