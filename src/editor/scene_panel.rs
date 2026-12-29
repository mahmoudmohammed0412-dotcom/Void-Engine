use std::any::TypeId;
use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec2, Vec3};
use imgui::{DrawListMut, MouseButton, StyleVar, Ui, WindowFlags, sys};

use super::actions::object_bounds;
use super::effects;
use super::game_panel::Tab;
use super::gizmo::{Change, Gizmo, Target, Tool, View};
use super::icons::{self, Icon};
use super::particles::{self, emitter_lines};
use super::project_panel::accept_asset;
use super::scene_camera::is_alt_down;
use super::style::{self, px};
use super::viewport::show_picture;
use super::{EditorContext, EditorPanel, Selection};
use VOID::assets::AssetKind;
use VOID::audio::AudioSource;
use VOID::camera::{Camera, ECamera, ViewCamera, ViewTarget};
use VOID::component::{Mesh, MeshRender, Parent, Transform};
use VOID::core::KeyCode;
use VOID::ecs::{EngineObject, Scene};
use VOID::imgui::{Color, symbols};
use VOID::lamp::{Lamp, LampKind};
use VOID::particle::ParticleSystem;
use VOID::physics::{Collider, Collider2D};
use VOID::render::ReflectionProbe;
use VOID::sprite::SpriteRender;
use VOID::ui::RectTransform;
use VOID::view::{CameraView, Portal};

/// Of the icons in the scene, in pixels. A click on one selects its object.
const BADGE_RADIUS: f32 = 15.0;
/// How many lines a circle has.
const CIRCLE_LINES: usize = 48;
const FRUSTUM_LENGTH: f32 = 1.5;

/// The scene as the editor sees it. Click to select, hold the right button to fly.
#[derive(Default)]
pub(super) struct ScenePanel {
    picture: CameraView,
    gizmo: Gizmo,
    /// The rotation and the scale before the drag.
    before: (Vec3, Vec3),
}

/// The sprite in front. Also returns the part of the ray, from 0 to 1, where it is.
fn pick_sprite(scene: &Scene, [near, far]: [Vec3; 2]) -> Option<(f32, EngineObject)> {
    let hits = scene.components_of::<SpriteRender>().filter_map(|(object, sprite)| {
        let world = scene.transform(object).world_matrix();
        if !scene.is_active(object) || world.determinant() == 0.0 {
            return None;
        }
        let to_local = world.inverse();
        let start = to_local.transform_point3(near);
        let direction = to_local.transform_point3(far) - start;
        let distance = -start.z / direction.z;
        let point = (start + direction * distance).truncate().abs();
        let inside = (0.0..=1.0).contains(&distance) && point.cmple(sprite.size.abs() / 2.0).all();
        // the same order as the picture, where the last one is on top
        let depth = -((distance * 1e5).round() as i64);
        inside.then_some(((sprite.layer, depth, object), distance))
    });
    let ((.., object), distance) = hits.max_by_key(|(order, _)| *order)?;
    Some((distance, object))
}

/// The object under the mouse. A sprite is only behind a mesh that is nearer.
fn pick(scene: &Scene, ray: [Vec3; 2]) -> Option<EngineObject> {
    let (mesh, sprite) = (pick_mesh(scene, ray), pick_sprite(scene, ray));
    let (Some(mesh), Some(sprite)) = (mesh, sprite) else {
        return mesh.or(sprite).map(|(_, object)| object);
    };
    Some(if mesh.0 < sprite.0 { mesh.1 } else { sprite.1 })
}

/// The nearest mesh that the ray hits, and where on the ray that is.
fn pick_mesh(scene: &Scene, [near, far]: [Vec3; 2]) -> Option<(f32, EngineObject)> {
    let mut best: Option<(f32, EngineObject)> = None;
    for object in scene.objects() {
        if !scene.is_active(object) || scene.get_component::<MeshRender>(object).is_none() {
            continue;
        }
        let Some(mesh) = scene.get_component::<Mesh>(object) else { continue };
        let world = scene.transform(object).world_matrix();
        if world.determinant() == 0.0 {
            continue;
        }
        // a flat transform keeps the distances along the ray comparable
        let to_local = world.inverse();
        let origin = to_local.transform_point3(near);
        let direction = to_local.transform_point3(far) - origin;
        if let Some(distance) = hit_mesh(mesh, origin, direction)
            && best.is_none_or(|(nearest, _)| distance < nearest)
        {
            best = Some((distance, object));
        }
    }
    best
}

