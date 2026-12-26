use std::time::{Duration, Instant};

use imgui::{StyleColor, Ui, WindowFlags};

use super::console_panel::dock_next_to_project;
use super::icons;
use super::style::{self, px};
use super::{EditorContext, EditorPanel};
use VOID::imgui::symbols;
use VOID::profiler::{Frame, HISTORY, Profiler, Section};

/// How often the numbers change, so they can be read.
const READ_TIME: Duration = Duration::from_millis(400);
/// The numbers are the middle of this many frames.
const AVERAGE: usize = 30;
const GRAPH_WIDTH: f32 = 0.45;
/// The highest line that the graph always shows, in milliseconds.
const LOWEST_TOP: f32 = 20.0;
const LINES: [(f32, &str); 3] =
    [(1000.0 / 60.0, "60 FPS"), (1000.0 / 30.0, "30 FPS"), (100.0, "10 FPS")];

fn name_and_color(section: Section) -> (&'static str, [f32; 4]) {
    let colors = style::get().profiler;
    let (name, color) = match section {
        Section::Scripts => ("Scripts", colors.scripts),
        Section::Physics => ("Physics", colors.physics),
        Section::Particles => ("Particles", colors.particles),
        Section::Transforms => ("Transforms", colors.transforms),
        Section::Drawing => ("Drawing", colors.drawing),
        Section::Waiting => ("Waiting", colors.waiting),
    };
    (name, color.array())
}

/// The parts of a frame from the bottom of the graph to the top.
fn parts(frame: &Frame) -> impl Iterator<Item = (&'static str, [f32; 4], Duration)> {
    let part = |section| {
        let (name, color) = name_and_color(section);
        (name, color, frame.section(section))
    };
    let work = Section::ALL.into_iter().filter(|section| *section != Section::Waiting);
    work.map(part)
        .chain([("Editor", style::get().profiler.other.array(), frame.other())])
        .chain([part(Section::Waiting)])
}

fn milliseconds(time: Duration) -> f32 {
    time.as_secs_f32() * 1000.0
}

/// Shows what takes time in each frame.
#[derive(Default)]
pub(super) struct ProfilerPanel {
    /// The numbers and when they were read.
    shown: Option<(Frame, Instant)>,
    /// The frames when the user pressed Pause.
    paused: Option<Vec<Frame>>,
}

impl ProfilerPanel {
    fn update_numbers(&mut self, profiler: &Profiler) {
        let old = self.shown.as_ref().is_none_or(|(_, read)| read.elapsed() > READ_TIME);
        if old && self.paused.is_none() {
            self.shown = Some((profiler.average(AVERAGE), Instant::now()));
        }
    }

    /// Returns the frame below the mouse.
    fn draw_graph(&self, ui: &Ui, profiler: &Profiler) -> Option<Frame> {
        let [x, y] = ui.cursor_screen_pos();
        let [width, height] = ui.content_region_avail();
        if width < 1.0 || height < 1.0 {
            return None;
        }
        ui.invisible_button("graph", [width, height]);
        let frames: Vec<&Frame> = match &self.paused {
            Some(frames) => frames.iter().collect(),
            None => profiler.frames().iter().collect(),
        };
        let longest = frames.iter().map(|frame| milliseconds(frame.total)).fold(0.0, f32::max);
        // one slow frame must not hide the others
        let top = (longest * 1.1).clamp(LOWEST_TOP, 120.0);
        let bar = width / HISTORY as f32;
        let hovered = ui.is_item_hovered().then(|| ((ui.io().mouse_pos[0] - x) / bar) as usize);

        let draw_list = ui.get_window_draw_list();
        draw_list
            .add_rect([x, y], [x + width, y + height], ui.style_color(StyleColor::FrameBg))
            .filled(true)
            .build();
        draw_list.with_clip_rect_intersect([x, y], [x + width, y + height], || {
            for (index, frame) in frames.iter().enumerate() {
                let left = x + index as f32 * bar;
                let mut bottom = y + height;
                for (_, mut color, time) in parts(frame) {
                    let part_height = milliseconds(time) / top * height;
                    if hovered == Some(index) {
                        color = color.map(|c| (c * 1.3).min(1.0));
                    }
                    draw_list
                        .add_rect([left, bottom - part_height], [left + bar, bottom], color)
                        .filled(true)
                        .build();
                    bottom -= part_height;
                }
            }
            for (time, name) in LINES {
                let line = y + height - time / top * height;
                draw_list
                    .add_line(
                        [x, line],
                        [x + width, line],
                        style::get().colors.text.alpha(0.25).array(),
                    )
                    .build();
                draw_list.add_text(
                    [x + 4.0, line + 1.0],
                    style::get().colors.text.alpha(0.7).array(),
                    name,
                );
            }
        });
        hovered.and_then(|index| frames.get(index)).map(|frame| (*frame).clone())
    }
}

