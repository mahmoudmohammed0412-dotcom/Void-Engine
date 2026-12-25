use std::collections::{HashMap, VecDeque};

use imgui::{Condition, StyleColor, Ui, WindowFlags, sys};

use super::code_editor::CodePlace;
use super::icons;
use super::project::project_folder;
use super::script_compiler::ScriptError;
use super::style;
use super::{EditorContext, EditorPanel, Request};
use VOID::imgui::{symbols, visual, visual_lines};
use VOID::log::{Level, Message, Place};

const LIMIT: usize = 1000;
/// The names of the filters, in the order of `Level`.
const FILTERS: [(Level, &str); 3] =
    [(Level::Info, "Logs"), (Level::Warning, "Warnings"), (Level::Error, "Errors")];

struct Line {
    message: Message,
    /// The same message again only counts here.
    count: usize,
}

/// What the scripts, the engine and the compiler said.
#[derive(Default)]
pub(super) struct Console {
    lines: VecDeque<Line>,
    /// The number of the first line. The numbers never change, the positions do.
    first: usize,
    numbers: HashMap<Message, usize>,
    /// They stay until the scripts are compiled again.
    rust_errors: Vec<ScriptError>,
    csharp_errors: Vec<ScriptError>,
    hidden: [bool; FILTERS.len()],
    /// Comes to the front in the next frame.
    open: bool,
    scroll: bool,
}

impl Console {
    pub fn add(&mut self, message: Message) {
        if let Some(number) = self.numbers.get(&message) {
            self.lines[number - self.first].count += 1;
            return;
        }
        if self.lines.len() == LIMIT
            && let Some(old) = self.lines.pop_front()
        {
            self.numbers.remove(&old.message);
            self.first += 1;
        }
        self.open |= message.level == Level::Error;
        self.scroll = true;
        self.numbers.insert(message.clone(), self.first + self.lines.len());
        self.lines.push_back(Line { message, count: 1 });
    }

    /// An error of the scripts stays until it is fixed.
    fn clear(&mut self) {
        self.lines.clear();
        self.numbers.clear();
        self.first = 0;
    }

    /// Replaces the errors of the last time.
    pub fn set_rust_errors(&mut self, errors: Vec<ScriptError>) {
        self.show_errors(&errors);
        self.rust_errors = errors;
    }

    /// Replaces the errors of the last time.
    pub fn set_csharp_errors(&mut self, errors: Vec<ScriptError>) {
        self.show_errors(&errors);
        self.csharp_errors = errors;
    }

    fn show_errors(&mut self, errors: &[ScriptError]) {
        self.open |= !errors.is_empty();
        self.scroll |= !errors.is_empty();
    }

    pub fn script_errors(&self) -> usize {
        self.rust_errors.len() + self.csharp_errors.len()
    }

    fn count(&self, level: Level) -> usize {
        let lines = self.lines.iter().filter(|line| line.message.level == level);
        let compiler = if level == Level::Error { self.script_errors() } else { 0 };
        lines.map(|line| line.count).sum::<usize>() + compiler
    }

    fn is_hidden(&self, level: Level) -> bool {
        self.hidden[level as usize]
    }

    /// Puts the tab in front, but the game keeps the keyboard and the mouse.
    fn show_tab(&mut self) {
        if !self.open {
            return;
        }
        unsafe {
            let window = sys::igFindWindowByName(c"###Console".as_ptr());
            let Some(window) = window.as_ref() else { return };
            if let Some(node) = window.DockNode.as_ref()
                && let Some(bar) = node.TabBar.as_mut()
            {
                bar.NextSelectedTabId = window.TabId;
            }
        }
        self.open = false;
    }

    fn draw_filters(&mut self, ui: &Ui) {
        for (level, name) in FILTERS {
            ui.same_line();
            let hidden = self.is_hidden(level);
            let text = ui.style_color(StyleColor::TextDisabled);
            let color = if hidden { text } else { color_of(ui, level) };
            let _color = ui.push_style_color(StyleColor::Text, color);
            if ui.button(format!("{name} {}###{name}", self.count(level))) {
                self.hidden[level as usize] = !hidden;
            }
            if ui.is_item_hovered() {
                ui.tooltip_text(if hidden { "Hidden, click to show" } else { "Click to hide" });
            }
        }
    }
}

fn color_of(ui: &Ui, level: Level) -> [f32; 4] {
    match level {
        Level::Info => ui.style_color(StyleColor::Text),
        Level::Warning => style::get().colors.warning.array(),
        Level::Error => style::get().colors.error.array(),
    }
}