/// The part of the ray, from 0 to 1, where it first touches a triangle.
fn hit_mesh(mesh: &Mesh, origin: Vec3, direction: Vec3) -> Option<f32> {
    let vertex = &mesh.geometry().vertex;
    let (triangles, _) = mesh.indices().as_chunks::<3>();
    triangles
        .iter()
        .filter_map(|triangle| {
            let [a, b, c] = triangle.map(|index| vertex[index as usize]);
            let (edge1, edge2) = (b - a, c - a);
            let p = direction.cross(edge2);
            let determinant = edge1.dot(p);
            if determinant == 0.0 {
                return None;
            }
            let from_a = origin - a;
            let u = from_a.dot(p) / determinant;
            let q = from_a.cross(edge1);
            let v = direction.dot(q) / determinant;
            let distance = edge2.dot(q) / determinant;
            let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0;
            (inside && (0.0..=1.0).contains(&distance)).then_some(distance)
        })
        .min_by(f32::total_cmp)
}

/// The 12 edges of the box around the selected object, on the screen.
fn selection_lines(scene: &Scene, object: EngineObject, view: View) -> Vec<[Vec2; 2]> {
    let Some(bounds) = object_bounds(scene, object) else { return Vec::new() };
    box_lines(bounds, scene.transform(object).world_matrix(), view)
}

fn box_lines(bounds: [Vec3; 2], world: Mat4, view: View) -> Vec<[Vec2; 2]> {
    let corner = |index: usize| {
        let side = |axis: usize| bounds[index >> axis & 1][axis];
        view.to_screen(world.transform_point3(Vec3::new(side(0), side(1), side(2))))
    };

    let mut lines = Vec::new();
    for start in 0..8 {
        for axis in 0..3 {
            if start >> axis & 1 == 1 {
                continue;
            }
            if let (Some(a), Some(b)) = (corner(start), corner(start | 1 << axis)) {
                lines.push([a, b]);
            }
        }
    }
    lines
}

/// The colliders of the selected object and of its children, on the screen.
fn collider_lines(scene: &Scene, object: EngineObject, view: View) -> Vec<[Vec2; 2]> {
    let mut lines = Vec::new();
    let mut objects = vec![object];
    while let Some(object) = objects.pop() {
        objects.extend(scene.children(object));
        let world = scene.transform(object).world_matrix();
        let solid = scene.get_component::<Collider>(object);
        let solid = solid.map(|solid| solid.lines(scene.get_component::<Mesh>(object), world));
        let flat = scene.get_component::<Collider2D>(object).map(|flat| flat.lines(world));
        for [a, b] in solid.into_iter().chain(flat).flatten() {
            if let (Some(a), Some(b)) = (view.to_screen(a), view.to_screen(b)) {
                lines.push([a, b]);
            }
        }
    }
    lines
}

/// How far the lamp shines: a ball or a cone, in the world.
fn lamp_shape(lamp: &Lamp, world: &Mat4) -> Vec<[Vec3; 2]> {
    let position = world.w_axis.truncate();
    let circle = |center: Vec3, a: Vec3, b: Vec3| {
        let point = move |index: usize| {
            let (sin, cos) = (index as f32 * TAU / CIRCLE_LINES as f32).sin_cos();
            center + a * cos + b * sin
        };
        (0..CIRCLE_LINES).map(move |index| [point(index), point(index + 1)])
    };
    if lamp.kind == LampKind::Point {
        let [x, y, z] = Vec3::AXES.map(|axis| axis * lamp.range);
        let circles = [(x, y), (y, z), (z, x)];
        return circles.into_iter().flat_map(|(a, b)| circle(position, a, b)).collect();
    }
    let Some(front) = (-world.z_axis.truncate()).try_normalize() else { return Vec::new() };
    let (right, up) = front.any_orthonormal_pair();
    let (sin, cos) = lamp.half_angle().sin_cos();
    let end = position + front * cos * lamp.range;
    let (right, up) = (right * sin * lamp.range, up * sin * lamp.range);
    let sides = [right, up, -right, -up].map(|side| [position, end + side]);
    circle(end, right, up).chain(sides).collect()
}

