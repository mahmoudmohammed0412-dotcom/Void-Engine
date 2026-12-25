#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    Nearest,
    Linear,
    Mipmap,
}

impl FilterMode {
    pub fn min_filter(self) -> u32 {
        match self {
            Self::Nearest => gl::NEAREST,
            Self::Linear => gl::LINEAR,
            Self::Mipmap => gl::LINEAR_MIPMAP_LINEAR,
        }
    }

    pub fn mag_filter(self) -> u32 {
        match self {
            Self::Nearest => gl::NEAREST,
            Self::Linear | Self::Mipmap => gl::LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum WrapMode {
    Repeat = gl::REPEAT,
    Clamp = gl::CLAMP_TO_EDGE,
    MirroredRepeat = gl::MIRRORED_REPEAT,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum TextureType {
    Texture2D = gl::TEXTURE_2D,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureFormat {
    Rgba8,
    Rgb8,
    Red8,
    Srgb8A8,
    /// Its colors can be brighter than white. Only for pictures that the engine draws.
    Rgba16F,
    /// Like Rgba16F with half the memory, and less exact.
    Rgb11F,
}

impl TextureFormat {
    /// The format of the pixels sent to the GPU.
    pub fn format(self) -> u32 {
        match self {
            Self::Rgba8 | Self::Srgb8A8 | Self::Rgba16F => gl::RGBA,
            Self::Rgb8 | Self::Rgb11F => gl::RGB,
            Self::Red8 => gl::RED,
        }
    }

    /// The format the GPU stores.
    pub fn sized(self) -> u32 {
        match self {
            Self::Rgba8 => gl::RGBA8,
            Self::Rgba16F => gl::RGBA16F,
            Self::Rgb11F => gl::R11F_G11F_B10F,
            Self::Rgb8 => gl::RGB8,
            Self::Red8 => gl::R8,
            Self::Srgb8A8 => gl::SRGB8_ALPHA8,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TextureSettings {
    pub texture_type: TextureType,
    pub format: TextureFormat,
    pub filter: FilterMode,
    pub wrap: WrapMode,
    pub generate_mipmap: bool,
    /// Multiplies the colors of a loaded picture by their alpha, so the hidden color of see-through
    /// pixels does not show at the edges. The shader has to divide by the alpha.
    pub premultiply: bool,
}

impl Default for TextureSettings {
    fn default() -> Self {
        Self {
            texture_type: TextureType::Texture2D,
            format: TextureFormat::Rgba8,
            filter: FilterMode::Mipmap,
            wrap: WrapMode::Repeat,
            generate_mipmap: true,
            premultiply: false,
        }
    }
}

impl TextureSettings {
    /// Sharp pixels, for block textures.
    pub fn pixel_art() -> Self {
        Self {
            filter: FilterMode::Nearest,
            wrap: WrapMode::Clamp,
            generate_mipmap: false,
            ..Self::default()
        }
    }
}