/// Rows below each other, a name and its value.
struct Column<'a> {
    ui: &'a Ui,
    x: f32,
    y: f32,
    value_x: f32,
}

impl Column<'_> {
    fn add(&mut self, name: &str, value: &str, color: Option<[f32; 4]>) {
        let ui = self.ui;
        let mut x = self.x;
        if let Some(color) = color {
            let size = ui.text_line_height() - px(6.0);
            ui.get_window_draw_list()
                .add_rect([x, self.y + px(3.0)], [x + size, self.y + px(3.0) + size], color)
                .filled(true)
                .rounding(px(2.0))
                .build();
            x += size + px(8.0);
        }
        ui.set_cursor_screen_pos([x, self.y]);
        ui.text(name);
        ui.set_cursor_screen_pos([self.x + self.value_x, self.y]);
        ui.text(value);
        self.y += ui.text_line_height_with_spacing();
    }
}

fn draw_numbers(ui: &Ui, frame: &Frame) {
    const WIDTHS: [f32; 2] = [170.0, 210.0];
    let [x, y] = ui.cursor_screen_pos();

    let mut times = Column { ui, x, y, value_x: 90.0 };
    for (name, color, time) in parts(frame) {
        times.add(name, &format!("{:.2} ms", milliseconds(time)), Some(color));
    }

    let counts = frame.counts;
    let mut column = Column { ui, x: x + WIDTHS[0], y, value_x: 105.0 };
    for (name, value) in [
        ("Graphics card", format!("{:.2} ms", milliseconds(frame.gpu))),
        ("Objects drawn", counts.objects.to_string()),
        ("Out of view", counts.hidden.to_string()),
        ("Simpler models", counts.simpler.to_string()),
        ("Draw calls", counts.draw_calls.to_string()),
        ("Triangles", counts.triangles.to_string()),
    ] {
        column.add(name, &value, None);
    }

    let mut column = Column { ui, x: x + WIDTHS[0] + WIDTHS[1], y, value_x: 75.0 };
    let mut scripts: Vec<_> = frame.scripts.iter().collect();
    scripts.sort_by(|a, b| b.1.cmp(a.1));
    if scripts.is_empty() {
        ui.set_cursor_screen_pos([column.x, y]);
        ui.text_disabled("Play shows each script here");
    }
    for (name, time) in scripts {
        column.add(&format!("{:.3} ms", milliseconds(*time)), name, None);
    }
}

impl EditorPanel for ProfilerPanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        dock_next_to_project();
        let window = ui.window(icons::title(symbols::PROFILER, "Profiler"));
        let Some(_window) = window.flags(WindowFlags::NO_FOCUS_ON_APPEARING).begin() else {
            return;
        };
        let profiler = &ctx.engine.profiler;
        self.update_numbers(profiler);

        if ui.button(if self.paused.is_some() { "Continue###pause" } else { "Pause###pause" }) {
            self.paused = match self.paused.take() {
                Some(_) => None,
                None => Some(profiler.frames().iter().cloned().collect()),
            };
        }
        let Some((average, _)) = &self.shown else { return };
        ui.same_line();
        let (work, total) = (milliseconds(average.work()), milliseconds(average.total));
        ui.text(format!("{work:.1} ms of work in a frame of {total:.1} ms"));
        ui.same_line();
        ui.text_disabled("  point at the graph to see one frame");
        ui.separator();

        let width = ui.content_region_avail()[0] * GRAPH_WIDTH;
        let mut pointed = None;
        if let Some(_graph) = ui.child_window("graph").size([width, 0.0]).begin() {
            pointed = self.draw_graph(ui, profiler);
        }
        let frame = pointed.as_ref().unwrap_or(average);
        ui.same_line();
        let Some(_numbers) = ui.child_window("numbers").begin() else { return };
        draw_numbers(ui, frame);
    }
}
