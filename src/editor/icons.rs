use glam::Vec2;
use imgui::{ImColor32, Ui, sys};

use super::style::{self, IconColors};
use VOID::assets::AssetKind;
use VOID::imgui::Color;

/// The title of a panel. The part after ### is its id, which `imgui.ini` remembers.
pub(super) fn title(symbol: &str, name: &str) -> String {
    format!("{symbol}  {name}###{name}")
}

/// All have the same thin lines, so they are sharp in every size and fit the symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Icon {
    Folder,
    Texture,
    Model,
    Prefab,
    Scene,
    /// An object without a mesh.
    Empty,
    Cube,
    Camera,
    Light,
    Lamp,
    ReflectionProbe,
    Sound,
    Particles,
    Effect,
    /// The time of one part of an effect.
    EffectPart,
    Transform,
    Mesh,
    Render,
    Material,
    Collider,
    Rigidbody,
    Collider2D,
    Rigidbody2D,
    Script,
    Shader,
    /// An element on the screen.
    Rect,
    UiLayout,
    UiText,
    UiButton,
}

impl From<AssetKind> for Icon {
    fn from(kind: AssetKind) -> Self {
        match kind {
            AssetKind::Texture => Self::Texture,
            AssetKind::Sound => Self::Sound,
            AssetKind::Model => Self::Model,
            AssetKind::Scene => Self::Scene,
            AssetKind::Prefab => Self::Prefab,
            AssetKind::Shader => Self::Shader,
            AssetKind::Script | AssetKind::LuaScript | AssetKind::CSharpScript => Self::Script,
        }
    }
}

/// How solid the color inside of the lines is.
const SOFT: f32 = 0.16;

/// Draws around `center`. The positions go from -0.5 to 0.5.
struct Pen {
    draw_list: *mut sys::ImDrawList,
    center: Vec2,
    size: f32,
    alpha: f32,
}

impl Pen {
    fn at(&self, (x, y): (f32, f32)) -> sys::ImVec2 {
        let place = self.center + Vec2::new(x, y) * self.size;
        sys::ImVec2::new(place.x, place.y)
    }

    fn color(&self, color: Color, alpha: f32) -> u32 {
        let [r, g, b, a] = color.array();
        ImColor32::from([r, g, b, a * self.alpha * alpha]).to_bits()
    }

    /// The same in all icons.
    fn thickness(&self) -> f32 {
        (self.size * 0.05 + style::px(10.0) * 0.06).max(1.0)
    }

    fn line(&self, points: &[(f32, f32)], color: Color) {
        self.stroke(points, color, 0);
    }

    fn stroke(&self, points: &[(f32, f32)], color: Color, flags: u32) {
        let points: Vec<_> = points.iter().map(|point| self.at(*point)).collect();
        let (count, color) = (points.len() as i32, self.color(color, 1.0));
        let thickness = self.thickness();
        unsafe {
            sys::ImDrawList_AddPolyline(
                self.draw_list,
                points.as_ptr(),
                count,
                color,
                flags as i32,
                thickness,
            );
        }
    }

    /// A closed line around a soft color. Without inner corners.
    fn shape(&self, points: &[(f32, f32)], color: Color) {
        self.fill(points, color, SOFT);
        self.stroke(points, color, sys::ImDrawFlags_Closed);
    }

    fn fill(&self, points: &[(f32, f32)], color: Color, alpha: f32) {
        let points: Vec<_> = points.iter().map(|point| self.at(*point)).collect();
        let (count, color) = (points.len() as i32, self.color(color, alpha));
        unsafe {
            sys::ImDrawList_AddConvexPolyFilled(self.draw_list, points.as_ptr(), count, color);
        }
    }

    fn rect(&self, from: (f32, f32), to: (f32, f32), color: Color) {
        let (from, to, rounding) = (self.at(from), self.at(to), self.size * 0.08);
        let (soft, line) = (self.color(color, SOFT), self.color(color, 1.0));
        unsafe {
            sys::ImDrawList_AddRectFilled(self.draw_list, from, to, soft, rounding, 0);
            sys::ImDrawList_AddRect(self.draw_list, from, to, line, rounding, 0, self.thickness());
        }
    }