/// The box and the colliders of the selected object.
fn draw_selection(ui: &Ui, ctx: &EditorContext, view: View) {
    let Some(object) = ctx.selection.object() else { return };
    let draw_list = ui.get_window_draw_list();
    for [a, b] in selection_lines(ctx.scene, object, view) {
        let line =
            draw_list.add_line(a.to_array(), b.to_array(), style::get().scene.selected.array());
        line.thickness(1.5).build();
    }
    for [a, b] in collider_lines(ctx.scene, object, view) {
        draw_list.add_line(a.to_array(), b.to_array(), style::get().scene.collider.array()).build();
    }
    if let Some(exit) = Portal::exit_of(ctx.scene, object) {
        draw_link(&draw_list, ctx.scene, [object, exit], view);
    }
    if let Some(system) = ctx.scene.get_component::<ParticleSystem>(object) {
        let color = style::get().scene.lamp.array();
        for [a, b] in emitter_lines(system, &ctx.scene.transform(object).world_matrix()) {
            if let (Some(a), Some(b)) = (view.to_screen(a), view.to_screen(b)) {
                draw_list.add_line(a.to_array(), b.to_array(), color).build();
            }
        }
    }
    if let Some(probe) = ctx.scene.get_component::<ReflectionProbe>(object) {
        let world = ctx.scene.transform(object).world_matrix();
        let color = style::get().scene.portal.array();
        for [a, b] in box_lines([-probe.size / 2.0, probe.size / 2.0], world, view) {
            draw_list.add_line(a.to_array(), b.to_array(), color).build();
        }
    }
    if let Some(source) = ctx.scene.get_component::<AudioSource>(object).filter(|s| s.in_3d) {
        let place = ctx.scene.transform(object).world_matrix().w_axis.truncate();
        for range in [source.near, source.far] {
            // the same three rings as around a lamp
            let ball = Lamp { kind: LampKind::Point, range, ..Default::default() };
            for [a, b] in lamp_shape(&ball, &Mat4::from_translation(place)) {
                if let (Some(a), Some(b)) = (view.to_screen(a), view.to_screen(b)) {
                    let color = style::get().scene.portal.array();
                    draw_list.add_line(a.to_array(), b.to_array(), color).build();
                }
            }
        }
    }
    let Some(lamp) = ctx.scene.get_component::<Lamp>(object) else { return };
    for [a, b] in lamp_shape(lamp, &ctx.scene.transform(object).world_matrix()) {
        if let (Some(a), Some(b)) = (view.to_screen(a), view.to_screen(b)) {
            draw_list.add_line(a.to_array(), b.to_array(), style::get().scene.lamp.array()).build();
        }
    }
}

/// A line between two portals, and an arrow where you look out of the second one.
fn draw_link(draw_list: &DrawListMut, scene: &Scene, portals: [EngineObject; 2], view: View) {
    let [from, to] = portals.map(|object| scene.transform(object).world_matrix());
    let start = to.w_axis.truncate();
    let end = start + to.z_axis.truncate().normalize_or_zero();
    for (a, b, thickness) in [(from.w_axis.truncate(), start, 1.0), (start, end, 3.0)] {
        if let (Some(a), Some(b)) = (view.to_screen(a), view.to_screen(b)) {
            let line =
                draw_list.add_line(a.to_array(), b.to_array(), style::get().scene.portal.array());
            line.thickness(thickness).build();
        }
    }
}

/// A dark badge, so the icon can be seen in front of every color.
fn draw_badge(draw_list: &DrawListMut, ui: &Ui, icon: Icon, place: Vec2, badge: Badge) {
    let strength = if badge.active { 1.0 } else { 0.4 };
    let back = style::get().colors.background.alpha(0.8 * strength).array();
    let mut ring = badge.ring;
    ring[3] *= strength;
    let radius = px(BADGE_RADIUS);
    draw_list.add_circle(place.to_array(), radius, back).filled(true).build();
    draw_list.add_circle(place.to_array(), radius, ring).thickness(px(1.5)).build();
    icons::draw(ui, icon, place, radius * 1.15, strength);
}

