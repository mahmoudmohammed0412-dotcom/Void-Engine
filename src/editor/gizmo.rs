use glam::{Mat4, Vec2, Vec3};
use imgui::{MouseButton, Ui};

use super::style::{self, px};

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
/// The box in the middle, which scales all axes.
const CENTER: usize = 3;
const RING_PARTS: usize = 64;

// the steps while Ctrl is held
const MOVE_STEP: f32 = 0.25;
const TURN_STEP: f32 = 15.0;
const SCALE_STEP: f32 = 0.1;

/// The length of an arrow, in pixels.
fn length() -> f32 {
    px(90.0)
}

fn grab_distance() -> f32 {
    px(9.0)
}

/// Yellow under the mouse.
fn color_of(index: usize, pointed: Option<usize>) -> [f32; 4] {
    let colors = style::get().scene;
    let normal = [colors.x, colors.y, colors.z, colors.center][index];
    if pointed == Some(index) { colors.grabbed.array() } else { normal.array() }
}

/// The picture of the scene on the screen.
#[derive(Clone, Copy)]
pub(super) struct View {
    /// projection * view
    pub matrix: Mat4,
    pub corner: Vec2,
    pub size: Vec2,
}

impl View {
    /// None when the point is behind the camera.
    pub fn to_screen(self, point: Vec3) -> Option<Vec2> {
        let clip = self.matrix * point.extend(1.0);
        if clip.w <= 0.01 {
            return None;
        }
        let point = Vec2::new(clip.x, -clip.y) / clip.w * 0.5 + 0.5;
        Some(self.corner + point * self.size)
    }

    /// Where the ray of a pixel starts and ends.
    pub fn ray(self, pixel: Vec2) -> [Vec3; 2] {
        let point = (pixel - self.corner) / self.size;
        let point = Vec2::new(point.x * 2.0 - 1.0, 1.0 - point.y * 2.0);
        let to_world = self.matrix.inverse();
        [-1.0, 1.0].map(|depth| to_world.project_point3(point.extend(depth)))
    }

    /// The size of one pixel at this point, in the world.
    fn pixel_size(self, point: Vec3) -> f32 {
        let distance = (self.matrix * point.extend(1.0)).w;
        // the second row has the zoom of the projection, the view only turns it
        let zoom = self.matrix.row(1).truncate().length();
        2.0 * distance / (zoom * self.size.y)
    }
}

/// What a drag in the scene changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tool {
    #[default]
    Move,
    Rotate,
    Scale,
}

/// Where the handles are, and which way they point.
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub position: Vec3,
    /// Its own x, y and z in the world. None hides the handle.
    pub axes: [Option<Vec3>; 3],
}

/// Counted from the start of the drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Change {
    /// The new position in the world.
    Move(Vec3),
    /// Radians around one of its own axes.
    Rotate(usize, f32),
    /// The old scale times this.
    Scale(Vec3),
}

struct Drag {
    tool: Tool,
    handle: usize,
    /// Where the arrow was grabbed, along the axis.
    grabbed: f32,
    start: Vec3,
    axis: Vec3,
    /// The length of a handle, in the world.
    length: f32,
    mouse: Vec2,
    /// Where the mouse goes to turn a ring forward.
    turn: Vec2,
}

/// The arrows, rings or boxes on the selection.
#[derive(Default)]
pub(super) struct Gizmo {
    drag: Option<Drag>,
}

fn snap(value: f32, step: f32, enabled: bool) -> f32 {
    if enabled { (value / step).round() * step } else { value }
}

/// The half of the ring that is in front, as pairs of points: in the world and on the screen.
fn ring(view: View, origin: Vec3, axis: Vec3, radius: f32) -> Vec<Option<(Vec3, Vec2)>> {
    let to_camera = view.to_screen(origin).map_or(Vec3::Z, |center| {
        let [near, far] = view.ray(center);
        (near - far).normalize_or_zero()
    });
    let (side, other) = axis.any_orthonormal_pair();
    (0..=RING_PARTS)
        .map(|part| {
            let angle = part as f32 / RING_PARTS as f32 * std::f32::consts::TAU;
            let out = side * angle.cos() + other * angle.sin();
            // a ring that faces the camera is whole
            if out.dot(to_camera) < -0.1 {
                return None;
            }
            let point = origin + out * radius;
            Some((point, view.to_screen(point)?))
        })
        .collect()
}