    fn circle(&self, center: (f32, f32), radius: f32, color: Color) {
        let (center, radius) = (self.at(center), radius * self.size);
        let (soft, line) = (self.color(color, SOFT), self.color(color, 1.0));
        unsafe {
            sys::ImDrawList_AddCircleFilled(self.draw_list, center, radius, soft, 0);
            sys::ImDrawList_AddCircle(self.draw_list, center, radius, line, 0, self.thickness());
        }
    }

    fn dot(&self, center: (f32, f32), radius: f32, color: Color) {
        let (center, color) = (self.at(center), self.color(color, 1.0));
        let radius = radius * self.size;
        unsafe { sys::ImDrawList_AddCircleFilled(self.draw_list, center, radius, color, 0) };
    }

    fn cube(&self, color: Color, filled: bool) {
        let corners =
            [(0.0, -0.44), (0.39, -0.22), (0.39, 0.22), (0.0, 0.44), (-0.39, 0.22), (-0.39, -0.22)];
        if filled {
            self.fill(&corners, color, SOFT * 2.0);
        }
        self.stroke(&corners, color, sys::ImDrawFlags_Closed);
        self.line(&[(-0.39, -0.22), (0.0, 0.0), (0.39, -0.22)], color);
        self.line(&[(0.0, 0.0), (0.0, 0.44)], color);
    }

    fn arrow(&self, (x, y): (f32, f32), color: Color) {
        self.line(&[(0.0, 0.0), (x, y)], color);
        let end = |side: f32| (x * 0.62 - y * 0.32 * side, y * 0.62 + x * 0.32 * side);
        self.line(&[end(1.0), (x, y), end(-1.0)], color);
    }

    /// A sheet of paper with a folded corner.
    fn page(&self, color: Color) {
        let corners = [(-0.34, -0.44), (0.12, -0.44), (0.34, -0.22), (0.34, 0.44), (-0.34, 0.44)];
        self.shape(&corners, color);
        self.line(&[(0.12, -0.44), (0.12, -0.22), (0.34, -0.22)], color);
    }

    /// A block on the ground under the sun.
    fn landscape(&self) {
        let IconColors { blue, green, yellow, .. } = style::get().icons;
        self.dot((0.31, -0.3), 0.11, yellow);
        self.shape(&[(-0.47, 0.17), (0.0, -0.07), (0.47, 0.17), (0.0, 0.42)], green);

        let [top, right, bottom, left] = [(0.0, -0.4), (0.24, -0.27), (0.0, -0.14), (-0.24, -0.27)];
        let down = |(x, y): (f32, f32)| (x, y + 0.34);
        // the ground does not shine through
        let back = style::get().colors.panel;
        self.fill(&[top, right, down(right), down(bottom), down(left), left], back, 1.0);
        self.fill(&[top, right, bottom, left], blue, 1.0);
        self.fill(&[left, bottom, down(bottom), down(left)], blue, 0.7);
        self.fill(&[bottom, right, down(right), down(bottom)], blue, 0.45);
    }