struct Badge {
    ring: [f32; 4],
    active: bool,
}

/// What a camera sees.
fn draw_sight(draw_list: &DrawListMut, camera: &ECamera, view: View, color: [f32; 4]) {
    let position = camera.position();
    let projection = camera.projection_matrix();
    let right = camera.right() / projection.x_axis.x;
    let up = camera.up() / projection.y_axis.y;
    let flat = camera.is_orthographic();
    let sides =
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| right * x + up * y);
    let end = camera.front() * FRUSTUM_LENGTH;
    // the picture of an orthographic camera is as large as what it sees
    let corners = sides.map(|side| {
        let corner = if flat { side + end } else { side * FRUSTUM_LENGTH + end };
        view.to_screen(position + corner)
    });
    let starts = sides.map(|side| view.to_screen(position + if flat { side } else { Vec3::ZERO }));
    for index in 0..4 {
        let next = (index + 1) % 4;
        for (a, b) in [
            (starts[index], corners[index]),
            (corners[index], corners[next]),
            (starts[index], starts[next]),
        ] {
            if let (Some(a), Some(b)) = (a, b) {
                draw_list.add_line(a.to_array(), b.to_array(), color).thickness(1.5).build();
            }
        }
    }
}

/// The lights and the cameras of the game have no mesh. Returns where they are on the screen.
fn draw_icons(ui: &Ui, ctx: &EditorContext, view: View) -> Vec<(Selection, Vec2)> {
    let draw_list = ui.get_window_draw_list();
    let mut icons = Vec::new();
    let color_or = |selection, normal: Color| {
        let color = if *ctx.selection == selection { style::get().scene.selected } else { normal };
        color.array()
    };
    let color = |selection| color_or(selection, style::get().scene.camera);

    for (object, lamp) in ctx.scene.components_of::<Lamp>() {
        // one with a mesh is easy to see and to click
        if !ctx.scene.is_active(object) || ctx.scene.get_component::<Mesh>(object).is_some() {
            continue;
        }
        let position = ctx.scene.transform(object).world_matrix().w_axis.truncate();
        let Some(place) = view.to_screen(position) else { continue };
        let selection = Selection::Object(object);
        let active = ctx.scene.is_component_active(object, TypeId::of::<Lamp>());
        // the ring has the color of the light
        let ring = if *ctx.selection == selection {
            style::get().scene.selected.array()
        } else {
            lamp.color.clamp(Vec3::ZERO, Vec3::ONE).extend(1.0).to_array()
        };
        let icon = if lamp.kind == LampKind::Sun { Icon::Light } else { Icon::Lamp };
        draw_badge(&draw_list, ui, icon, place, Badge { ring, active });
        icons.push((selection, place));
    }

    for (object, _) in ctx.scene.components_of::<ParticleSystem>() {
        // the others already have an icon, or something to click
        let is_seen = ctx.scene.get_component::<Mesh>(object).is_some()
            || ctx.scene.get_component::<SpriteRender>(object).is_some()
            || ctx.scene.get_component::<Lamp>(object).is_some();
        if !ctx.scene.is_active(object) || is_seen {
            continue;
        }
        let position = ctx.scene.transform(object).world_matrix().w_axis.truncate();
        let Some(place) = view.to_screen(position) else { continue };
        let selection = Selection::Object(object);
        let badge = Badge { ring: color(selection), active: particles::is_on(ctx, object) };
        draw_badge(&draw_list, ui, Icon::Particles, place, badge);
        icons.push((selection, place));
    }

    for (object, source) in ctx.scene.components_of::<AudioSource>() {
        // music has no place, and the others already have something to click
        let is_seen = !source.in_3d
            || ctx.scene.get_component::<Mesh>(object).is_some()
            || ctx.scene.get_component::<SpriteRender>(object).is_some()
            || ctx.scene.get_component::<Lamp>(object).is_some()
            || ctx.scene.get_component::<ParticleSystem>(object).is_some();
        if !ctx.scene.is_active(object) || is_seen {
            continue;
        }
        let position = ctx.scene.transform(object).world_matrix().w_axis.truncate();
        let Some(place) = view.to_screen(position) else { continue };
        let selection = Selection::Object(object);
        let active = ctx.scene.is_component_active(object, TypeId::of::<AudioSource>());
        draw_badge(&draw_list, ui, Icon::Sound, place, Badge { ring: color(selection), active });
        icons.push((selection, place));
    }

    for (object, _) in ctx.scene.components_of::<ReflectionProbe>() {
        if !ctx.scene.is_active(object) || ctx.scene.get_component::<Mesh>(object).is_some() {
            continue;
        }
        let position = ctx.scene.transform(object).world_matrix().w_axis.truncate();
        let Some(place) = view.to_screen(position) else { continue };
        let selection = Selection::Object(object);
        let active = ctx.scene.is_component_active(object, TypeId::of::<ReflectionProbe>());
        let badge = Badge { ring: color(selection), active };
        draw_badge(&draw_list, ui, Icon::ReflectionProbe, place, badge);
        icons.push((selection, place));
    }

    for (object, position, active) in effects::places(ctx.scene) {
        let Some(place) = view.to_screen(position) else { continue };
        let selection = Selection::Object(object);
        let badge = Badge { ring: color(selection), active };
        draw_badge(&draw_list, ui, Icon::Effect, place, badge);
        icons.push((selection, place));
    }

    for (object, camera) in ctx.scene.components_of::<ViewCamera>() {
        let world = ctx.scene.transform(object).world_matrix();
        let shape = match camera.target {
            ViewTarget::Screen => {
                16.0 / 9.0 * camera.output.area_size.x / camera.output.area_size.y.max(0.01)
            }
            ViewTarget::Texture => {
                camera.texture_width as f32 / camera.texture_height.max(1) as f32
            }
        };
        let Some(mut camera) = camera.camera(&world).filter(|_| ctx.scene.is_active(object)) else {
            continue;
        };
        // from inside its lines would cover the picture
        if camera.position().distance(ctx.camera.view.position()) < 0.5 {
            continue;
        }
        let Some(place) = view.to_screen(camera.position()) else { continue };
        let selection = Selection::Object(object);
        let color = color(selection);
        let active = ctx.scene.is_component_active(object, TypeId::of::<ViewCamera>());
        if *ctx.selection == selection {
            camera.set_aspect(shape.max(0.01));
            draw_sight(&draw_list, &camera, view, color);
        }
        draw_badge(&draw_list, ui, Icon::Camera, place, Badge { ring: color, active });
        icons.push((selection, place));
    }

    icons
}

