use glam::camera::rh::proj::opengl;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3};

use super::Camera;
use crate::EngineContext;
use crate::core::KeyCode;

/// Flies where it looks. Used by the block games.
pub struct FPSCamera {
    position: Vec3,
    front: Vec3,
    up: Vec3,
    right: Vec3,
    yaw: f32,
    pitch: f32,
    fov: f32,
    aspect: f32,
    near: f32,
    far: f32,
    pub move_speed: f32,
    pub sensitivity: f32,
}

impl FPSCamera {
    /// Locks the mouse, press M to free it.
    pub fn new(ctx: &mut EngineContext, position: Vec3, speed: f32) -> Self {
        ctx.mouse.hide_cursor();
        let mut camera = Self {
            position,
            front: Vec3::NEG_Z,
            up: Vec3::Y,
            right: Vec3::X,
            yaw: -90.0,
            pitch: 0.0,
            fov: 45.0,
            aspect: ctx.aspect_ratio(),
            near: 0.1,
            far: 100.0,
            move_speed: speed,
            sensitivity: 0.1,
        };
        camera.update_vectors();
        camera
    }

    /// The aspect ratio always follows the window.
    pub fn set_perspective(&mut self, fov: f32, near: f32, far: f32) {
        self.fov = fov;
        self.near = near;
        self.far = far;
    }

    pub fn front(&self) -> Vec3 {
        self.front
    }

    fn process_keyboard(&mut self, ctx: &EngineContext) {
        let velocity = self.move_speed * ctx.time.delta();
        for (key, direction) in [
            (KeyCode::W, self.front),
            (KeyCode::S, -self.front),
            (KeyCode::A, -self.right),
            (KeyCode::D, self.right),
            (KeyCode::Space, self.up),
            (KeyCode::LeftControl, -self.up),
        ] {
            if ctx.input.is_key_down(key) {
                self.position += direction * velocity;
            }
        }
    }

    pub fn process_mouse(&mut self, delta_x: f32, delta_y: f32) {
        self.yaw += delta_x * self.sensitivity;
        self.pitch = (self.pitch - delta_y * self.sensitivity).clamp(-89.0, 89.0);
        self.update_vectors();
    }

    fn update_vectors(&mut self) {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        self.front = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
        self.right = self.front.cross(Vec3::Y).normalize();
        self.up = self.right.cross(self.front).normalize();
    }
}

impl Camera for FPSCamera {
    fn update(&mut self, ctx: &mut EngineContext) {
        self.aspect = ctx.aspect_ratio();
        if ctx.input.is_key_pressed(KeyCode::M) {
            ctx.mouse.toggle_cursor();
        }
        if ctx.mouse.is_cursor_visible() {
            return;
        }
        self.process_keyboard(ctx);
        self.process_mouse(ctx.mouse.delta_x(), ctx.mouse.delta_y());
    }

    fn position(&self) -> Vec3 {
        self.position
    }

    fn view_matrix(&self) -> Mat4 {
        look_to_mat4(self.position, self.front, self.up)
    }

    fn projection_matrix(&self) -> Mat4 {
        opengl::perspective(self.fov.to_radians(), self.aspect, self.near, self.far)
    }
}
