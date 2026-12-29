use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};

use glam::Vec3;
use image::imageops::{FilterType, crop_imm, flip_horizontal, resize};
use image::{Rgb, RgbImage};

use super::SkyBox;
use crate::EngineError;
use crate::assets::{AssetKind, AssetLibrary, FOLDER, asset_path, engine_path};

/// The names of the pictures in the folder of a sky, in the order of OpenGL.
const SIDES: [[&str; 3]; 6] = [
    ["right", "px", "posx"],
    ["left", "nx", "negx"],
    ["top", "py", "posy"],
    ["bottom", "ny", "negy"],
    ["front", "pz", "posz"],
    ["back", "nz", "negz"],
];
const MAX_SIZE: u32 = 2048;

/// Which side `skybox/Right.jpg` is.
pub fn sky_side(file: impl AsRef<Path>) -> Option<usize> {
    let name = file.as_ref().file_stem()?.to_str()?.to_lowercase();
    SIDES.iter().position(|names| names.contains(&name.as_str()))
}

/// Every sky of the project that is not the default one: folders with six pictures such as `Skies/Night/`, and then the other
/// pictures.
pub fn sky_choices(assets: &AssetLibrary) -> Vec<String> {
    let pictures = assets.files_of(AssetKind::Texture);
    let (mut folders, mut others) = (Vec::<(String, [bool; 6])>::new(), Vec::new());
    for key in &pictures {
        let folder = folder_of(key);
        match sky_side(key) {
            Some(side) if !folder.is_empty() => {
                match folders.iter_mut().find(|(other, _)| other == folder) {
                    Some((_, sides)) => sides[side] = true,
                    None => {
                        let mut sides = [false; 6];
                        sides[side] = true;
                        folders.push((folder.to_string(), sides));
                    }
                }
            }
            _ => others.push(key.clone()),
        }
    }
    let default = format!("{}/", SkyBox::DEFAULT);
    let full = folders
        .into_iter()
        .filter(|(folder, sides)| *folder != default && !sides.contains(&false));
    full.map(|(folder, _)| folder).chain(others).collect()
}

/// `Skies/Night/top.png` is in `Skies/Night/`.
fn folder_of(key: &str) -> &str {
    key.rfind('/').map_or("", |end| &key[..=end])
}

fn open(path: PathBuf) -> Result<RgbImage, EngineError> {
    match image::open(&path) {
        Ok(image) => Ok(image.into_rgb8()),
        Err(e) => Err(EngineError::Image { path, reason: e.to_string() }),
    }
}

/// The six sides of a sky: right, left, top, bottom, front and back.
pub(super) fn load_sky(name: &str) -> Result<[RgbImage; 6], EngineError> {
    let relative = Path::new(FOLDER).join(name.trim_end_matches('/'));
    let mut path = asset_path(&relative);
    if !path.exists() {
        // a new scene needs a sky, also when the project has none
        path = engine_path(&relative);
    }
    if path.is_dir() { load_folder(&path) } else { Ok(cut(&open(path)?)) }
}

fn load_folder(folder: &Path) -> Result<[RgbImage; 6], EngineError> {
    let failed = |reason: String| EngineError::Image { path: folder.to_path_buf(), reason };
    let mut files: [Option<PathBuf>; 6] = Default::default();
    for file in std::fs::read_dir(folder).map_err(|e| failed(e.to_string()))?.flatten() {
        let path = file.path();
        let is_picture = AssetKind::of(&path) == Some(AssetKind::Texture);
        if let Some(side) = sky_side(&path).filter(|_| is_picture) {
            files[side] = Some(path);
        }
    }
    if let Some(side) = files.iter().position(Option::is_none) {
        let missing = SIDES[side][0];
        return Err(failed(format!("a sky needs six pictures, and {missing} is missing")));
    }
    let mut sides: [RgbImage; 6] = Default::default();
    let loaded: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> =
            files.into_iter().flatten().map(|path| scope.spawn(|| open(path))).collect();
        threads.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    for (side, image) in sides.iter_mut().zip(loaded) {
        *side = image?;
    }
    // OpenGL shows nothing when one has another size
    let size = sides[0].width().min(sides[0].height());
    for side in &mut sides {
        if side.dimensions() != (size, size) {
            *side = resize(side, size, size, FilterType::Triangle);
        }
    }
    Ok(sides)
}

/// One picture is a cross with six sides when it is 4 wide and 3 high, or else a panorama.
fn cut(image: &RgbImage) -> [RgbImage; 6] {
    let (width, height) = image.dimensions();
    let is_cross = (width * 3).abs_diff(height * 4) * 30 < width * 3;
    if is_cross { cut_cross(image) } else { cut_panorama(image) }
}

fn cut_cross(image: &RgbImage) -> [RgbImage; 6] {
    let (width, height) = (image.width() / 4, image.height() / 3);
    let size = width.min(height).max(1);
    // a cube is seen from the inside, so left and right change their places
    [(0, 1), (2, 1), (1, 0), (1, 2), (1, 1), (3, 1)].map(|(x, y)| {
        let part = crop_imm(image, x * width, y * height, size, size).to_image();
        flip_horizontal(&part)
    })
}