/// The place of the selection in the world, and the matrix its position is relative to.
fn selection_position(scene: &Scene, selection: Selection) -> Option<(Vec3, Mat4)> {
    match selection {
        // it is on the screen, not in the world
        Selection::Object(object) if scene.get_component::<RectTransform>(object).is_some() => None,
        Selection::Object(object) => {
            let transform = scene.transform(object);
            let parent = match transform.parent() {
                Some(Parent::Object(parent)) => scene.transform(parent).world_matrix(),
                Some(Parent::Light) => scene.light.transform.local_matrix(),
                None => Mat4::IDENTITY,
            };
            Some((parent.transform_point3(transform.position), parent))
        }
        Selection::World | Selection::None => None,
    }
}

impl ScenePanel {
    /// Returns true when the mouse is on a handle.
    fn draw_gizmo(&mut self, ui: &Ui, ctx: &mut EditorContext, view: View, hovered: bool) -> bool {
        let selection = *ctx.selection;
        let Some((position, parent)) = selection_position(ctx.scene, selection) else {
            return false;
        };
        let Some(object) = selection.object() else { return false };
        // a camera has no scale
        let is_camera = ctx.scene.get_component::<ViewCamera>(object).is_some();
        if is_camera && *ctx.tool == Tool::Scale {
            return false;
        }
        let transform = ctx.scene.transform(object);
        if !self.gizmo.is_dragging() {
            self.before = (transform.rotation, transform.scale);
        }
        let rotation = transform.local_rotation();
        let axes = [Vec3::X, Vec3::Y, Vec3::Z]
            .map(|axis| parent.transform_vector3(rotation * axis).try_normalize());

        let mut axes = axes;
        if ctx.camera.is_flat() {
            // 2D only turns around z, and has no depth
            match *ctx.tool {
                Tool::Rotate => axes[..2].fill(None),
                _ => axes[2] = None,
            }
        }

        let input = &ctx.engine.input;
        let snapping =
            input.is_key_down(KeyCode::LeftControl) || input.is_key_down(KeyCode::RightControl);
        let target = Target { position, axes };
        let (pointed, change) = self.gizmo.update(ui, view, *ctx.tool, target, hovered, snapping);
        // a parent with a scale of 0 has no way back
        if let Some(change) = change
            && parent.determinant() != 0.0
        {
            self.apply(ctx, change, parent);
        }
        pointed
    }

