use glam::{Mat4, Quat};
use serde::{Deserialize, Serialize};

use super::{CameraOutput, ECamera, Projection};
use crate::component::Component;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewTarget {
    /// An area of the screen.
    #[default]
    Screen,
    /// A picture that materials, sprites and UI images can show.
    Texture,
}

impl ViewTarget {
    pub const ALL: [Self; 2] = [Self::Screen, Self::Texture];

    pub fn name(self) -> &'static str {
        match self {
            Self::Screen => "Screen",
            Self::Texture => "Texture",
        }
    }
}

/// A camera at the place of its object. It looks where the object looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewCamera {
    pub projection: Projection,
    /// The angle it sees, in degrees.
    pub fov: f32,
    /// Nothing closer and nothing farther away is drawn. A far one needs a near side that is not
    /// too close, or surfaces in the distance flicker.
    pub near: f32,
    pub far: f32,
    /// From the middle of an orthographic picture to its top, in units of the world.
    pub size: f32,
    pub output: CameraOutput,
    pub target: ViewTarget,
    /// The name of its picture. `camera:Mirror` is the texture of a camera with the name `Mirror`.
    pub texture: String,
    pub texture_width: u32,
    pub texture_height: u32,
    /// `scene.camera` is this one. When there are several, it is the first one that is on.
    pub main: bool,
    /// The keys and the mouse move the main camera while the game plays.
    pub fly: bool,
    pub speed: f32,
    pub sensitivity: f32,
}

impl Component for ViewCamera {}

impl Default for ViewCamera {
    fn default() -> Self {
        Self {
            projection: Projection::Perspective,
            fov: 70.0,
            near: ECamera::DEFAULT_NEAR,
            far: ECamera::DEFAULT_FAR,
            size: ECamera::DEFAULT_SIZE,
            output: CameraOutput { order: 1, show_ui: false, ..Default::default() },
            target: ViewTarget::Screen,
            texture: "View".into(),
            texture_width: 1024,
            texture_height: 576,
            main: false,
            fly: false,
            speed: 5.0,
            sensitivity: 0.1,
        }
    }
}

/// Where an object is and how it is turned, without its scale.
pub(crate) fn without_scale(world: &Mat4) -> Option<Mat4> {
    if world.determinant() == 0.0 || !world.is_finite() {
        return None;
    }
    let (_, rotation, position): (_, Quat, _) = world.to_scale_rotation_translation();
    Some(Mat4::from_rotation_translation(rotation, position))
}

impl ViewCamera {
    pub const MAX_TEXTURE: u32 = 4096;

    /// Fills the screen and shows the UI.
    pub fn main() -> Self {
        Self { main: true, output: CameraOutput::default(), ..Self::default() }
    }

    pub fn texture_size(&self) -> (u32, u32) {
        let limit = |size: u32| size.clamp(1, Self::MAX_TEXTURE);
        (limit(self.texture_width), limit(self.texture_height))
    }

    /// `world` is the matrix of its object. None when that one has no size.
    pub fn camera(&self, world: &Mat4) -> Option<ECamera> {
        let mut camera = ECamera::new(1.0);
        camera.projection = self.projection;
        camera.set_fov(self.fov.clamp(1.0, 175.0));
        (camera.near, camera.far) = (self.near, self.far);
        camera.size = self.size;
        camera.output = self.output;
        camera.enabled = false;
        camera.look_from(without_scale(world)?);
        Some(camera)
    }
}
