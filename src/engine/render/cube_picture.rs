use glam::{Mat4, Vec3};

use super::FrameBuffer;
use crate::EngineError;
use crate::texture::TextureFormat;

/// Where each side looks and what is up there, in the order of OpenGL.
const SIDES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Y),
    (Vec3::NEG_X, Vec3::NEG_Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::Z, Vec3::NEG_Y),
    (Vec3::NEG_Z, Vec3::NEG_Y),
];

/// A picture in all directions around one place. A shader reads it like the sky.
pub(crate) struct CubePicture {
    texture_id: u32,
    /// A side is drawn here first, because the texture has no depth.
    side: FrameBuffer,
    size: u32,
}

impl CubePicture {
    pub const SIDES: usize = SIDES.len();

    /// With `hdr`, its colors can be brighter than white.
    pub fn new(size: u32, hdr: bool) -> Result<Self, EngineError> {
        let format = if hdr { TextureFormat::Rgba16F } else { TextureFormat::Rgba8 };
        let side = FrameBuffer::with_format(size, size, 0, format)?;
        let mut picture = Self { texture_id: 0, side, size };
        unsafe {
            gl::GenTextures(1, &mut picture.texture_id);
            picture.bind(0);
            for target in Self::targets() {
                let size = size as i32;
                gl::TexImage2D(
                    target,
                    0,
                    format.sized() as i32,
                    size,
                    size,
                    0,
                    gl::RGBA,
                    gl::FLOAT,
                    std::ptr::null(),
                );
            }
            for (name, value) in [
                (gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR),
                (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
                (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_R, gl::CLAMP_TO_EDGE),
            ] {
                gl::TexParameteri(gl::TEXTURE_CUBE_MAP, name, value as i32);
            }
            gl::GenerateMipmap(gl::TEXTURE_CUBE_MAP);
            gl::BindTexture(gl::TEXTURE_CUBE_MAP, 0);
        }
        Ok(picture)
    }

    fn targets() -> impl Iterator<Item = u32> {
        (gl::TEXTURE_CUBE_MAP_POSITIVE_X..).take(Self::SIDES)
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn is_hdr(&self) -> bool {
        self.side.color().settings().format == TextureFormat::Rgba16F
    }

    /// The place of a camera that looks at one side, from `eye`.
    pub fn camera_place(eye: Vec3, side: usize) -> Mat4 {
        let (front, up) = SIDES[side];
        let right = front.cross(up);
        Mat4::from_cols(right.extend(0.0), up.extend(0.0), (-front).extend(0.0), eye.extend(1.0))
    }

    /// Runs `draw` for one side. Call `finish` after the last one.
    pub fn render(&self, side: usize, window_size: (u32, u32), draw: impl FnOnce()) {
        self.side.render(window_size, draw);
        self.bind(0);
        self.side.copy_to_bound(gl::TEXTURE_CUBE_MAP_POSITIVE_X + side as u32);
    }

    /// Makes the blurred copies, which rough surfaces show.
    pub fn finish(&self) {
        self.bind(0);
        unsafe {
            gl::GenerateMipmap(gl::TEXTURE_CUBE_MAP);
            gl::BindTexture(gl::TEXTURE_CUBE_MAP, 0);
        }
    }

    pub fn bind(&self, slot: u32) {
        unsafe {
            gl::ActiveTexture(gl::TEXTURE0 + slot);
            gl::BindTexture(gl::TEXTURE_CUBE_MAP, self.texture_id);
        }
    }
}

impl Drop for CubePicture {
    fn drop(&mut self) {
        unsafe { gl::DeleteTextures(1, &self.texture_id) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cameras_look_at_all_sides_and_do_not_mirror() {
        for (side, (front, _)) in SIDES.into_iter().enumerate() {
            let place = CubePicture::camera_place(Vec3::ONE, side);
            assert!((place.determinant() - 1.0).abs() < 1e-6);
            assert_eq!(place.transform_vector3(Vec3::NEG_Z), front);
            assert_eq!(place.transform_point3(Vec3::ZERO), Vec3::ONE);
        }
    }
}
