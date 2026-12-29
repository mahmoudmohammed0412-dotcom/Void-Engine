use glam::{Vec2, Vec3};
use imgui::{MouseButton, Ui};

use VOID::EngineContext;
use VOID::camera::{ECamera, Projection};
use VOID::core::KeyCode;
use VOID::scene_file::SceneView;

const DEFAULT_DISTANCE: f32 = 6.0;
/// Closer than this, zooming moves the pivot forward, so it never gets stuck.
const MIN_DISTANCE: f32 = 1.0;
const FAST: f32 = 3.0;
/// In the 2D view the camera is here, in front of everything.
const FLAT_Z: f32 = 500.0;
const FLAT_DISTANCES: [f32; 2] = [0.05, 5000.0];

/// What the held mouse button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Right button.
    Fly,
    /// Middle button. In 2D also the right button, or Alt and the left button.
    Pan(MouseButton),
    /// Alt and left button.
    Orbit,
    /// Alt and right button.
    Zoom,
}

impl Mode {
    fn button(self) -> MouseButton {
        match self {
            Self::Fly | Self::Zoom => MouseButton::Right,
            Self::Pan(button) => button,
            Self::Orbit => MouseButton::Left,
        }
    }
}

/// The camera of the Scene tab, with the controls of Unity. The game never sees it.
pub(super) struct SceneCamera {
    pub view: ECamera,
    /// To the point that the camera turns around.
    distance: f32,
    flat: bool,
    /// The rotation to go back to after 2D.
    rotation_3d: Vec3,
    mode: Option<Mode>,
}

pub(super) fn is_alt_down(engine: &EngineContext) -> bool {
    engine.input.is_key_down(KeyCode::LeftAlt) || engine.input.is_key_down(KeyCode::RightAlt)
}