    fn apply(&self, ctx: &mut EditorContext, change: Change, parent: Mat4) {
        let (rotation, scale) = self.before;
        let Some(object) = ctx.selection.object() else { return };
        let transform = ctx.scene.transform_mut(object);
        match change {
            Change::Move(position) => {
                transform.position = parent.inverse().transform_point3(position);
            }
            Change::Rotate(axis, angle) => {
                // a mirrored parent turns the other way
                let angle = angle * parent.determinant().signum();
                let mut start = Transform::default();
                start.rotation = rotation;
                let start = start.local_rotation();
                let turn = Quat::from_axis_angle(Vec3::AXES[axis], angle);
                transform.set_local_rotation(start * turn);
            }
            Change::Scale(factor) => transform.scale = scale * factor,
        }
    }
}

/// W, E and R, as in Unity. 2 switches the 2D view.
fn pick_tool(ui: &Ui, ctx: &mut EditorContext) {
    let input = &ctx.engine.input;
    let control =
        input.is_key_down(KeyCode::LeftControl) || input.is_key_down(KeyCode::RightControl);
    // these keys can be text, or for the game, or fly the camera
    if control
        || ui.io().want_text_input
        || !ctx.engine.mouse.is_cursor_visible()
        || ctx.camera.is_active()
        || (ctx.game.focused && ctx.scene.is_playing())
    {
        return;
    }
    let keys = [(KeyCode::W, Tool::Move), (KeyCode::E, Tool::Rotate), (KeyCode::R, Tool::Scale)];
    if input.is_key_pressed(KeyCode::Two) {
        ctx.camera.set_flat(!ctx.camera.is_flat());
    }
    if let Some((_, tool)) = keys.into_iter().find(|(key, _)| input.is_key_pressed(*key)) {
        *ctx.tool = tool;
    }
}

