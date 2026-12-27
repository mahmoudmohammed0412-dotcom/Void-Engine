use std::any::TypeId;

use glam::Vec3;
use imgui::{MouseButton, MouseCursor, Ui};

use super::particles::menu_name;
use super::style::{self, px};
use super::{EditorContext, Selection, icons, widgets};
use VOID::component::Mesh;
use VOID::ecs::{EngineObject, Scene};
use VOID::lamp::{Lamp, LampKind};
use VOID::particle::{ParticlePreset, ParticleSystem};
use VOID::sprite::SpriteRender;
use VOID::vfx::{EffectPart, EffectPlayer, EffectPreset};

const POPUP: &str = "add part";
const LONGEST: f32 = 1000.0;
/// The part of the width that the names of the parts get.
const NAMES: f32 = 0.34;

/// What the Effects menu can create.
#[derive(Clone, Copy)]
pub(super) enum NewEffect {
    Particles(ParticlePreset),
    Parts(EffectPreset),
}

/// The items of the Effects menu.
pub(super) fn draw_effects_menu(ui: &Ui) -> Option<NewEffect> {
    let _menu = ui.begin_menu("Effects")?;
    let mut picked = None;
    for preset in ParticlePreset::ALL {
        if ui.menu_item(menu_name(preset)) {
            picked = Some(NewEffect::Particles(preset));
        }
    }
    ui.separator();
    for preset in EffectPreset::ALL {
        let name = match preset {
            EffectPreset::Empty => "Effect with Parts",
            _ => preset.name(),
        };
        if ui.menu_item(name) {
            picked = Some(NewEffect::Parts(preset));
        }
    }
    picked
}

impl EditorContext<'_> {
    pub fn create_effect(&mut self, effect: NewEffect, parent: Option<EngineObject>) {
        match effect {
            NewEffect::Particles(preset) => self.create_particles(preset, parent),
            NewEffect::Parts(preset) => {
                let object = preset.create(self.scene, self.camera.is_flat());
                self.place_new(object, parent);
                *self.selection = Selection::Object(object);
            }
        }
    }
}

/// A new object for the timeline, or one that is already below the player.
enum NewPart {
    Object(EngineObject),
    Light,
    Particles(ParticlePreset),
}

fn add_part(ctx: &mut EditorContext, player: EngineObject, new: NewPart) {
    match new {
        NewPart::Object(object) => *ctx.selection = Selection::Object(object),
        NewPart::Light => ctx.create_lamp(LampKind::Point, Some(player)),
        NewPart::Particles(preset) => ctx.create_particles(preset, Some(player)),
    }
    let object = ctx.selection.object();
    // the timeline stays open
    *ctx.selection = Selection::Object(player);
    let Some(object) = object else { return };
    ctx.scene.add_component(object, EffectPart::default());
    if let Some(player) = ctx.scene.get_component_mut::<EffectPlayer>(player) {
        player.play();
    }
}

fn draw_add_part(ui: &Ui, ctx: &EditorContext, player: EngineObject) -> Option<NewPart> {
    if ui.button_with_size("Add Part", [-1.0, 0.0]) {
        ui.open_popup(POPUP);
    }
    let _popup = ui.begin_popup(POPUP)?;
    let mut picked = None;
    let mut found = false;
    for object in EffectPlayer::objects(ctx.scene, player) {
        if object == player || ctx.scene.get_component::<EffectPart>(object).is_some() {
            continue;
        }
        if !std::mem::replace(&mut found, true) {
            ui.text_disabled("Objects of this effect");
        }
        if ui.menu_item(ctx.scene.name(object)) {
            picked = Some(NewPart::Object(object));
        }
    }
    if found {
        ui.separator();
    }
    ui.text_disabled("New");
    if ui.menu_item("Light") {
        picked = Some(NewPart::Light);
    }
    for preset in ParticlePreset::ALL {
        if ui.menu_item(menu_name(preset)) {
            picked = Some(NewPart::Particles(preset));
        }
    }
    picked
}

/// A round number of seconds that is a bit longer than the effect, so the bars do not change
/// their size all the time while one is dragged.
fn shown_seconds(end: f32) -> f32 {
    let step = match end {
        _ if end < 2.0 => 0.5,
        _ if end < 10.0 => 2.0,
        _ if end < 60.0 => 10.0,
        _ => 60.0,
    };
    ((end * 1.05 / step).ceil() * step).max(0.5)
}