/// Where a point of a ring goes on the screen when the ring turns forward.
fn turn_direction(view: View, origin: Vec3, axis: Vec3, point: Vec3) -> Vec2 {
    let next = point + axis.cross(point - origin) * 0.01;
    match (view.to_screen(point), view.to_screen(next)) {
        (Some(from), Some(to)) => (to - from).normalize_or(Vec2::X),
        _ => Vec2::X,
    }
}

/// The place on the axis that is nearest to the ray. None when they are parallel.
fn nearest_on_axis(origin: Vec3, axis: Vec3, [start, end]: [Vec3; 2]) -> Option<f32> {
    let ray = (end - start).normalize_or_zero();
    let offset = origin - start;
    let along = axis.dot(ray);
    let parallel = 1.0 - along * along;
    (parallel > 1e-4).then(|| (along * ray.dot(offset) - axis.dot(offset)) / parallel)
}

fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let line = b - a;
    let part = (point - a).dot(line) / line.length_squared().max(1e-6);
    point.distance(a + line * part.clamp(0.0, 1.0))
}

impl Gizmo {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Draws the handles. Returns true when the mouse is on one, so a click is not for the
    /// scene, and what changed while one is dragged. `snapping` moves in steps.
    pub fn update(
        &mut self,
        ui: &Ui,
        view: View,
        tool: Tool,
        target: Target,
        hovered: bool,
        snapping: bool,
    ) -> (bool, Option<Change>) {
        let mouse = Vec2::from(ui.io().mouse_pos);
        if !ui.is_mouse_down(MouseButton::Left) {
            self.drag = None;
        }
        // the tool can change while the button is held
        let tool = self.drag.as_ref().map_or(tool, |drag| drag.tool);
        let change = self.drag.as_ref().and_then(|drag| drag.change(view, mouse, snapping));

        let origin = match change {
            Some(Change::Move(position)) => position,
            _ => target.position,
        };
        let Some(center) = view.to_screen(origin) else { return (self.is_dragging(), change) };
        let length = length() * view.pixel_size(origin);
        let axes = match tool {
            Tool::Move => AXES.map(Some),
            _ => target.axes,
        };

        let dragged = self.drag.as_ref().map(|drag| drag.handle);
        let free = hovered && dragged.is_none();
        let (pointed, turn) = if tool == Tool::Rotate {
            let (nearest, turn) = draw_rings(ui, view, origin, axes, length, dragged, free);
            (dragged.or(nearest), turn)
        } else {
            let factor = match change {
                Some(Change::Scale(factor)) => factor,
                _ => Vec3::ONE,
            };
            let tips: [Option<Vec2>; 3] = std::array::from_fn(|index| {
                view.to_screen(origin + axes[index]? * length * factor[index])
            });
            let nearest = free.then(|| nearest_handle(tool, center, tips, mouse)).flatten();
            let pointed = dragged.or(nearest);
            draw_handles(ui, tool, center, tips, pointed);
            (pointed, Vec2::X)
        };

        if let Some(handle) = pointed
            && free
            && ui.is_mouse_clicked(MouseButton::Left)
        {
            let axis = axes.get(handle).copied().flatten().unwrap_or(Vec3::X);
            let grabbed = nearest_on_axis(origin, axis, view.ray(mouse));
            if let Some(grabbed) = grabbed.or((tool != Tool::Move).then_some(0.0)) {
                let start = target.position;
                self.drag = Some(Drag { tool, handle, grabbed, start, axis, length, mouse, turn });
            }
        }
        if let Some(text) = change.and_then(change_text) {
            let place = (mouse + Vec2::new(18.0, -8.0)).to_array();
            ui.get_window_draw_list().add_text(place, style::get().scene.grabbed.array(), text);
        }
        (pointed.is_some(), change)
    }
}

