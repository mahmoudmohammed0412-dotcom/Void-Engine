use std::path::Path;

use crate::EngineError;
use crate::assets::{asset_path, engine_path};

pub struct CubemapTexture {
    texture_id: u32,
}

impl CubemapTexture {
    /// The faces are: right, left, top, bottom, front, back.
    pub fn load(faces: [impl AsRef<Path>; 6]) -> Result<Self, EngineError> {
        let mut cubemap = Self { texture_id: 0 };
        unsafe {
            gl::Enable(gl::TEXTURE_CUBE_MAP_SEAMLESS);
            gl::GenTextures(1, &mut cubemap.texture_id);
        }

        for (target, face) in (gl::TEXTURE_CUBE_MAP_POSITIVE_X..).zip(faces) {
            let mut path = asset_path(&face);
            if !path.exists() {
                // a new scene needs a sky, also when the project has none
                path = engine_path(face.as_ref());
            }
            let image = image::open(&path)
                .map_err(|e| EngineError::Image { path, reason: e.to_string() })?
                .into_rgb8();
            cubemap.bind(0);
            unsafe {
                gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
                gl::TexImage2D(
                    target,
                    0,
                    gl::RGB8 as i32,
                    image.width() as i32,
                    image.height() as i32,
                    0,
                    gl::RGB,
                    gl::UNSIGNED_BYTE,
                    image.as_ptr().cast(),
                );
            }
        }

        cubemap.bind(0);
        for (name, value) in [
            (gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR),
            (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
            (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
            (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
            (gl::TEXTURE_WRAP_R, gl::CLAMP_TO_EDGE),
        ] {
            unsafe { gl::TexParameteri(gl::TEXTURE_CUBE_MAP, name, value as i32) };
        }
        // rough surfaces show the smaller copies, which are blurred
        unsafe { gl::GenerateMipmap(gl::TEXTURE_CUBE_MAP) };
        cubemap.unbind();
        Ok(cubemap)
    }

    pub fn bind(&self, slot: u32) {
        unsafe {
            gl::ActiveTexture(gl::TEXTURE0 + slot);
            gl::BindTexture(gl::TEXTURE_CUBE_MAP, self.texture_id);
        }
    }

    pub fn unbind(&self) {
        unsafe { gl::BindTexture(gl::TEXTURE_CUBE_MAP, 0) }
    }
}

impl Drop for CubemapTexture {
    fn drop(&mut self) {
        unsafe { gl::DeleteTextures(1, &self.texture_id) }
    }
}