    fn draw(&self, icon: Icon) {
        let IconColors { gray, blue, green, yellow, orange, red, purple } = style::get().icons;
        match icon {
            Icon::Folder => {
                let corners = [
                    (-0.44, -0.34),
                    (-0.08, -0.34),
                    (0.02, -0.22),
                    (0.44, -0.22),
                    (0.44, 0.34),
                    (-0.44, 0.34),
                ];
                self.fill(&[corners[0], corners[1], corners[2], (-0.44, -0.22)], yellow, SOFT);
                self.fill(&[(-0.44, -0.22), corners[3], corners[4], corners[5]], yellow, SOFT);
                self.stroke(&corners, yellow, sys::ImDrawFlags_Closed);
            }
            Icon::Texture => {
                self.rect((-0.44, -0.36), (0.44, 0.36), green);
                self.dot((0.2, -0.14), 0.07, green);
                self.line(&[(-0.42, 0.22), (-0.14, -0.08), (0.12, 0.2)], green);
                self.line(&[(0.02, 0.1), (0.2, -0.0), (0.42, 0.2)], green);
            }
            Icon::Model => self.cube(blue, true),
            Icon::Prefab => {
                self.cube(green, true);
                self.dot((0.0, 0.0), 0.1, green);
            }
            Icon::Cube => self.cube(gray, true),
            Icon::Empty => self.cube(gray, false),
            Icon::Scene => self.landscape(),
            Icon::Camera => {
                self.rect((-0.44, -0.24), (0.14, 0.26), gray);
                self.shape(&[(0.14, 0.0), (0.44, -0.2), (0.44, 0.22)], gray);
            }
            Icon::Light => {
                self.circle((0.0, 0.0), 0.2, yellow);
                for ray in 0..8 {
                    let direction = Vec2::from_angle(ray as f32 * std::f32::consts::FRAC_PI_4);
                    let (from, to) = (direction * 0.32, direction * 0.46);
                    self.line(&[(from.x, from.y), (to.x, to.y)], yellow);
                }
            }
            Icon::Sound => {
                // a speaker and two waves
                let speaker = [
                    (-0.42, -0.15),
                    (-0.22, -0.15),
                    (0.04, -0.36),
                    (0.04, 0.36),
                    (-0.22, 0.15),
                    (-0.42, 0.15),
                ];
                self.fill(&[speaker[0], speaker[1], speaker[4], speaker[5]], purple, SOFT);
                self.fill(&[speaker[1], speaker[2], speaker[3], speaker[4]], purple, SOFT);
                self.stroke(&speaker, purple, sys::ImDrawFlags_Closed);
                for radius in [0.18, 0.36] {
                    let wave: Vec<_> = (-4..=4)
                        .map(|step| {
                            let turn = (step as f32 * 12.0).to_radians();
                            (turn.cos() * radius + 0.06, turn.sin() * radius)
                        })
                        .collect();
                    self.line(&wave, purple);
                }
            }
            Icon::Lamp => {
                // a bulb and its screw
                let bulb: Vec<_> = (0..=14)
                    .map(|step| {
                        let turn = (140.0 + 260.0 / 14.0 * step as f32).to_radians();
                        (turn.cos() * 0.3, turn.sin() * 0.3 - 0.13)
                    })
                    .chain([(0.13, 0.24), (-0.13, 0.24)])
                    .collect();
                self.shape(&bulb, yellow);
                self.line(&[(-0.12, 0.36), (0.12, 0.36)], gray);
                self.line(&[(-0.05, 0.46), (0.05, 0.46)], gray);
            }
            Icon::ReflectionProbe => {
                // a mirror ball
                self.circle((0.0, 0.0), 0.42, blue);
                self.line(&[(-0.24, -0.02), (-0.16, -0.18), (-0.02, -0.25)], blue);
                self.dot((0.16, 0.16), 0.07, blue);
            }
            Icon::Particles => {
                // sparks that fly up from one place
                for (x, y, radius) in [
                    (0.0, 0.34, 0.11),
                    (-0.16, 0.08, 0.085),
                    (0.19, 0.02, 0.085),
                    (-0.02, -0.16, 0.07),
                    (-0.33, -0.2, 0.055),
                    (0.36, -0.24, 0.055),
                    (0.1, -0.4, 0.045),
                ] {
                    self.dot((x, y), radius, if y > 0.0 { yellow } else { orange });
                }
            }
            Icon::Effect => {
                // a burst
                let star: Vec<_> = (0..16)
                    .map(|step| {
                        let (sin, cos) = (step as f32 * std::f32::consts::PI / 8.0).sin_cos();
                        let radius = if step % 2 == 0 { 0.45 } else { 0.22 };
                        (cos * radius, sin * radius)
                    })
                    .collect();
                self.shape(&star, orange);
                self.dot((0.0, 0.0), 0.09, yellow);
            }
            Icon::EffectPart => {
                // bars at different times
                for (y, from, to) in [(-0.28, -0.42, 0.05), (0.0, -0.18, 0.28), (0.28, 0.08, 0.42)]
                {
                    let bar = [(from, y - 0.09), (to, y - 0.09), (to, y + 0.09), (from, y + 0.09)];
                    self.shape(&bar, orange);
                }
            }
            Icon::Transform => {
                self.arrow((0.0, -0.44), green);
                self.arrow((0.4, 0.24), red);
                self.arrow((-0.4, 0.24), blue);
            }
            Icon::Mesh => {
                let low = [(-0.4, 0.34), (0.4, 0.34)];
                self.shape(&[(0.0, -0.4), low[1], low[0]], blue);
                self.line(&[(0.0, -0.4), (0.0, 0.34)], blue);
                self.line(&[(-0.2, -0.03), (0.0, 0.34), (0.2, -0.03)], blue);
            }
            Icon::Render => {
                self.rect((-0.44, -0.36), (0.44, 0.22), gray);
                self.line(&[(-0.2, 0.4), (0.2, 0.4)], gray);
                self.line(&[(0.0, 0.22), (0.0, 0.4)], gray);
                self.dot((0.0, -0.07), 0.1, orange);
            }
            Icon::Material => {
                self.circle((0.0, 0.0), 0.42, purple);
                self.line(&[(-0.24, -0.04), (-0.18, -0.18), (-0.04, -0.24)], purple);
            }
            Icon::Collider => self.cube(green, false),
            Icon::Rigidbody => {
                self.circle((0.0, 0.17), 0.25, orange);
                for (x, end) in [(-0.27, -0.12), (0.0, -0.22), (0.27, -0.12)] {
                    self.line(&[(x, -0.44), (x, end)], orange);
                }
            }
            Icon::Collider2D => self.rect((-0.34, -0.34), (0.34, 0.34), green),
            Icon::Rigidbody2D => {
                self.rect((-0.24, -0.06), (0.24, 0.42), orange);
                for (x, end) in [(-0.27, -0.16), (0.0, -0.16), (0.27, -0.16)] {
                    self.line(&[(x, -0.44), (x, end)], orange);
                }
            }
            Icon::Shader => {
                self.page(purple);
                self.circle((0.0, 0.12), 0.14, purple);
            }
            Icon::Rect => {
                self.rect((-0.36, -0.36), (0.36, 0.36), gray);
                for corner in [(-0.36, -0.36), (0.36, -0.36), (0.36, 0.36), (-0.36, 0.36)] {
                    self.dot(corner, 0.11, blue);
                }
            }
            Icon::UiLayout => {
                self.rect((-0.42, -0.42), (0.42, 0.42), gray);
                for y in [-0.2, 0.0, 0.2] {
                    self.line(&[(-0.22, y), (0.22, y)], blue);
                }
            }
            Icon::UiText => {
                self.line(&[(-0.34, -0.22), (-0.34, -0.38), (0.34, -0.38), (0.34, -0.22)], gray);
                self.line(&[(0.0, -0.38), (0.0, 0.4)], gray);
                self.line(&[(-0.12, 0.4), (0.12, 0.4)], gray);
            }
            Icon::UiButton => {
                self.rect((-0.46, -0.28), (0.46, 0.16), blue);
                self.fill(&[(0.04, -0.04), (0.36, 0.26), (0.04, 0.42)], gray, 1.0);
            }
            Icon::Script => {
                self.page(green);
                self.line(&[(-0.08, -0.06), (-0.2, 0.1), (-0.08, 0.26)], green);
                self.line(&[(0.08, -0.06), (0.2, 0.1), (0.08, 0.26)], green);
            }
        }
    }
}

