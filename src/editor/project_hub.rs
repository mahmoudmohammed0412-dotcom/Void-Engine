//! The start window: it makes a new project or opens one.

use std::path::{Path, PathBuf};

use imgui::{Condition, StyleColor, TextureId, Ui, WindowFlags};

use super::dialog::is_file_name;
use super::folder_dialog::ask_folder;
use super::projects::{ProjectList, is_project, name_of, start_editor};
use super::splash::PICTURE;
use super::style::{self, px};
use VOID::EngineContext;
use VOID::EngineError;
use VOID::imgui::{text_box, visual};
use VOID::texture::{Texture, TextureSettings};

const LEFT_WIDTH: f32 = 300.0;
const ROW_HEIGHT: f32 = 50.0;

struct NewProject {
    name: String,
    location: String,
    with_samples: bool,
}

pub struct ProjectHub {
    list: ProjectList,
    /// None while the list shows.
    new_project: Option<NewProject>,
    /// What went wrong the last time.
    problem: Option<String>,
    picture: Texture,
}

impl ProjectHub {
    /// `problem` is why the editor could not open a project.
    pub fn new(problem: Option<String>) -> Result<Self, EngineError> {
        let picture = Texture::from_memory(
            "the picture of the engine",
            PICTURE,
            TextureSettings::default(),
            false,
        )?;
        let list = ProjectList::load();
        Ok(Self { list, new_project: None, problem, picture })
    }

    /// True when a project opens in a new window, so this one can close.
    pub fn render(&mut self, ctx: &mut EngineContext, ui: &Ui) -> bool {
        style::update(ctx);
        let flags = WindowFlags::NO_DECORATION | WindowFlags::NO_MOVE;
        let window = ui
            .window("Projects")
            .position([0.0, 0.0], Condition::Always)
            .size(ui.io().display_size, Condition::Always)
            .flags(flags)
            .begin();
        if window.is_none() {
            return false;
        }
        let mut chosen = None;
        ui.child_window("left").size([px(LEFT_WIDTH), 0.0]).build(|| chosen = self.draw_left(ui));
        ui.same_line_with_spacing(0.0, px(20.0));
        ui.child_window("right").build(|| {
            if let Some(problem) = &self.problem {
                let _color =
                    ui.push_style_color(StyleColor::Text, style::get().colors.error.array());
                ui.text_wrapped(visual(problem));
                ui.dummy([0.0, 6.0]);
            }
            let project = match self.new_project.take() {
                Some(form) => self.draw_form(ui, form),
                None => self.draw_list(ui),
            };
            chosen = chosen.take().or(project);
        });
        chosen.is_some_and(|project| self.open(&project))
    }

    fn open(&mut self, project: &Path) -> bool {
        let result = if is_project(project) {
            start_editor(Some(project))
        } else {
            Err(format!("{} is not a project of the engine", project.display()))
        };
        self.problem = result.err();
        self.problem.is_none()
    }

    fn draw_left(&mut self, ui: &Ui) -> Option<PathBuf> {
        let height = px(LEFT_WIDTH) * self.picture.height() as f32 / self.picture.width() as f32;
        imgui::Image::new(TextureId::new(self.picture.id() as usize), [px(LEFT_WIDTH), height])
            .build(ui);
        ui.dummy([0.0, 10.0]);
        let size = [px(LEFT_WIDTH), px(34.0)];
        if ui.button_with_size("New Project", size) {
            self.problem = None;
            self.new_project = Some(NewProject {
                name: "My Game".into(),
                location: self.list.location().display().to_string(),
                with_samples: false,
            });
        }
        if ui.button_with_size("Open Folder...", size) {
            self.new_project = None;
            return ask_folder("Choose the folder of the project");
        }
        None
    }

    fn draw_list(&mut self, ui: &Ui) -> Option<PathBuf> {
        ui.text("Projects");
        ui.separator();
        if self.list.projects.is_empty() {
            ui.text_disabled("No projects yet. Make one with New Project.");
        }
        let (mut chosen, mut removed) = (None, None);
        for (index, project) in self.list.projects.iter().enumerate() {
            let _id = ui.push_id_usize(index);
            let [x, y] = ui.cursor_pos();
            let is_here = is_project(project);
            if ui.selectable_config("##project").size([0.0, px(ROW_HEIGHT)]).build() {
                chosen = Some(project.clone());
            }
            if let Some(_menu) = ui.begin_popup_context_item()
                && ui.menu_item("Remove from this list (the files stay)")
            {
                removed = Some(index);
            }
            let after = ui.cursor_pos();
            ui.set_cursor_pos([x + px(8.0), y + px(6.0)]);
            ui.text(visual(&name_of(project)));
            ui.set_cursor_pos([x + px(8.0), y + px(26.0)]);
            let missing = if is_here { "" } else { "  (not here any more)" };
            ui.text_disabled(visual(&format!("{}{missing}", project.display())));
            ui.set_cursor_pos(after);
        }
        if let Some(index) = removed {
            self.list.projects.remove(index);
            self.list.save();
        }
        chosen
    }

    fn draw_form(&mut self, ui: &Ui, mut form: NewProject) -> Option<PathBuf> {
        ui.text("New Project");
        ui.separator();
        ui.text_disabled("Name");
        ui.set_next_item_width(-1.0);
        text_box(ui, &mut form.name, |ui, name| ui.input_text("##name", name).build());
        ui.dummy([0.0, 4.0]);
        ui.text_disabled("Location");
        ui.set_next_item_width(-px(100.0));
        text_box(ui, &mut form.location, |ui, text| ui.input_text("##location", text).build());
        ui.same_line();
        if ui.button_with_size("Browse...", [-1.0, 0.0])
            && let Some(folder) = ask_folder("Choose where the project goes")
        {
            form.location = folder.display().to_string();
        }
        ui.dummy([0.0, 4.0]);
        for (label, with_samples) in
            [("Empty", false), ("With the samples: scenes, scripts and models", true)]
        {
            if ui.radio_button_bool(label, form.with_samples == with_samples) {
                form.with_samples = with_samples;
            }
        }
        ui.dummy([0.0, 8.0]);
        let name = form.name.trim();
        let disabled = ui.begin_disabled(!is_file_name(name));
        let create = ui.button_with_size("Create", [px(120.0), 0.0]);
        disabled.end();
        ui.same_line();
        if ui.button_with_size("Cancel", [px(120.0), 0.0]) {
            self.problem = None;
            return None;
        }
        if create {
            match self.list.create(Path::new(form.location.trim()), name, form.with_samples) {
                Ok(project) => return Some(project),
                Err(reason) => self.problem = Some(reason),
            }
        }
        self.new_project = Some(form);
        None
    }
}