impl SceneCamera {
    /// Behind the game camera, so both the scene and the game camera are in the picture.
    pub fn behind(camera: &ECamera) -> Self {
        let mut view = ECamera::new(1.0);
        view.sensitivity = 0.15;
        view.transform.rotation = camera.transform.rotation;
        view.transform.position =
            camera.transform.position - camera.front() * 4.0 + camera.right() * 2.0 + Vec3::Y;
        let mut scene_camera = Self {
            view,
            distance: DEFAULT_DISTANCE,
            flat: false,
            rotation_3d: Vec3::ZERO,
            mode: None,
        };
        if camera.is_orthographic() {
            scene_camera.set_flat(true);
            // a little more than the picture of the game
            scene_camera.distance = camera.size * 1.3 / scene_camera.half_height();
            scene_camera.focus(camera.transform.position, scene_camera.distance);
        }
        scene_camera
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    /// The 2D view looks along z, and everything keeps its size.
    pub fn set_flat(&mut self, flat: bool) {
        if self.flat == flat {
            return;
        }
        self.flat = flat;
        let transform = &mut self.view.transform;
        if flat {
            let middle = transform.position + self.view.front() * self.distance;
            let transform = &mut self.view.transform;
            self.rotation_3d = std::mem::take(&mut transform.rotation);
            transform.position = middle;
            self.view.projection = Projection::Orthographic;
        } else {
            let middle = transform.position.with_z(0.0);
            transform.rotation = self.rotation_3d;
            self.view.projection = Projection::Perspective;
            self.distance = self.distance.max(MIN_DISTANCE);
            self.view.transform.position = middle - self.view.front() * self.distance;
        }
        self.update_flat();
    }

    fn update_flat(&mut self) {
        if self.flat {
            let [least, most] = FLAT_DISTANCES;
            self.distance = self.distance.clamp(least, most);
            self.view.size = self.distance * self.half_height();
            self.view.transform.position.z = FLAT_Z;
        }
    }

    /// Half of the height that the camera sees at a distance of 1.
    fn half_height(&self) -> f32 {
        (self.view.fov().to_radians() / 2.0).tan()
    }

    pub fn scene_view(&self) -> SceneView {
        let transform = &self.view.transform;
        SceneView {
            position: transform.position,
            rotation: transform.rotation,
            distance: self.distance,
            flat: self.flat,
        }
    }

    pub fn set_scene_view(&mut self, view: SceneView) {
        self.set_flat(false);
        self.distance = view.distance.max(if view.flat { 0.0 } else { MIN_DISTANCE });
        self.view.transform.position = view.position;
        self.view.transform.rotation = view.rotation;
        if view.flat {
            self.set_flat(true);
        }
    }

    /// True while a mouse button moves the camera. The cursor is hidden then.
    pub fn is_active(&self) -> bool {
        self.mode.is_some()
    }

    pub fn is_flying(&self) -> bool {
        self.mode == Some(Mode::Fly)
    }

    /// The camera looks at the point from this distance.
    pub fn focus(&mut self, target: Vec3, distance: f32) {
        self.distance = distance.max(MIN_DISTANCE);
        self.view.transform.position = target - self.view.front() * self.distance;
        self.update_flat();
    }

    /// The size of a pixel in the world, at the pivot.
    fn pixel(&self, height: f32) -> f32 {
        2.0 * self.distance * self.half_height() / height.max(1.0)
    }

    fn turn(&mut self, x: f32, y: f32) {
        let sensitivity = self.view.sensitivity;
        let rotation = &mut self.view.transform.rotation;
        rotation.y += x * sensitivity;
        rotation.x = (rotation.x + y * sensitivity).clamp(-89.0, 89.0);
    }

    fn orbit(&mut self, x: f32, y: f32) {
        let pivot = self.view.transform.position + self.view.front() * self.distance;
        self.turn(x, y);
        self.view.transform.position = pivot - self.view.front() * self.distance;
    }

    /// The point under the mouse stays under it. `height` is the size of the panel in pixels.
    fn pan(&mut self, x: f32, y: f32, height: f32) {
        let pixel = self.pixel(height);
        let movement = self.view.up() * y - self.view.right() * x;
        self.view.transform.position += movement * pixel;
    }

    /// One step is one notch of the wheel.
    fn zoom(&mut self, steps: f32) {
        let movement = self.distance * (1.0 - 0.85f32.powf(steps));
        self.view.transform.position += self.view.front() * movement;
        self.distance = (self.distance - movement).max(MIN_DISTANCE);
    }

    /// What is under the mouse stays there. `mouse` starts in the middle of the picture.
    fn zoom_flat(&mut self, steps: f32, mouse: Vec2, height: f32) {
        let old = self.pixel(height);
        self.distance *= 0.85f32.powf(steps);
        self.update_flat();
        let moved = mouse * (old - self.pixel(height));
        self.view.transform.position += Vec3::new(moved.x, -moved.y, 0.0);
    }

    fn fly(&mut self, engine: &EngineContext) {
        let front = self.view.front();
        let right = self.view.right();
        self.go(
            engine,
            &[
                (KeyCode::W, front),
                (KeyCode::S, -front),
                (KeyCode::D, right),
                (KeyCode::A, -right),
                (KeyCode::E, Vec3::Y),
                (KeyCode::Q, Vec3::NEG_Y),
            ],
        );
    }

    fn go(&mut self, engine: &EngineContext, keys: &[(KeyCode, Vec3)]) {
        let input = &engine.input;
        let direction: Vec3 = keys
            .iter()
            .filter(|(key, _)| input.is_key_down(*key))
            .map(|(_, direction)| *direction)
            .sum();
        let shift = input.is_key_down(KeyCode::LeftShift) || input.is_key_down(KeyCode::RightShift);
        let speed = self.view.speed * if shift { FAST } else { 1.0 };
        self.view.transform.position +=
            direction.normalize_or_zero() * speed * engine.time.real_delta();
    }

    /// `hovered`, `focused` and the place are about the picture of the scene. Returns true when a button
    /// starts to move the camera.
    pub fn update(
        &mut self,
        ui: &Ui,
        engine: &mut EngineContext,
        hovered: bool,
        focused: bool,
        [corner, size]: [Vec2; 2],
    ) -> bool {
        let height = size.y;
        let from_middle = Vec2::from(ui.io().mouse_pos) - corner - size / 2.0;
        // the button is also released when the window loses the focus
        if self.mode.is_some_and(|mode| !ui.is_mouse_down(mode.button())) {
            self.mode = None;
            engine.mouse.show_cursor();
        }

        let mut started = false;
        if self.mode.is_none() && hovered {
            let alt = is_alt_down(engine);
            self.mode = if ui.is_mouse_clicked(MouseButton::Right) {
                Some(match (alt, self.flat) {
                    (true, _) => Mode::Zoom,
                    (false, true) => Mode::Pan(MouseButton::Right),
                    (false, false) => Mode::Fly,
                })
            } else if ui.is_mouse_clicked(MouseButton::Middle) {
                Some(Mode::Pan(MouseButton::Middle))
            } else if alt && ui.is_mouse_clicked(MouseButton::Left) {
                Some(if self.flat { Mode::Pan(MouseButton::Left) } else { Mode::Orbit })
            } else {
                None
            };
            started = self.mode.is_some();
            if started {
                // the mouse can move without an end
                engine.mouse.hide_cursor();
            }
        }

        let (x, y) = (engine.mouse.delta_x(), engine.mouse.delta_y());
        let wheel = ui.io().mouse_wheel;
        match self.mode {
            Some(Mode::Fly) => {
                self.turn(x, y);
                self.view.speed = (self.view.speed * 1.15f32.powf(wheel)).clamp(0.05, 500.0);
                self.fly(engine);
            }
            Some(Mode::Pan(_)) => self.pan(x, y, height),
            Some(Mode::Orbit) => self.orbit(x, y),
            Some(Mode::Zoom) if self.flat => {
                self.zoom_flat((x - y) * 0.03, Vec2::ZERO, height);
            }
            Some(Mode::Zoom) => self.zoom((x - y) * 0.03),
            None => {
                if hovered && wheel != 0.0 {
                    if self.flat {
                        self.zoom_flat(wheel, from_middle, height);
                    } else {
                        self.zoom(wheel);
                    }
                }
                if focused && !ui.is_any_item_active() {
                    let right = self.view.right();
                    // on the ground, whatever the pitch is
                    let front = if self.flat { Vec3::Y } else { Vec3::Y.cross(right) };
                    self.go(
                        engine,
                        &[
                            (KeyCode::Up, front),
                            (KeyCode::Down, -front),
                            (KeyCode::Right, right),
                            (KeyCode::Left, -right),
                        ],
                    );
                }
            }
        }
        started
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use VOID::camera::Camera;

    fn camera() -> SceneCamera {
        let mut camera = SceneCamera::behind(&ECamera::new(1.0));
        camera.set_scene_view(SceneView {
            position: Vec3::new(0.0, 0.0, 10.0),
            rotation: Vec3::ZERO,
            distance: 10.0,
            flat: false,
        });
        camera
    }

    #[test]
    fn orbiting_keeps_looking_at_the_pivot() {
        let mut camera = camera();
        camera.orbit(300.0, 200.0);
        let position = camera.view.transform.position;
        assert!((position.length() - 10.0).abs() < 1e-3);
        assert!(position.y > 1.0 && position.x < -1.0, "{position}");
        assert!((position + camera.view.front() * 10.0).length() < 1e-3);
    }

    #[test]
    fn the_wheel_goes_to_the_pivot_and_back() {
        let mut camera = camera();
        camera.zoom(2.0);
        assert!((camera.view.transform.position.z - 7.225).abs() < 1e-3);
        camera.zoom(-2.0);
        assert!(camera.view.transform.position.abs_diff_eq(Vec3::Z * 10.0, 1e-3));
        for _ in 0..100 {
            camera.zoom(1.0);
        }
        // it is not stuck in front of the pivot
        assert!(camera.view.transform.position.z < -5.0);
    }

    #[test]
    fn panning_follows_the_mouse() {
        let mut camera = camera();
        let height = 500.0;
        camera.pan(50.0, 0.0, height);
        // the point that was in the middle is now 50 pixels to the right
        let matrix = camera.view.projection_matrix() * camera.view.view_matrix();
        let pixels = matrix.project_point3(Vec3::ZERO).x * height / 2.0;
        assert!((pixels - 50.0).abs() < 0.1, "{pixels}");
        camera.pan(0.0, 20.0, height);
        assert!(camera.view.transform.position.y > 0.0);
    }

    #[test]
    fn the_2d_view_zooms_to_the_mouse_and_goes_back() {
        let mut camera = camera();
        camera.turn(0.0, 100.0);
        let old = camera.view.transform.clone();
        let middle = old.position + camera.view.front() * 10.0;
        camera.set_flat(true);
        assert!(camera.view.transform.position.truncate().abs_diff_eq(middle.truncate(), 1e-3));
        assert_eq!(camera.view.transform.rotation, Vec3::ZERO);

        let (height, mouse) = (500.0, Vec2::new(100.0, -50.0));
        let under_mouse = |camera: &SceneCamera| {
            let place = Vec2::new(mouse.x, -mouse.y) * 2.0 / height;
            let matrix = camera.view.projection_matrix() * camera.view.view_matrix();
            matrix.inverse().project_point3(place.extend(0.0)).truncate()
        };
        let before = under_mouse(&camera);
        camera.zoom_flat(5.0, mouse, height);
        assert!(under_mouse(&camera).abs_diff_eq(before, 1e-2));
        assert!(camera.view.size < 4.0);

        // it is the same after saving
        let saved = camera.scene_view();
        let mut other = SceneCamera::behind(&ECamera::new(1.0));
        other.set_scene_view(saved);
        assert_eq!(other.scene_view(), saved);
        assert!((other.view.size - camera.view.size).abs() < 1e-5);
        camera.set_flat(false);
        assert_eq!(camera.view.transform.rotation, old.rotation);
        assert!(!camera.view.is_orthographic());
    }

    #[test]
    fn focus_puts_the_target_in_front() {
        let mut camera = camera();
        camera.turn(100.0, 50.0);
        let target = Vec3::new(3.0, 4.0, 5.0);
        camera.focus(target, 8.0);
        let found = camera.view.transform.position + camera.view.front() * 8.0;
        assert!(found.abs_diff_eq(target, 1e-3));
    }
}
