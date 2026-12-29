use glam::camera::rh::proj::opengl;
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};

use super::{Camera, CameraOutput, Projection};
use crate::EngineContext;
use crate::component::Transform;
use crate::core::KeyCode;
use crate::ecs::EngineObject;

/// The scene camera. It moves on the ground plane, whatever the pitch is.
#[derive(Clone)]
pub struct ECamera {
    pub transform: Transform,
    pub projection: Projection,
    /// From the middle of an orthographic picture to its top, in units of the world.
    pub size: f32,
    fov: f32,
    aspect: f32,
    /// Nothing closer and nothing farther away is drawn.
    pub near: f32,
    pub far: f32,
    pub speed: f32,
    pub sensitivity: f32,
    /// False when the keys and the mouse must not move it.
    pub enabled: bool,
    pub output: CameraOutput,
    /// False when the main camera has no place on the screen.
    pub shown: bool,
    /// Used instead of the rotation, which can not roll.
    view: Option<Mat4>,
    /// A plane in the world. Nothing behind it is drawn.
    pub(crate) clip: Option<Vec4>,
    /// This object is not drawn.
    pub(crate) hidden: Option<EngineObject>,
    /// It takes the picture of a reflection probe, which has no fine details.
    pub(crate) for_probe: bool,
}

impl ECamera {
    pub const DEFAULT_SIZE: f32 = 5.0;
    pub const DEFAULT_NEAR: f32 = 0.01;
    pub const DEFAULT_FAR: f32 = 1000.0;

    pub fn new(aspect: f32) -> Self {
        Self {
            transform: Transform::default(),
            projection: Projection::default(),
            size: Self::DEFAULT_SIZE,
            fov: 70.0,
            aspect,
            near: Self::DEFAULT_NEAR,
            far: Self::DEFAULT_FAR,
            speed: 5.0,
            sensitivity: 0.1,
            enabled: true,
            output: CameraOutput::default(),
            shown: true,
            view: None,
            clip: None,
            hidden: None,
            for_probe: false,
        }
    }

    pub fn set_aspect(&mut self, aspect: f32) {
        self.aspect = aspect;
    }

    pub(crate) fn aspect(&self) -> f32 {
        self.aspect
    }

    /// Looks along the -Z of this matrix, which has no scale.
    pub(crate) fn look_from(&mut self, world: Mat4) {
        self.view = Some(world.inverse());
        self.transform.position = world.w_axis.truncate();
    }

    /// Takes the place of an object. `world` has no scale.
    pub(crate) fn place(&mut self, world: &Mat4) {
        let (yaw, pitch, roll) = Quat::from_mat4(world).to_euler(EulerRot::YXZ);
        let old = self.transform.rotation.y;
        // the same direction as before keeps nearly the same number
        let yaw = -yaw.to_degrees();
        let yaw = yaw - ((yaw - old) / 360.0).round() * 360.0;
        self.transform.rotation = Vec3::new(-pitch.to_degrees(), yaw, 0.0);
        self.transform.position = world.w_axis.truncate();
        self.view = (roll.abs() > 1e-4).then(|| world.inverse());
    }

    /// How an object is turned that looks where a camera with these angles looks.
    pub(crate) fn turned(rotation: Vec3) -> Quat {
        Quat::from_rotation_y(-rotation.y.to_radians())
            * Quat::from_rotation_x(-rotation.x.to_radians())
    }

    /// True when it leans to the side, which the angles can not say.
    pub(crate) fn is_rolled(&self) -> bool {
        self.view.is_some()
    }

    pub(crate) fn stop_roll(&mut self) {
        self.view = None;
    }

    pub fn fov(&self) -> f32 {
        self.fov
    }

    pub fn set_fov(&mut self, fov: f32) {
        self.fov = fov;
    }

    pub fn is_orthographic(&self) -> bool {
        self.projection == Projection::Orthographic
    }

    /// The near and the far side, also when the numbers make no sense.
    fn sides(&self) -> (f32, f32) {
        let near = if self.near > 0.0 { self.near.min(1e6) } else { Self::DEFAULT_NEAR };
        let far = if self.far.is_finite() { self.far } else { Self::DEFAULT_FAR };
        (near, far.max(near * 1.01))
    }

    fn perspective(&self) -> Mat4 {
        let (near, far) = self.sides();
        opengl::perspective(self.fov.to_radians(), self.aspect, near, far)
    }

    /// The sky is endlessly far away, so it always needs a perspective.
    pub fn sky_projection(&self) -> Mat4 {
        self.perspective()
    }

    /// Where the camera looks, with the pitch.
    pub fn front(&self) -> Vec3 {
        -self.view_matrix().row(2).truncate()
    }

    fn forward(&self) -> Vec3 {
        let yaw = self.transform.rotation.y.to_radians();
        Vec3::new(yaw.sin(), 0.0, -yaw.cos())
    }