/// The compiler writes the path from the project folder.
fn code_place(place: &Place) -> CodePlace {
    let path = project_folder().map_or(place.file.clone().into(), |p| p.join(&place.file));
    CodePlace { path, line: place.line as usize, column: place.column as usize }
}

/// Returns true when the line has a place in the code and was clicked.
fn draw_line(ui: &Ui, id: &str, text: &str, place: Option<(&str, usize)>, count: usize) -> bool {
    let count = if count > 1 { format!("  \u{D7}{count}") } else { String::new() };
    let text = text.trim_end();
    let Some((file, line)) = place else {
        ui.text_wrapped(visual_lines(ui, &format!("{text}{count}")));
        return false;
    };
    let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
    // ImGui hides the text after two of them
    let text = text.replace("##", "# #");
    ui.selectable(format!("{file}:{line}  {}{count}###{id}", visual(&text)))
}

#[derive(Default)]
pub(super) struct ConsolePanel;

/// Puts the panel next to the Project panel, also when `imgui.ini` is older than this panel.
pub(super) fn dock_next_to_project() {
    unsafe {
        let project = sys::igFindWindowByName(c"###Project".as_ptr());
        if let Some(project) = project.as_ref()
            && project.DockId != 0
        {
            sys::igSetNextWindowDockID(project.DockId, Condition::FirstUseEver as i32);
        }
    }
}

impl EditorPanel for ConsolePanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        dock_next_to_project();
        let console = &mut *ctx.console;
        console.show_tab();
        let window = ui.window(icons::title(symbols::CONSOLE, "Console"));
        // the Project panel stays in front until there is an error
        let Some(_window) = window.flags(WindowFlags::NO_FOCUS_ON_APPEARING).begin() else {
            return;
        };
        if ui.button("Clear") {
            console.clear();
        }
        console.draw_filters(ui);
        ui.same_line();
        ui.text_disabled("  click a message to open its code in Zed");
        ui.separator();
        let Some(_list) = ui.child_window("lines").begin() else { return };
        // someone who reads an older line stays there
        let at_end = ui.scroll_y() >= ui.scroll_max_y() - 1.0;
        for (index, Line { message, count }) in console.lines.iter().enumerate() {
            if console.is_hidden(message.level) {
                continue;
            }
            let _color = ui.push_style_color(StyleColor::Text, color_of(ui, message.level));
            let place = message.place.as_ref();
            let shown = place.map(|place| (place.file.as_str(), place.line as usize));
            let id = format!("line{}", console.first + index);
            if draw_line(ui, &id, &message.text, shown, *count)
                && let Some(place) = place
            {
                ctx.requests.push(Request::Edit(code_place(place)));
            }
        }
        if !console.is_hidden(Level::Error) {
            let _color = ui.push_style_color(StyleColor::Text, style::get().colors.error.array());
            let errors = console.rust_errors.iter().chain(&console.csharp_errors);
            for (index, ScriptError { text, place }) in errors.enumerate() {
                let file = place.as_ref().map(|place| place.path.to_string_lossy());
                let shown = file.as_deref().zip(place.as_ref().map(|place| place.line));
                if draw_line(ui, &format!("error{index}"), text, shown, 1)
                    && let Some(place) = place
                {
                    ctx.requests.push(Request::Edit(place.clone()));
                }
            }
        }
        if std::mem::take(&mut console.scroll) && at_end {
            ui.set_scroll_here_y();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(text: &str) -> Message {
        Message { level: Level::Info, text: text.into(), place: None }
    }

    #[test]
    fn the_same_message_is_one_line() {
        let mut console = Console::default();
        for text in ["a", "b", "a", "a"] {
            console.add(message(text));
        }
        assert_eq!(console.lines.iter().map(|line| line.count).collect::<Vec<_>>(), [3, 1]);
        assert_eq!(console.count(Level::Info), 4);
    }

    #[test]
    fn old_lines_go_away() {
        let mut console = Console::default();
        for number in 0..LIMIT + 5 {
            console.add(message(&number.to_string()));
        }
        console.add(message("7"));
        // the first five are gone, so this one is new
        console.add(message("2"));
        assert_eq!(console.lines.len(), LIMIT);
        assert_eq!(console.lines[1].count, 2);
        assert_eq!(console.lines.back().unwrap().message.text, "2");
        console.clear();
        console.add(message("7"));
        assert_eq!(console.lines[0].count, 1);
    }
}
