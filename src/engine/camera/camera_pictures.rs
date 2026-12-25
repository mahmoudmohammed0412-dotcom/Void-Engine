use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::texture::{FilterMode, Texture, TextureSettings, WrapMode};

/// The pictures of the cameras that do not show on the screen, by name.
/// Everything that loads textures has the same list.
#[derive(Clone, Default)]
pub struct CameraPictures(Rc<RefCell<HashMap<String, Rc<Texture>>>>);

impl CameraPictures {
    /// The start of the texture key, as in `camera:Mirror`.
    pub const PREFIX: &str = "camera:";

    pub fn key(name: &str) -> String {
        format!("{}{name}", Self::PREFIX)
    }

    /// It is black until a camera with this name draws it.
    pub fn picture(&self, name: &str) -> Rc<Texture> {
        let black = || {
            let settings = TextureSettings {
                filter: FilterMode::Linear,
                wrap: WrapMode::Clamp,
                generate_mipmap: false,
                ..Default::default()
            };
            Rc::new(Texture::from_rgba(&[0, 0, 0, 255], 1, 1, settings))
        };
        self.0.borrow_mut().entry(name.to_string()).or_insert_with(black).clone()
    }

    /// None when nothing shows it, so it needs no drawing.
    pub(crate) fn used(&self, name: &str) -> Option<Rc<Texture>> {
        self.0.borrow().get(name).cloned()
    }
}