pub(super) fn draw(ui: &Ui, icon: Icon, center: Vec2, size: f32, alpha: f32) {
    // the lines of a hidden icon would only cost time
    let (from, to) = ((center - size).to_array(), (center + size).to_array());
    if alpha > 0.0 && ui.is_rect_visible(from, to) {
        let draw_list = unsafe { sys::igGetWindowDrawList() };
        Pen { draw_list, center, size, alpha }.draw(icon);
    }
}

/// The space that an icon takes in front of a text.
pub(super) fn space() -> f32 {
    style::px(style::get().panels.icon + 6.0)
}

/// Spaces for an icon in front of a label.
pub(super) fn label_space(ui: &Ui) -> String {
    " ".repeat((space() / ui.calc_text_size(" ")[0]).ceil() as usize)
}

/// The label of a line with an icon. `id` keeps its state when the text changes.
pub(super) fn label(ui: &Ui, name: &str, id: &str) -> String {
    format!("{}{name}###{id}", label_space(ui))
}

/// In front of the last item, whose text starts at `x` and was made by `label`.
pub(super) fn draw_at(ui: &Ui, icon: Icon, x: f32, alpha: f32) {
    let (top, bottom) = (ui.item_rect_min()[1], ui.item_rect_max()[1]);
    draw_between(ui, icon, x, top, bottom, alpha);
}

/// In the middle of a line from `top` to `bottom`.
pub(super) fn draw_between(ui: &Ui, icon: Icon, x: f32, top: f32, bottom: f32, alpha: f32) {
    let size = style::px(style::get().panels.icon);
    let center = Vec2::new(x + size / 2.0, (top + bottom) / 2.0).floor() + 0.5;
    draw(ui, icon, center, size, alpha);
}