impl EditorPanel for ScenePanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        ctx.game.open_if_asked(Tab::Scene);
        pick_tool(ui, ctx);
        let padding = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        let flags = WindowFlags::NO_SCROLLBAR | WindowFlags::NO_SCROLL_WITH_MOUSE;
        let window = ui.window(icons::title(symbols::SCENE, "Scene")).flags(flags).begin();
        padding.pop();

        let mut picture = None;
        if window.is_some() {
            let (scene, camera) = (&mut *ctx.scene, &mut ctx.camera.view);
            picture = show_picture(ui, ctx.engine, |engine, size| {
                // a big world is as far away as in the game
                (camera.near, camera.far) = (scene.camera.near, scene.camera.far);
                self.picture.draw(scene, camera, engine, size)
            });
        }
        let Some((corner, size)) = picture else {
            // a held button must not keep the mouse when the tab is closed
            ctx.camera.update(ui, ctx.engine, false, false, [Vec2::ZERO, Vec2::ONE]);
            return;
        };
        let hovered = ui.is_item_hovered();
        let dropped = accept_asset(ui, ctx.assets);
        if let Some((key, AssetKind::Model)) = &dropped {
            ctx.add_model(key, None);
        }

        let camera = &ctx.camera.view;
        let matrix = camera.projection_matrix() * camera.view_matrix();
        let view = View { matrix, corner, size };
        let is_code = |kind| {
            matches!(
                kind,
                AssetKind::Shader
                    | AssetKind::Script
                    | AssetKind::LuaScript
                    | AssetKind::CSharpScript
            )
        };
        if let Some((key, kind)) = dropped.as_ref().filter(|(_, kind)| is_code(*kind)) {
            // the object under the mouse gets it
            if let Some(object) = pick(ctx.scene, view.ray(Vec2::from(ui.io().mouse_pos))) {
                match kind {
                    AssetKind::Shader => ctx.set_shader(object, key),
                    _ => ctx.add_script(object, key),
                }
            }
        }
        if let Some((key, AssetKind::Sound)) = &dropped {
            // on an object, or a new one
            match pick(ctx.scene, view.ray(Vec2::from(ui.io().mouse_pos))) {
                Some(object) => ctx.set_sound(object, key),
                None => ctx.create_sound(Some(key), None),
            }
        }
        if let Some((key, AssetKind::Prefab)) = &dropped {
            let mouse = view.ray(Vec2::from(ui.io().mouse_pos));
            ctx.add_prefab(key, None);
            ctx.place_selection(mouse);
        }
        if let Some((key, AssetKind::Texture)) = &dropped {
            let mouse = view.ray(Vec2::from(ui.io().mouse_pos));
            ctx.create_sprite(Some(key), None);
            ctx.place_selection(mouse);
        }
        draw_selection(ui, ctx, view);
        let icons = draw_icons(ui, ctx, view);
        // with Alt the mouse turns the camera
        let can_select = hovered && !is_alt_down(ctx.engine) && !ctx.camera.is_active();
        let on_arrow = self.draw_gizmo(ui, ctx, view, can_select);
        if can_select && !on_arrow && ui.is_mouse_clicked(MouseButton::Left) {
            let mouse = Vec2::from(ui.io().mouse_pos);
            let icon =
                icons.into_iter().find(|(_, place)| place.distance(mouse) < px(BADGE_RADIUS));
            *ctx.selection = match icon {
                Some((selection, _)) => selection,
                None => pick(ctx.scene, view.ray(mouse)).map_or(Selection::None, Selection::Object),
            };
        }
        if ctx.camera.is_flying() {
            let text = format!("Speed {:.1}", ctx.camera.view.speed);
            ui.get_window_draw_list().add_text(
                (corner + 10.0).to_array(),
                style::get().scene.camera.array(),
                text,
            );
        }
        if ctx.camera.update(ui, ctx.engine, hovered, ui.is_window_focused(), [corner, size]) {
            unsafe { sys::igSetWindowFocus_Nil() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use VOID::geometry::Primitive;

    #[test]
    fn the_sprite_on_top_is_picked() {
        let mut scene = Scene::for_tests();
        let mut add = |name: &str, layer, z| {
            let object = scene.create_engine_object(name);
            scene.add_component(object, SpriteRender { layer, ..Default::default() });
            scene.transform_mut(object).position.z = z;
            object
        };
        let [back, front, top] = [add("back", 0, 0.0), add("front", 0, 0.0), add("top", 1, -5.0)];
        scene.update_transforms();
        let ray = |x| [Vec3::new(x, 0.2, 500.0), Vec3::new(x, 0.2, -500.0)];
        assert_eq!(pick(&scene, ray(0.4)), Some(top));
        assert_eq!(pick(&scene, ray(0.6)), None);
        scene.set_active(top, false);
        assert_eq!(pick(&scene, ray(0.4)), Some(front));
        scene.destroy_engine_object(front);
        assert_eq!(pick(&scene, ray(0.4)), Some(back));
    }

    #[test]
    fn a_ray_hits_the_front_of_a_cube() {
        let cube = Mesh::from_primitive(Primitive::Cube);
        let front = cube.geometry().vertex.iter().map(|v| v.z).fold(f32::MIN, f32::max);
        let down_z = Vec3::new(0.0, 0.0, -10.0);
        let hit = hit_mesh(&cube, Vec3::new(0.1, 0.2, 5.0), down_z).unwrap();
        assert!((hit - (5.0 - front) / 10.0).abs() < 1e-5);
        assert_eq!(hit_mesh(&cube, Vec3::new(3.0, 0.0, 5.0), down_z), None);
        // too short, and behind
        assert_eq!(hit_mesh(&cube, Vec3::new(0.0, 0.0, 50.0), down_z), None);
        assert_eq!(hit_mesh(&cube, Vec3::new(0.0, 0.0, 5.0), -down_z), None);
    }
}
