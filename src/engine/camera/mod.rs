mod camera_output;
mod camera_pictures;
mod e_camera;
mod fps_camera;
mod frustum;
mod projection;
mod view_camera;

use glam::{Mat4, Vec3};

pub use camera_output::{CameraOutput, Layout};
pub use camera_pictures::CameraPictures;
pub use e_camera::ECamera;
pub use fps_camera::FPSCamera;
pub use frustum::{Frustum, Sight, WorldBox};
pub use projection::Projection;
pub(crate) use view_camera::without_scale;
pub use view_camera::{ViewCamera, ViewTarget};

use crate::EngineContext;

pub trait Camera {
    fn update(&mut self, ctx: &mut EngineContext);
    fn position(&self) -> Vec3;
    fn view_matrix(&self) -> Mat4;
    fn projection_matrix(&self) -> Mat4;
}
