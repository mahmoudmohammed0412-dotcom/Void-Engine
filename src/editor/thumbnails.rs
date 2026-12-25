use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use image::RgbaImage;

use VOID::texture::{Texture, TextureSettings, WrapMode};

/// The longest side in pixels.
const SIZE: u32 = 128;

/// Small copies of the pictures. They are read on another thread, so the editor does not wait.
pub(super) struct Thumbnails {
    wanted: Sender<(String, PathBuf)>,
    ready: Receiver<(String, RgbaImage)>,
    /// None while it is read, and when the file is broken.
    pictures: HashMap<String, Option<Texture>>,
}

impl Default for Thumbnails {
    fn default() -> Self {
        let (wanted, files) = channel::<(String, PathBuf)>();
        let (sender, ready) = channel();
        // ends when the panel is gone
        std::thread::spawn(move || {
            for (key, path) in files {
                match image::open(&path) {
                    Ok(picture) => {
                        if sender.send((key, shrink(picture))).is_err() {
                            return;
                        }
                    }
                    Err(e) => report!(Warning, "[Editor] no preview of {}: {e}", path.display()),
                }
            }
        });
        Self { wanted, ready, pictures: HashMap::new() }
    }
}

/// Keeps the shape. A small picture stays as it is.
fn shrink(picture: image::DynamicImage) -> RgbaImage {
    if picture.width().max(picture.height()) <= SIZE {
        return picture.into_rgba8();
    }
    picture.thumbnail(SIZE, SIZE).into_rgba8()
}

impl Thumbnails {
    /// Call it once in a frame.
    pub fn update(&mut self) {
        let settings = TextureSettings { wrap: WrapMode::Clamp, ..Default::default() };
        for (key, picture) in self.ready.try_iter() {
            let texture = Texture::from_rgba(&picture, picture.width(), picture.height(), settings);
            self.pictures.insert(key, Some(texture));
        }
    }

    /// None until the picture is read.
    pub fn get(&mut self, key: &str, path: impl FnOnce() -> PathBuf) -> Option<&Texture> {
        if !self.pictures.contains_key(key) {
            self.pictures.insert(key.to_string(), None);
            // it only fails when the thread is gone, then the icon stays
            let _ = self.wanted.send((key.to_string(), path()));
        }
        self.pictures.get(key)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_pictures_get_small_and_keep_their_shape() {
        let small = shrink(image::DynamicImage::new_rgb8(1024, 512));
        assert_eq!(small.dimensions(), (128, 64));
        let same = shrink(image::DynamicImage::new_rgb8(16, 32));
        assert_eq!(same.dimensions(), (16, 32));
    }
}
