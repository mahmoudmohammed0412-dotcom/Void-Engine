use std::collections::HashMap;
use std::rc::Rc;

use crate::assets::asset_file;
use crate::camera::CameraPictures;
use crate::texture::{Texture, TextureSettings, WrapMode};

/// The pictures of sprites and particles. Each file is loaded once.
#[derive(Default)]
pub(crate) struct PictureFiles {
    /// By file, and if its pixels are sharp. None could not be loaded.
    textures: HashMap<(String, bool), Option<Rc<Texture>>>,
}

impl PictureFiles {
    /// `file` is a picture in the assets folder, or a camera that draws into a texture.
    pub fn get(
        &mut self,
        file: &str,
        pixel_art: bool,
        cameras: &CameraPictures,
    ) -> Option<Rc<Texture>> {
        if let Some(name) = file.strip_prefix(CameraPictures::PREFIX) {
            return Some(cameras.picture(name));
        }
        let load = || {
            let settings = if pixel_art {
                TextureSettings::pixel_art()
            } else {
                // the other side of the picture must not show at the edge
                TextureSettings { wrap: WrapMode::Clamp, ..Default::default() }
            };
            let settings = TextureSettings { premultiply: true, ..settings };
            let texture = Texture::load(asset_file(file), settings, true);
            texture.inspect_err(|e| report!(Error, "{e}")).ok().map(Rc::new)
        };
        self.textures.entry((file.to_string(), pixel_art)).or_insert_with(load).clone()
    }
}