impl Drag {
    fn change(&self, view: View, mouse: Vec2, snapping: bool) -> Option<Change> {
        let along = || nearest_on_axis(self.start, self.axis, view.ray(mouse));
        match self.tool {
            Tool::Move => {
                let distance = snap(along()? - self.grabbed, MOVE_STEP, snapping);
                Some(Change::Move(self.start + self.axis * distance))
            }
            Tool::Rotate => {
                // a ring turns one radian when the mouse moves as far as its radius
                let angle = (mouse - self.mouse).dot(self.turn) / length();
                Some(Change::Rotate(self.handle, snap(angle, TURN_STEP.to_radians(), snapping)))
            }
            Tool::Scale => {
                let grown = if self.handle == CENTER {
                    let moved = mouse - self.mouse;
                    (moved.x - moved.y) / length()
                } else {
                    (along()? - self.grabbed) / self.length
                };
                // never flat or inside out
                let factor = snap(1.0 + grown, SCALE_STEP, snapping).max(0.01);
                let mut factors = Vec3::splat(factor);
                if self.handle != CENTER {
                    factors = Vec3::ONE;
                    factors[self.handle] = factor;
                }
                Some(Change::Scale(factors))
            }
        }
    }
}

fn change_text(change: Change) -> Option<String> {
    match change {
        Change::Move(_) => None,
        Change::Rotate(_, angle) => Some(format!("{:.1}\u{b0}", angle.to_degrees())),
        Change::Scale(factor) => {
            let factor = factor.to_array().into_iter().find(|factor| *factor != 1.0);
            Some(format!("x {:.2}", factor.unwrap_or(1.0)))
        }
    }
}