/// The bar of one part. Its middle moves it, and its right end makes it longer.
fn draw_bar(ui: &Ui, part: &mut EffectPart, start: [f32; 2], width: f32, seconds: f32) {
    let colors = style::get().colors;
    let height = ui.frame_height();
    let edge = px(7.0);
    let scale = width / seconds;
    let list = ui.get_window_draw_list();
    let end = [start[0] + width, start[1] + height];
    list.add_rect(start, end, colors.background.array()).filled(true).build();

    let left = start[0] + (part.start * scale).clamp(0.0, width - edge * 2.0);
    let long = (part.length * scale).clamp(edge * 2.0, end[0] - left);
    let moved = |ui: &Ui| {
        ui.set_mouse_cursor(Some(MouseCursor::ResizeEW));
        if ui.is_item_active() { ui.io().mouse_delta[0] / scale } else { 0.0 }
    };
    ui.set_cursor_screen_pos([left, start[1]]);
    ui.invisible_button("move", [long - edge, height]);
    let mut grabbed = ui.is_item_active();
    if grabbed || ui.is_item_hovered() {
        part.start = (part.start + moved(ui)).clamp(0.0, LONGEST);
    }
    widgets::help(ui, &format!("From {:.2} s to {:.2} s", part.start, part.end()));
    ui.set_cursor_screen_pos([left + long - edge, start[1]]);
    ui.invisible_button("length", [edge, height]);
    grabbed |= ui.is_item_active();
    if ui.is_item_active() || ui.is_item_hovered() {
        part.length = (part.length + moved(ui)).clamp(0.0, LONGEST);
    }

    let inside = px(3.0);
    let (top, bottom) = (start[1] + inside, end[1] - inside);
    let color = colors.accent.alpha(if grabbed { 1.0 } else { 0.7 }).array();
    list.add_rect([left, top], [left + long, bottom], color).filled(true).rounding(px(3.0)).build();
    let grip = left + long - px(3.0);
    let light = colors.text.alpha(0.6).array();
    list.add_line([grip, top + inside], [grip, bottom - inside], light).build();
}

fn draw_timeline(ui: &Ui, ctx: &mut EditorContext, player: EngineObject) {
    let objects = EffectPlayer::objects(ctx.scene, player);
    let is_part = |object: &EngineObject| ctx.scene.get_component::<EffectPart>(*object).is_some();
    let parts: Vec<_> = objects.into_iter().filter(is_part).collect();
    if parts.is_empty() {
        ui.text_wrapped("Add the parts of the effect, then drag them to their time.");
        return;
    }
    let ends = parts.iter().filter_map(|part| ctx.scene.get_component::<EffectPart>(*part));
    let end = ends.map(EffectPart::end).fold(0.0, f32::max);
    let seconds = shown_seconds(end);
    let left = ui.cursor_screen_pos()[0];
    let all = ui.content_region_avail()[0];
    let names = (all * NAMES).floor();
    let width = all - names;
    let top = ui.cursor_screen_pos()[1];
    let mut picked = None;
    for object in parts {
        let name = ctx.scene.name(object).to_string();
        let _id = ui.push_id(&name);
        let place = ui.cursor_screen_pos();
        let icon = super::hierarchy_panel::icon_of(ctx, object);
        ui.set_cursor_screen_pos([place[0] + icons::space(), place[1]]);
        ui.align_text_to_frame_padding();
        ui.text(widgets::fitted(ui, &name, names - icons::space() - px(6.0)));
        ui.set_cursor_screen_pos(place);
        if ui.invisible_button("name", [names, ui.frame_height()]) {
            picked = Some(object);
        }
        icons::draw_at(ui, icon, place[0], 1.0);
        widgets::help(ui, "Click to edit it");
        if let Some(part) = ctx.scene.get_component_mut::<EffectPart>(object) {
            draw_bar(ui, part, [left + names, place[1]], width, seconds);
        }
        ui.set_cursor_screen_pos([left, place[1] + ui.frame_height() + px(3.0)]);
    }
    let bottom = ui.cursor_screen_pos()[1];
    ui.dummy([0.0, 0.0]);
    if let Some(player) = ctx.scene.get_component::<EffectPlayer>(player)
        && player.is_playing()
        && player.time() <= seconds
    {
        let x = left + names + player.time() / seconds * width;
        let color = style::get().colors.text.array();
        ui.get_window_draw_list().add_line([x, top], [x, bottom], color).build();
    }
    ui.text_disabled(format!("The last part ends after {end:.2} s"));
    if let Some(object) = picked
        && !ui.is_mouse_dragging(MouseButton::Left)
    {
        *ctx.selection = Selection::Object(object);
    }
}