/// The middle of the picture is where a new camera looks.
fn cut_panorama(image: &RgbImage) -> [RgbImage; 6] {
    let size = (image.width() / 4).clamp(1, MAX_SIZE);
    let mut sides: [RgbImage; 6] = Default::default();
    std::thread::scope(|scope| {
        for (index, side) in sides.iter_mut().enumerate() {
            scope.spawn(move || {
                *side = RgbImage::from_fn(size, size, |x, y| {
                    let place = |i: u32| (i as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                    color_at(image, direction(index, place(x), place(y)))
                });
            });
        }
    });
    sides
}

/// Where a pixel of a side is. `x` and `y` go from -1 to 1, and `y` goes down.
fn direction(side: usize, x: f32, y: f32) -> Vec3 {
    match side {
        0 => Vec3::new(1.0, -y, -x),
        1 => Vec3::new(-1.0, -y, x),
        2 => Vec3::new(x, 1.0, y),
        3 => Vec3::new(x, -1.0, -y),
        4 => Vec3::new(x, -y, 1.0),
        _ => Vec3::new(-x, -y, -1.0),
    }
}

/// Mixes the four pixels around the place.
fn color_at(image: &RgbImage, direction: Vec3) -> Rgb<u8> {
    let (width, height) = (image.width() as i32, image.height() as i32);
    let direction = direction.normalize();
    let x = (0.5 + direction.x.atan2(-direction.z) / TAU) * width as f32 - 0.5;
    let y = direction.y.clamp(-1.0, 1.0).acos() / PI * height as f32 - 0.5;
    let (left, up) = (x.floor(), y.floor());
    let (right_part, down_part) = (x - left, y - up);
    let mut color = Vec3::ZERO;
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let part = if dx == 1 { right_part } else { 1.0 - right_part }
            * if dy == 1 { down_part } else { 1.0 - down_part };
        // the left and the right side of a panorama meet
        let column = (left as i32 + dx).rem_euclid(width);
        let row = (up as i32 + dy).clamp(0, height - 1);
        let Rgb(pixel) = image.get_pixel(column as u32, row as u32);
        color += Vec3::from(pixel.map(f32::from)) * part;
    }
    Rgb(color.to_array().map(|channel| channel.round() as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb<u8> = Rgb([255, 0, 0]);
    const BLUE: Rgb<u8> = Rgb([0, 0, 255]);

    fn middle(side: &RgbImage) -> Rgb<u8> {
        *side.get_pixel(side.width() / 2, side.height() / 2)
    }

    #[test]
    fn a_panorama_is_around_the_camera() {
        // a camera looks along -z, and +x is on its right
        let colors: [Rgb<u8>; 4] = [10, 60, 110, 160].map(|gray| Rgb([gray; 3]));
        let image = RgbImage::from_fn(256, 128, |x, y| match y {
            0..16 => RED,
            112.. => BLUE,
            // the parts are around the left, the middle, the right and the ends
            _ => colors[((x + 32) / 64 % 4) as usize],
        });
        let sides = cut(&image);
        let [behind, left, ahead, right] = colors;
        assert_eq!(sides.each_ref().map(middle), [right, left, RED, BLUE, behind, ahead]);
        assert!(sides.iter().all(|side| side.dimensions() == (64, 64)));

        // what is on the right in the picture is on the right for the camera too
        let image = RgbImage::from_fn(256, 128, |x, _| if x < 128 { RED } else { BLUE });
        let ahead = &cut(&image)[5];
        let column = |x: f32| ((1.0 - x) * 32.0) as u32;
        assert_eq!(*ahead.get_pixel(column(0.5), 32), BLUE);
        assert_eq!(*ahead.get_pixel(column(-0.5), 32), RED);
    }

    #[test]
    fn a_cross_has_six_sides() {
        let image = RgbImage::from_fn(40, 30, |x, y| Rgb([(x / 10) as u8, (y / 10) as u8, 0]));
        let cells = [[0, 1], [2, 1], [1, 0], [1, 2], [1, 1], [3, 1]];
        let sides = cut(&image);
        assert_eq!(sides.each_ref().map(middle), cells.map(|[x, y]| Rgb([x, y, 0])));
    }

    #[test]
    fn sides_have_several_names() {
        for (file, side) in [("a/Right.JPG", Some(0)), ("ny.png", Some(3)), ("sky.png", None)] {
            assert_eq!(sky_side(file), side, "{file}");
        }
    }

    #[test]
    fn a_sky_tells_what_is_missing() {
        let folder = std::env::temp_dir().join(format!("opengl-sky-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let sides = ["right", "left", "top", "bottom", "front"];
        for (size, side) in (4..).zip(sides) {
            RgbImage::from_pixel(size, 4, RED)
                .save(folder.join(side).with_extension("png"))
                .unwrap();
        }
        let error = load_folder(&folder).err().unwrap().to_string();
        assert!(error.contains("back is missing"), "{error}");
        RgbImage::from_pixel(9, 7, BLUE).save(folder.join("back.png")).unwrap();
        let sides = load_folder(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        let sides = sides.unwrap();
        assert!(sides.iter().all(|side| side.dimensions() == (4, 4)));
        assert_eq!(middle(&sides[5]), BLUE);
    }
}