    pub fn right(&self) -> Vec3 {
        if let Some(view) = self.view {
            return view.row(0).truncate();
        }
        let yaw = self.transform.rotation.y.to_radians();
        Vec3::new(yaw.cos(), 0.0, yaw.sin())
    }

    pub fn up(&self) -> Vec3 {
        self.right().cross(self.front())
    }

    /// The projection for drawing: its near side is the clip plane, when there is one.
    pub(crate) fn clipped_projection(&self) -> Mat4 {
        let projection = self.projection_matrix();
        let Some(clip) = self.clip else { return projection };
        let view = self.view_matrix();
        let plane = view.inverse().transpose() * clip;
        // the camera must be behind the plane, with some space for the numbers
        if plane.w > -1e-3 {
            return projection;
        }
        let corner = Vec4::new(plane.x.signum(), plane.y.signum(), 1.0, 1.0);
        let far = projection.inverse() * corner;
        let near = plane * (2.0 * projection.row(3).dot(far) / plane.dot(far)) - projection.row(3);
        let rows = projection.transpose();
        Mat4::from_cols(rows.x_axis, rows.y_axis, near, rows.w_axis).transpose()
    }
}

impl Camera for ECamera {
    fn update(&mut self, ctx: &mut EngineContext) {
        if !self.enabled {
            return;
        }
        let velocity = self.speed * ctx.time.delta();
        // forward does not change an orthographic picture
        let ahead = if self.is_orthographic() { self.up() } else { self.forward() };
        for (key, direction) in [
            (KeyCode::W, ahead),
            (KeyCode::S, -ahead),
            (KeyCode::A, -self.right()),
            (KeyCode::D, self.right()),
            (KeyCode::Space, Vec3::Y),
            (KeyCode::LeftShift, Vec3::NEG_Y),
        ] {
            if ctx.input.is_key_down(key) {
                self.transform.position += direction * velocity;
            }
        }

        if self.is_orthographic() {
            return;
        }
        let rotation = &mut self.transform.rotation;
        rotation.y += ctx.mouse.delta_x() * self.sensitivity;
        rotation.x = (rotation.x + ctx.mouse.delta_y() * self.sensitivity).clamp(-89.0, 89.0);
    }

    fn position(&self) -> Vec3 {
        self.transform.position
    }

    fn view_matrix(&self) -> Mat4 {
        if let Some(view) = self.view {
            return view;
        }
        Mat4::from_rotation_x(self.transform.rotation.x.to_radians())
            * Mat4::from_rotation_y(self.transform.rotation.y.to_radians())
            * Mat4::from_translation(-self.transform.position)
    }

    fn projection_matrix(&self) -> Mat4 {
        match self.projection {
            Projection::Perspective => self.perspective(),
            Projection::Orthographic => {
                let y = self.size.max(0.001);
                let x = y * self.aspect;
                let (near, far) = self.sides();
                opengl::orthographic(-x, x, -y, y, near, far)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_orthographic_picture_keeps_the_size() {
        let mut camera = ECamera::new(2.0);
        let mut place = |projection, point: Vec3| {
            camera.projection = projection;
            (camera.projection_matrix() * camera.view_matrix()).project_point3(point)
        };
        let [near, far] = [5.0, 50.0].map(|z| Vec3::new(10.0, 5.0, -z));
        for point in [near, far] {
            let corner = place(Projection::Orthographic, point);
            assert!(corner.truncate().abs_diff_eq(glam::Vec2::ONE, 1e-5), "{corner}");
        }
        assert!(place(Projection::Perspective, far).x < place(Projection::Perspective, near).x);
    }

    #[test]
    fn a_clip_plane_cuts_what_is_before_it() {
        for projection in Projection::ALL {
            let mut camera = ECamera::new(1.5);
            camera.projection = projection;
            camera.look_from(Mat4::from_translation(Vec3::new(0.0, 0.0, 10.0)));
            assert_eq!(camera.front(), Vec3::NEG_Z);
            // a slanted plane through the middle of the world, it keeps the far side
            let normal = Vec3::new(0.3, 0.0, -1.0).normalize();
            camera.clip = Some(normal.extend(0.0));
            let matrix = camera.clipped_projection() * camera.view_matrix();
            let plain = camera.projection_matrix() * camera.view_matrix();
            for point in [Vec3::ZERO, Vec3::X, Vec3::new(-2.0, 1.0, -3.0), Vec3::Z * 2.0] {
                let clip = matrix * point.extend(1.0);
                let side = normal.dot(point);
                assert!((clip.z / clip.w + 1.0) * side >= -1e-4, "{projection:?} {point}");
                assert!(side > -1e-4 || clip.z < -clip.w);
                let same = plain.project_point3(point).truncate();
                assert!((clip.truncate() / clip.w).truncate().abs_diff_eq(same, 1e-4));
            }
        }
    }
}