/// The arrow or box under the mouse.
fn nearest_handle(tool: Tool, center: Vec2, tips: [Option<Vec2>; 3], mouse: Vec2) -> Option<usize> {
    if tool == Tool::Scale && mouse.distance(center) < grab_distance() {
        return Some(CENTER);
    }
    (0..3)
        .filter_map(|index| {
            // one that points at the camera can not be dragged
            let tip = tips[index].filter(|tip| tip.distance(center) > 12.0)?;
            let distance = distance_to_segment(mouse, center, tip);
            (distance < grab_distance()).then_some((index, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

fn draw_handles(
    ui: &Ui,
    tool: Tool,
    center: Vec2,
    tips: [Option<Vec2>; 3],
    pointed: Option<usize>,
) {
    let draw_list = ui.get_window_draw_list();
    let square = |place: Vec2, color: [f32; 4]| {
        let (from, to) = ((place - px(6.0)).to_array(), (place + px(6.0)).to_array());
        draw_list.add_rect(from, to, color).filled(true).rounding(px(2.0)).build();
    };
    for (index, tip) in tips.into_iter().enumerate() {
        let Some(tip) = tip else { continue };
        let color = color_of(index, pointed);
        draw_list.add_line(center.to_array(), tip.to_array(), color).thickness(px(3.0)).build();
        if tool == Tool::Scale {
            square(tip, color);
            continue;
        }
        let direction = (tip - center).normalize_or_zero();
        let side = direction.perp() * 6.0;
        draw_list
            .add_triangle(
                (tip + direction * 14.0).to_array(),
                (tip + side).to_array(),
                (tip - side).to_array(),
                color,
            )
            .filled(true)
            .build();
    }
    if tool == Tool::Scale {
        square(center, color_of(CENTER, pointed));
    }
}

/// Returns the ring under the mouse when `free`, and where the mouse must go to turn it.
fn draw_rings(
    ui: &Ui,
    view: View,
    origin: Vec3,
    axes: [Option<Vec3>; 3],
    radius: f32,
    dragged: Option<usize>,
    free: bool,
) -> (Option<usize>, Vec2) {
    let mouse = Vec2::from(ui.io().mouse_pos);
    let rings = axes.map(|axis| axis.map(|axis| (axis, ring(view, origin, axis, radius))));

    let mut nearest: Option<(f32, usize, Vec2)> = None;
    for (index, ring) in rings.iter().enumerate().filter(|_| free) {
        let Some((axis, points)) = ring else { continue };
        for pair in points.windows(2) {
            let [Some((point, from)), Some((_, to))] = pair else { continue };
            let distance = distance_to_segment(mouse, *from, *to);
            if distance < grab_distance() && nearest.is_none_or(|(best, ..)| distance < best) {
                nearest = Some((distance, index, turn_direction(view, origin, *axis, *point)));
            }
        }
    }

    let pointed = dragged.or(nearest.map(|(_, index, _)| index));
    let draw_list = ui.get_window_draw_list();
    for (index, ring) in rings.iter().enumerate() {
        let Some((_, points)) = ring else { continue };
        let color = color_of(index, pointed);
        for pair in points.windows(2) {
            let [Some((_, from)), Some((_, to))] = pair else { continue };
            draw_list.add_line(from.to_array(), to.to_array(), color).thickness(px(3.0)).build();
        }
    }
    nearest.map_or((None, Vec2::X), |(_, index, turn)| (Some(index), turn))
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::proj::opengl;

    use super::*;

    fn view() -> View {
        let projection = opengl::perspective(1.0, 1.5, 0.1, 100.0);
        let matrix = projection * Mat4::from_translation(Vec3::new(0.0, 0.0, -5.0));
        View { matrix, corner: Vec2::new(10.0, 20.0), size: Vec2::new(600.0, 400.0) }
    }

    #[test]
    fn a_point_under_the_mouse_stays_under_it() {
        let view = view();
        let point = Vec3::new(0.7, 0.0, 0.0);
        let pixel = view.to_screen(point).unwrap();
        let place = nearest_on_axis(Vec3::ZERO, Vec3::X, view.ray(pixel)).unwrap();
        assert!((place - 0.7).abs() < 1e-3);
        assert!(view.to_screen(Vec3::new(0.0, 0.0, 6.0)).is_none());
    }

    #[test]
    fn arrows_keep_their_size_on_the_screen() {
        let view = view();
        for depth in [2.0, -20.0] {
            let point = Vec3::new(0.0, 0.0, depth);
            let tip = point + Vec3::Y * length() * view.pixel_size(point);
            let size = view.to_screen(point).unwrap().distance(view.to_screen(tip).unwrap());
            assert!((size - length()).abs() < 0.1);
        }
    }

    fn drag(tool: Tool, handle: usize, axis: Vec3, turn: Vec2) -> Drag {
        let mouse = view().to_screen(Vec3::ZERO).unwrap();
        Drag { tool, handle, grabbed: 0.0, start: Vec3::ZERO, axis, length: 1.0, mouse, turn }
    }

    #[test]
    fn a_ring_follows_the_mouse() {
        // z points at the camera, and the right side goes up when it turns forward
        let turn = turn_direction(view(), Vec3::ZERO, Vec3::Z, Vec3::X);
        assert!(turn.abs_diff_eq(Vec2::NEG_Y, 1e-2), "{turn}");
        let drag = drag(Tool::Rotate, 2, Vec3::Z, turn);
        let mouse = drag.mouse + Vec2::new(5.0, -length());
        let Some(Change::Rotate(2, angle)) = drag.change(view(), mouse, false) else { panic!() };
        assert!((angle - 1.0).abs() < 0.02);
        let Some(Change::Rotate(_, angle)) = drag.change(view(), mouse, true) else { panic!() };
        assert!((angle.to_degrees() - 60.0).abs() < 1e-3);
    }

    #[test]
    fn only_the_front_of_a_ring_is_shown() {
        let shown = |axis| ring(view(), Vec3::ZERO, axis, 0.5).into_iter().flatten().count();
        assert_eq!(shown(Vec3::Z), RING_PARTS + 1);
        assert!((RING_PARTS / 2..RING_PARTS * 2 / 3).contains(&shown(Vec3::Y)));
    }

    #[test]
    fn a_box_scales_its_axis_and_the_middle_scales_all() {
        let view = view();
        let axis = drag(Tool::Scale, 0, Vec3::X, Vec2::X);
        let mouse = view.to_screen(Vec3::X * 0.5).unwrap();
        let Some(Change::Scale(factor)) = axis.change(view, mouse, false) else { panic!() };
        assert!(factor.abs_diff_eq(Vec3::new(1.5, 1.0, 1.0), 1e-3));

        let all = drag(Tool::Scale, CENTER, Vec3::X, Vec2::X);
        let mouse = all.mouse + Vec2::new(length(), 0.0);
        assert_eq!(all.change(view, mouse, false), Some(Change::Scale(Vec3::splat(2.0))));
        // it stops before it is flat
        let mouse = all.mouse - Vec2::new(length() * 5.0, 0.0);
        assert_eq!(all.change(view, mouse, false), Some(Change::Scale(Vec3::splat(0.01))));
    }
}
