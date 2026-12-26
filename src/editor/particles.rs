use std::any::TypeId;
use std::f32::consts::TAU;

use glam::{Mat4, Vec3, Vec4};
use imgui::{Drag, Ui};

use super::inspector_panel::draw_picture;
use super::style::{self, px};
use super::{EditorContext, widgets};
use VOID::ecs::EngineObject;
use VOID::imgui::symbols;
use VOID::particle::{EmitShape, LifeKey, OverLife, ParticleBlend, ParticlePreset, ParticleSystem};

/// How many colors or sizes a particle can go through.
const MAX_KEYS: usize = 8;
const GRAPH_POINTS: usize = 48;
const CIRCLE_LINES: usize = 32;
const EDGE_LINES: usize = 8;
/// Rain falls from above the middle of the view.
const RAIN_HEIGHT: f32 = 8.0;

/// The items of the Effects menu.
pub(super) fn draw_effects_menu(ui: &Ui) -> Option<ParticlePreset> {
    let _menu = ui.begin_menu("Effects")?;
    let mut picked = None;
    for preset in ParticlePreset::ALL {
        if ui.menu_item(menu_name(preset)) {
            picked = Some(preset);
        }
    }
    picked
}

fn menu_name(preset: ParticlePreset) -> &'static str {
    match preset {
        ParticlePreset::Simple => "Particle System",
        _ => preset.name(),
    }
}

/// The picked effect with the settings that fit a 2D or a 3D scene.
fn new_effect(preset: ParticlePreset, flat: bool) -> ParticleSystem {
    let mut system = preset.system();
    system.flat = flat;
    if flat && preset == ParticlePreset::Rain {
        // all of them are in one line now, not on a floor
        system.rate /= 4.0;
    }
    system
}

impl EditorContext<'_> {
    pub fn create_effect(&mut self, preset: ParticlePreset, parent: Option<EngineObject>) {
        self.create_object(None, parent);
        let Some(object) = self.selection.object() else { return };
        let name = self.scene.unique_name(menu_name(preset));
        self.scene.rename(object, &name);
        self.scene.add_component(object, new_effect(preset, self.camera.is_flat()));
        if preset == ParticlePreset::Rain {
            self.scene.transform_mut(object).position.y += RAIN_HEIGHT;
        }
    }
}

fn heading(ui: &Ui, text: &str) {
    ui.dummy([0.0, px(3.0)]);
    ui.text_disabled(text);
}

/// A number, and how much it can differ from particle to particle.
fn random(ui: &Ui, name: &str, value: &mut f32, part: &mut f32, [min, max]: [f32; 2], speed: f32) {
    let _id = ui.push_id(name);
    widgets::label(ui, name);
    let space = px(4.0);
    let width = (ui.content_region_avail()[0] - space) / 2.0;
    ui.set_next_item_width(width);
    widgets::drag(ui, "##value", value, min, max, speed);
    ui.same_line_with_spacing(0.0, space);
    ui.set_next_item_width(-1.0);
    let mut percent = *part * 100.0;
    let changed = Drag::new("##random")
        .range(0.0, 100.0)
        .speed(0.5)
        .display_format("\u{b1} %.0f%%")
        .build(ui, &mut percent);
    if changed {
        *part = (percent / 100.0).clamp(0.0, 1.0);
    }
    widgets::help(ui, "How much it differs from particle to particle");
}

/// The place for a graph over the whole width: its corners on the screen.
fn graph(ui: &Ui, height: f32) -> [[f32; 2]; 2] {
    let start = ui.cursor_screen_pos();
    let size = [ui.content_region_avail()[0], px(height)];
    ui.dummy(size);
    [start, [start[0] + size[0], start[1] + size[1]]]
}

fn draw_gradient(ui: &Ui, colors: &OverLife<Vec4>) {
    let [start, end] = graph(ui, 18.0);
    let list = ui.get_window_draw_list();
    list.add_rect(start, end, style::get().colors.background.array()).filled(true).build();
    let width = (end[0] - start[0]) / GRAPH_POINTS as f32;
    for index in 0..GRAPH_POINTS {
        let time = (index as f32 + 0.5) / GRAPH_POINTS as f32;
        let color = colors.at(time).unwrap_or(Vec4::ONE).clamp(Vec4::ZERO, Vec4::ONE);
        let x = start[0] + width * index as f32;
        list.add_rect([x, start[1]], [x + width, end[1]], color.to_array()).filled(true).build();
    }
}