pub(super) fn draw_effect_player(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some(player) = ctx.scene.get_component_mut::<EffectPlayer>(object) else { return };
    let width = (ui.content_region_avail()[0] - px(6.0)) / 2.0;
    if ui.button_with_size("Restart", [width, 0.0]) {
        player.play();
    }
    ui.same_line_with_spacing(0.0, px(6.0));
    if ui.button_with_size("Stop", [width, 0.0]) {
        player.stop();
    }
    widgets::help(ui, "Shows all parts at once, to work on them");
    widgets::checkbox(ui, "Play On Start", &mut player.play_on_start);
    widgets::checkbox(ui, "Looping", &mut player.looping);
    if player.looping {
        widgets::float(ui, "Loop Delay", &mut player.loop_delay, 0.0, LONGEST, 0.01);
        widgets::help(ui, "Seconds until it starts again");
    }
    widgets::checkbox(ui, "Destroy On End", &mut player.destroy_on_end);
    widgets::help(ui, "Destroys the object after its last particle, while the game plays");
    ui.dummy([0.0, px(3.0)]);
    ui.text_disabled("TIMELINE");
    draw_timeline(ui, ctx, object);
    if let Some(new) = draw_add_part(ui, ctx, object) {
        add_part(ctx, object, new);
    }
}

pub(super) fn draw_effect_part(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let owner = EffectPlayer::of(ctx.scene, object);
    let has_mesh = ctx.scene.get_component::<Mesh>(object).is_some();
    let has_sprite = ctx.scene.get_component::<SpriteRender>(object).is_some();
    let has_lamp = ctx.scene.get_component::<Lamp>(object).is_some();
    let is_sun =
        ctx.scene.get_component::<Lamp>(object).is_some_and(|lamp| lamp.kind == LampKind::Sun);
    let has_particles = ctx.scene.get_component::<ParticleSystem>(object).is_some();
    let Some(part) = ctx.scene.get_component_mut::<EffectPart>(object) else { return };
    widgets::float(ui, "Start", &mut part.start, 0.0, LONGEST, 0.005);
    widgets::help(ui, "Seconds after the start of the effect");
    widgets::float(ui, "Length", &mut part.length, 0.0, LONGEST, 0.005);
    widgets::help(ui, "In seconds. Particles that fly live to their end");
    if has_lamp || has_sprite {
        widgets::float(ui, "Fade In", &mut part.fade_in, 0.0, LONGEST, 0.005);
        widgets::help(ui, "Seconds until the light or the sprite has its full strength");
        widgets::float(ui, "Fade Out", &mut part.fade_out, 0.0, LONGEST, 0.005);
        widgets::help(ui, "How many seconds before the end it gets weaker");
    }
    if has_mesh || has_sprite {
        widgets::float(ui, "Start Scale", &mut part.start_scale, 0.0, LONGEST, 0.01);
        widgets::help(ui, "How large it is at the start, 1 is its normal size");
        widgets::float(ui, "End Scale", &mut part.end_scale, 0.0, LONGEST, 0.01);
    }
    let warning = style::get().colors.warning.array();
    match owner {
        None => ui.text_colored(warning, "add an EffectPlayer above it"),
        Some(owner) => {
            if owner != object && ui.button_with_size("Show the whole effect", [-1.0, 0.0]) {
                *ctx.selection = Selection::Object(owner);
            }
        }
    }
    if is_sun {
        ui.text_colored(warning, "a Directional light is always on");
    } else if !(has_lamp || has_mesh || has_sprite || has_particles) {
        ui.text_colored(warning, "add a Lamp, a Mesh, a Sprite or particles");
    }
}

/// Effects without something else to click, and where they are.
pub(super) fn places(scene: &Scene) -> Vec<(EngineObject, Vec3, bool)> {
    let is_alone = |object: EngineObject| {
        scene.get_component::<Mesh>(object).is_none()
            && scene.get_component::<SpriteRender>(object).is_none()
            && scene.get_component::<Lamp>(object).is_none()
            && scene.get_component::<ParticleSystem>(object).is_none()
    };
    let players = scene.components_of::<EffectPlayer>().map(|(object, _)| object);
    players
        .filter(|object| scene.is_active(*object) && is_alone(*object))
        .map(|object| {
            let place = scene.transform(object).world_matrix().w_axis.truncate();
            (object, place, scene.is_component_active(object, TypeId::of::<EffectPlayer>()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timeline_is_longer_than_the_effect() {
        for (end, expected) in [(0.0, 0.5), (0.6, 1.0), (1.9, 2.0), (3.0, 4.0), (30.0, 40.0)] {
            assert_eq!(shown_seconds(end), expected);
        }
    }
}
