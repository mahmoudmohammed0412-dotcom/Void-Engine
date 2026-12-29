use std::sync::OnceLock;

use imgui::{Condition, Ui};

use super::widgets;
use VOID::EngineContext;
use VOID::graphics::{MAX_DISTANCE, MIN_DISTANCE, Quality, SAMPLES, SHADOWS, SHARPNESS};
use VOID::graphics_card::{GraphicsCard, current_device};

const TITLE: &str = "Graphics Settings";
const FPS_LIMITS: [u32; 7] = [0, 30, 60, 75, 120, 144, 240];
/// The time of the graphics card is the average of so many frames.
const FRAMES: usize = 30;

/// A list of numbers. `off` is the one that switches it off.
fn numbers(
    ui: &Ui,
    name: &str,
    value: &mut u32,
    options: &[u32],
    off: u32,
    unit: &str,
    help: &str,
) {
    let text = |number: u32| {
        if number == off { "Off".to_string() } else { format!("{number}{unit}") }
    };
    let texts: Vec<_> = options.iter().map(|number| text(*number)).collect();
    let texts: Vec<_> = texts.iter().map(String::as_str).collect();
    if let Some(index) = widgets::combo(ui, name, &text(*value), &texts) {
        *value = options[index];
    }
    explain(ui, help);
}

fn explain(ui: &Ui, help: &str) {
    if ui.is_item_hovered() {
        ui.tooltip_text(help);
    }
}

/// The three choices, with the names of the cards on this computer.
fn draw_card(ui: &Ui, name: &str, card: GraphicsCard) -> Option<GraphicsCard> {
    static NAMES: OnceLock<[String; 3]> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        GraphicsCard::ALL.map(|card| match card.device_name() {
            Some(device) if card != GraphicsCard::Automatic => {
                format!("{} ({device})", card.name())
            }
            _ => card.name().to_string(),
        })
    });
    let texts = names.each_ref().map(String::as_str);
    let current = GraphicsCard::ALL.iter().position(|other| *other == card).unwrap_or_default();
    widgets::combo(ui, name, texts[current], &texts).map(|index| GraphicsCard::ALL[index])
}

/// On a computer with two cards the fast one needs more power.
fn draw_cards(ui: &Ui, engine: &mut EngineContext) {
    if let Some(card) = draw_card(ui, "Game Card", engine.graphics.card) {
        engine.graphics.card = card;
    }
    explain(ui, "The graphics card of the finished game. A player can change it in Windows");
    if let Some(card) = draw_card(ui, "Editor Card", GraphicsCard::chosen())
        && let Err(e) = card.choose()
    {
        report!(Error, "the graphics card can not be chosen: {e}");
    }
    explain(
        ui,
        "The graphics card of the editor on this computer, for all projects.\nIt changes when you open the editor again",
    );
}

/// The settings of the game. The Scene and the Game tab show a change at once.
pub(super) fn draw(ui: &Ui, engine: &mut EngineContext, open: &mut bool, playing: bool) {
    let [width, height] = ui.io().display_size;
    let window = ui
        .window(TITLE)
        .opened(open)
        .position([width / 2.0, height / 2.0], Condition::FirstUseEver)
        .position_pivot([0.5, 0.5])
        .size([430.0, 480.0], Condition::FirstUseEver)
        .collapsible(false)
        .begin();
    let Some(_window) = window else { return };

    let limits = engine.graphics_limits;
    let graphics = &mut engine.graphics;
    let current = graphics.quality().map_or("Custom", Quality::name);
    if let Some(index) = widgets::combo(ui, "Quality", current, &Quality::ALL.map(Quality::name)) {
        graphics.set_quality(Quality::ALL[index]);
    }
    ui.separator();

    let samples: Vec<_> = SAMPLES.into_iter().filter(|s| *s <= limits.samples).collect();
    let help = "Smooth edges. More is smoother and slower";
    numbers(ui, "Anti-Aliasing", &mut graphics.anti_aliasing, &samples, 0, "x", help);
    let sharpness: Vec<_> = SHARPNESS.into_iter().filter(|s| *s <= limits.sharpness).collect();
    let help = "Keeps the ground and the walls sharp when you look along them";
    numbers(ui, "Textures", &mut graphics.texture_sharpness, &sharpness, 1, "x", help);
    let help = "How exact the shadows are. More needs more memory of the graphics card";
    numbers(ui, "Shadows", &mut graphics.shadows, &SHADOWS, 0, "", help);
    if graphics.shadows > 0 {
        let distance = &mut graphics.shadow_distance;
        widgets::float(ui, "Shadow Distance", distance, MIN_DISTANCE, MAX_DISTANCE, 0.5);
        explain(ui, "How far from the camera there are shadows. Less makes them sharper");
    }
    widgets::checkbox(ui, "HDR and Glow", &mut graphics.hdr);
    explain(ui, "Bright things glow. How strong is set in the World of each scene");
    widgets::checkbox(ui, "Ambient Occlusion", &mut graphics.ambient_occlusion);
    explain(ui, "Darker corners. How dark is set in the World of each scene");
    let mut percent = (graphics.render_scale * 100.0).round() as u32;
    if widgets::count(ui, "Render Scale %", &mut percent, 25, 200) {
        graphics.render_scale = percent as f32 / 100.0;
    }
    explain(ui, "Less than 100 is faster and less sharp. The game UI stays sharp");
    ui.separator();

    widgets::checkbox(ui, "VSync", &mut graphics.vsync);
    explain(ui, "Waits for the screen, so the picture has no torn lines");
    let help = "The editor uses this limit too";
    numbers(ui, "FPS Limit", &mut graphics.fps_limit, &FPS_LIMITS, 0, "", help);
    ui.separator();

    draw_cards(ui, engine);
    ui.separator();

    let gpu = engine.profiler.average(FRAMES).gpu.as_secs_f32() * 1000.0;
    ui.text_disabled(format!("{} needs {gpu:.1} ms for a frame", current_device()));
    ui.text_disabled(if playing {
        "Changes are lost when you stop the game"
    } else {
        "Build Game uses these settings"
    });
}