fn draw_curve(ui: &Ui, sizes: &OverLife<f32>) {
    let [start, end] = graph(ui, 36.0);
    let list = ui.get_window_draw_list();
    let colors = style::get().colors;
    list.add_rect(start, end, colors.background.array()).filled(true).build();
    let top = sizes.keys.iter().map(|key| key.value.abs()).fold(1.0, f32::max);
    let point = |index: usize| {
        let time = index as f32 / GRAPH_POINTS as f32;
        let part = (sizes.at(time).unwrap_or(1.0).abs() / top).min(1.0);
        let inside = px(2.0);
        let height = end[1] - start[1] - inside * 2.0;
        [start[0] + (end[0] - start[0]) * time, end[1] - inside - height * part]
    };
    let points: Vec<_> = (0..=GRAPH_POINTS).map(point).collect();
    list.add_polyline(points, colors.accent.array()).thickness(px(1.5)).build();
}

/// A new key between the two that are the farthest from each other.
fn add_key<T: Copy>(keys: &mut Vec<LifeKey<T>>, first: T, mix: impl Fn(f32) -> T) {
    if keys.is_empty() {
        keys.push(LifeKey { time: 0.0, value: first });
        return;
    }
    let times: Vec<_> = std::iter::once(0.0)
        .chain(keys.iter().map(|key| key.time))
        .chain(std::iter::once(1.0))
        .collect();
    let gaps = times.windows(2).enumerate();
    let widest = gaps.max_by(|(_, a), (_, b)| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
    let Some((index, gap)) = widest else { return };
    // the end of a life is easier to understand than a place close to it
    let time = match index {
        0 => 0.0,
        _ if index == keys.len() => 1.0,
        _ => (gap[0] + gap[1]) / 2.0,
    };
    keys.insert(index, LifeKey { time, value: mix(time) });
}

/// One line for each key: when it is in the life, its value, and a button that takes it away.
fn draw_keys<T: Copy>(
    ui: &Ui,
    keys: &mut Vec<LifeKey<T>>,
    first: T,
    mix: impl Fn(f32) -> T,
    draw_value: impl Fn(&mut T),
) {
    let mut removed = None;
    for index in 0..keys.len() {
        let _id = ui.push_id_usize(index);
        // they stay in their order while one is dragged
        let low = index.checked_sub(1).map_or(0.0, |before| keys[before].time) * 100.0;
        let high = keys.get(index + 1).map_or(1.0, |after| after.time) * 100.0;
        let mut percent = keys[index].time * 100.0;
        ui.set_next_item_width(px(64.0));
        let time = Drag::new("##time").range(low, high).speed(0.3).display_format("%.0f%%");
        if time.build(ui, &mut percent) && low <= high {
            keys[index].time = percent.clamp(low, high) / 100.0;
        }
        widgets::help(ui, "When in the life of a particle");
        ui.same_line();
        let button = ui.frame_height();
        ui.set_next_item_width(ui.content_region_avail()[0] - button - px(6.0));
        draw_value(&mut keys[index].value);
        ui.same_line();
        if ui.button_with_size(symbols::CLOSE, [button, button]) {
            removed = Some(index);
        }
        widgets::help(ui, "Remove");
    }
    if let Some(index) = removed {
        keys.remove(index);
    }
    if keys.len() < MAX_KEYS && ui.button_with_size("Add", [-1.0, 0.0]) {
        add_key(keys, first, mix);
    }
}

fn draw_colors(ui: &Ui, colors: &mut OverLife<Vec4>) {
    let _id = ui.push_id("colors");
    ui.text("Color over the life");
    draw_gradient(ui, colors);
    let before = colors.clone();
    let mix = |time| before.at(time).unwrap_or(Vec4::ONE);
    draw_keys(ui, &mut colors.keys, Vec4::ONE, mix, |value| {
        widgets::color_box(ui, value);
    });
}

fn draw_sizes(ui: &Ui, sizes: &mut OverLife<f32>) {
    let _id = ui.push_id("sizes");
    ui.text("Size over the life");
    draw_curve(ui, sizes);
    let before = sizes.clone();
    let mix = |time| before.at(time).unwrap_or(1.0);
    draw_keys(ui, &mut sizes.keys, 1.0, mix, |value| {
        widgets::drag(ui, "##size", value, 0.0, 100.0, 0.01);
    });
}

fn draw_controls(ui: &Ui, system: &mut ParticleSystem) {
    let width = (ui.content_region_avail()[0] - px(6.0)) / 2.0;
    if ui.button_with_size("Restart", [width, 0.0]) {
        system.clear();
        system.play();
    }
    ui.same_line_with_spacing(0.0, px(6.0));
    if ui.button_with_size("Stop", [width, 0.0]) {
        system.stop();
    }
    ui.text_disabled(format!("{} particles", system.count()));
    let names = ParticlePreset::ALL.map(ParticlePreset::name);
    if let Some(index) = widgets::combo(ui, "Preset", "Choose", &names) {
        *system = new_effect(ParticlePreset::ALL[index], system.flat);
    }
    widgets::help(ui, "Changes all values to the ones of a ready effect");
}

fn draw_time(ui: &Ui, system: &mut ParticleSystem) {
    heading(ui, "WHEN");
    widgets::checkbox(ui, "Play On Start", &mut system.play_on_start);
    widgets::checkbox(ui, "Looping", &mut system.looping);
    widgets::float(ui, "Duration", &mut system.duration, 0.01, 1000.0, 0.02);
    widgets::float(ui, "Rate", &mut system.rate, 0.0, 100_000.0, 0.5);
    widgets::help(ui, "New particles in a second");
    widgets::count(ui, "Burst", &mut system.burst, 0, ParticleSystem::MAX_PARTICLES);
    widgets::help(ui, "How many appear at once, when it starts and in every round");
    widgets::count(
        ui,
        "Max Particles",
        &mut system.max_particles,
        0,
        ParticleSystem::MAX_PARTICLES,
    );
    widgets::checkbox(ui, "Destroy On End", &mut system.destroy_on_end);
    widgets::help(ui, "Destroys the object after its last particle, while the game plays");
}

fn draw_shape(ui: &Ui, system: &mut ParticleSystem) {
    heading(ui, "WHERE");
    let names = EmitShape::ALL.map(EmitShape::name);
    if let Some(index) = widgets::combo(ui, "Shape", system.shape.name(), &names) {
        system.shape = EmitShape::ALL[index];
    }
    if system.shape == EmitShape::Box {
        widgets::vec3(ui, "Box Size", &mut system.box_size, 1.0, 0.02);
        system.box_size = system.box_size.max(Vec3::ZERO);
    } else {
        widgets::float(ui, "Radius", &mut system.radius, 0.0, 1000.0, 0.01);
    }
    if system.shape == EmitShape::Cone {
        widgets::float(ui, "Angle", &mut system.angle, 0.0, 360.0, 0.5);
    }
    widgets::checkbox(ui, "Flat", &mut system.flat);
    widgets::help(ui, "Everything stays in a plane, for 2D");
    widgets::checkbox(ui, "Local", &mut system.local);
    widgets::help(ui, "On: the particles follow the object.\nOff: they stay behind when it moves");
}

fn draw_particle(ui: &Ui, system: &mut ParticleSystem) {
    heading(ui, "EACH PARTICLE");
    let ParticleSystem { lifetime, lifetime_random, speed, speed_random, .. } = system;
    random(ui, "Lifetime", lifetime, lifetime_random, [0.01, 1000.0], 0.01);
    random(ui, "Speed", speed, speed_random, [-1000.0, 1000.0], 0.02);
    random(ui, "Size", &mut system.size, &mut system.size_random, [0.0, 1000.0], 0.005);
    widgets::number(ui, "Gravity", &mut system.gravity, 0.01);
    widgets::help(ui, "1 falls like everything else, and a negative one rises");
    widgets::float(ui, "Drag", &mut system.drag, 0.0, 100.0, 0.01);
    widgets::help(ui, "How fast the air stops them");
    widgets::float(ui, "Spin", &mut system.spin, 0.0, 10_000.0, 1.0);
    widgets::help(ui, "Degrees in a second. It shows only with a texture");
    widgets::checkbox(ui, "Random Rotation", &mut system.random_rotation);
}

fn draw_look(ui: &Ui, ctx: &mut EditorContext, system: &mut ParticleSystem) {
    heading(ui, "LOOK");
    if let Some(picture) = draw_picture(ui, ctx, system.texture.as_deref()) {
        system.texture = picture;
    }
    if system.texture.is_some() {
        widgets::checkbox(ui, "Pixel Art", &mut system.pixel_art);
        widgets::count(ui, "Columns", &mut system.columns, 1, 256);
        widgets::help(ui, "Frames next to each other. They play once in the life of a particle");
        widgets::count(ui, "Rows", &mut system.rows, 1, 256);
        if system.columns.max(1) * system.rows.max(1) > 1 {
            widgets::checkbox(ui, "Random Frame", &mut system.random_frame);
            widgets::help(ui, "Each particle keeps one frame");
        }
    }
    let names = ParticleBlend::ALL.map(ParticleBlend::name);
    if let Some(index) = widgets::combo(ui, "Blend", system.blend.name(), &names) {
        system.blend = ParticleBlend::ALL[index];
    }
    widgets::help(
        ui,
        "Normal covers what is behind it, for smoke.\nAdd makes it brighter, for fire",
    );
    widgets::color4(ui, "Color", &mut system.color);
    widgets::float(ui, "Brightness", &mut system.brightness, 0.0, 100.0, 0.02);
    widgets::help(ui, "More than 1 glows");
    widgets::float(ui, "Stretch", &mut system.stretch, 0.0, 10.0, 0.002);
    widgets::help(ui, "Makes fast particles longer, for sparks and rain");
    widgets::int(ui, "Layer", &mut system.layer);
    widgets::help(ui, "A higher layer is in front, together with the sprites");
    ui.dummy([0.0, px(2.0)]);
    draw_colors(ui, &mut system.colors);
    ui.dummy([0.0, px(2.0)]);
    draw_sizes(ui, &mut system.sizes);
}

pub(super) fn draw_particle_system(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(place) = ctx.scene.get_component_mut::<ParticleSystem>(object) else { return };
    // the list of pictures needs the scene too
    let mut system = std::mem::take(place);
    draw_controls(ui, &mut system);
    draw_time(ui, &mut system);
    draw_shape(ui, &mut system);
    draw_particle(ui, &mut system);
    draw_look(ui, ctx, &mut system);
    if let Some(place) = ctx.scene.get_component_mut::<ParticleSystem>(object) {
        *place = system;
    }
}

/// Where the particles appear and where they fly to, in the world.
pub(super) fn emitter_lines(system: &ParticleSystem, world: &Mat4) -> Vec<[Vec3; 2]> {
    let mut lines = Vec::new();
    let mut circle = |center: Vec3, a: Vec3, b: Vec3| {
        let point = |index: usize| {
            let (sin, cos) = (index as f32 * TAU / CIRCLE_LINES as f32).sin_cos();
            center + a * cos + b * sin
        };
        lines.extend((0..CIRCLE_LINES).map(|index| [point(index), point(index + 1)]));
    };
    let [x, y, z] = Vec3::AXES.map(|axis| axis * system.radius);
    match system.shape {
        EmitShape::Sphere if !system.flat => {
            circle(Vec3::ZERO, x, y);
            circle(Vec3::ZERO, y, z);
            circle(Vec3::ZERO, z, x);
        }
        EmitShape::Sphere | EmitShape::Circle => circle(Vec3::ZERO, x, y),
        EmitShape::Cone => {
            // more than a half circle is hard to read as a cone
            let (sin, cos) = (system.angle.clamp(0.0, 180.0) / 2.0).to_radians().sin_cos();
            let (top, end) = (Vec3::Y * cos, system.radius + sin);
            if !system.flat {
                circle(Vec3::ZERO, x, z);
                circle(top, Vec3::X * end, Vec3::Z * end);
                lines.extend([Vec3::Z, Vec3::NEG_Z].map(|s| [s * system.radius, s * end + top]));
            }
            lines.extend([Vec3::X, Vec3::NEG_X].map(|s| [s * system.radius, s * end + top]));
        }
        EmitShape::Box => {
            let mut half = system.box_size / 2.0;
            if system.flat {
                half.z = 0.0;
            }
            let corner = |index: usize| {
                let side = |axis: usize| if index >> axis & 1 == 1 { 1.0 } else { -1.0 };
                Vec3::new(side(0), side(1), side(2)) * half
            };
            for from in 0..EDGE_LINES {
                let to = (0..3).map(|axis| from | 1 << axis).filter(|to| *to != from);
                lines.extend(to.map(|to| [corner(from), corner(to)]));
            }
        }
    }
    lines.into_iter().map(|line| line.map(|point| world.transform_point3(point))).collect()
}

/// If the switch of the effect is on.
pub(super) fn is_on(ctx: &EditorContext, object: EngineObject) -> bool {
    ctx.scene.is_component_active(object, TypeId::of::<ParticleSystem>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_keys_fill_the_gaps() {
        let mut sizes = OverLife::<f32>::new(&[]);
        for expected in [vec![0.0], vec![0.0, 1.0], vec![0.0, 0.5, 1.0]] {
            let before = sizes.clone();
            add_key(&mut sizes.keys, 1.0, |time| before.at(time).unwrap_or(1.0));
            assert_eq!(sizes.keys.iter().map(|key| key.time).collect::<Vec<_>>(), expected);
        }
        let mut late = OverLife::new(&[(0.9, 2.0)]);
        add_key(&mut late.keys, 1.0, |_| 2.0);
        assert_eq!((late.keys[0].time, late.keys[1].time), (0.0, 0.9));
    }

    #[test]
    fn a_box_has_twelve_edges() {
        let system = ParticleSystem { shape: EmitShape::Box, ..Default::default() };
        assert_eq!(emitter_lines(&system, &Mat4::IDENTITY).len(), 12);
    }
}
