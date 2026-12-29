use glam::Vec2;
use imgui::{
    DragDropFlags, MouseButton, StyleColor, StyleVar, TextureId, Ui, WindowFocusedFlags,
    WindowHoveredFlags, sys,
};

use super::asset_files::{folder_of, name_in};
use super::build_job::show_in_explorer;
use super::code_editor::CodePlace;
use super::dialog::Language;
use super::hierarchy_panel::accept_object;
use super::icons::{self, Icon};
use super::style::{self, px};
use super::thumbnails::Thumbnails;
use super::{EditorContext, EditorPanel, Request, motion, sounds, widgets};
use VOID::assets::{AssetKind, AssetLibrary};
use VOID::core::KeyCode;
use VOID::imgui::{symbols, visual};

const PAYLOAD: &str = "EDITOR_ASSET";
/// Folders and scenes. Only this panel takes them.
const MOVE_PAYLOAD: &str = "EDITOR_ASSET_MOVE";
const HINT: &str = "  right click to create, drop an object here to make a prefab";

const SLIDER_WIDTH: f32 = 110.0;
const LIST_SIZE: f32 = 32.0;
/// Below this size the files are a list.
const MIN_GRID_SIZE: f32 = 40.0;
const MAX_SIZE: f32 = 128.0;
/// Around the icons, in pixels.
const PADDING: f32 = 6.0;

/// What the other parts of the editor know about the Project panel.
#[derive(Default)]
pub(super) struct Files {
    /// The open folder, empty or ending with a slash.
    pub folder: String,
    /// The Delete and F2 keys are for the selected file, not for the selected object.
    pub has_keys: bool,
}

/// The files of the assets folder.
pub(super) struct ProjectPanel {
    /// The key of a file, or of a folder with a slash at the end.
    selected: Option<String>,
    dragged: Option<String>,
    thumbnails: Thumbnails,
    /// Of the icons, in pixels.
    size: f32,
    /// The next item is the first one in the panel.
    first: bool,
}

impl Default for ProjectPanel {
    fn default() -> Self {
        Self {
            selected: None,
            dragged: None,
            thumbnails: Thumbnails::default(),
            size: 64.0,
            first: true,
        }
    }
}

/// The file that was dropped on the last item.
pub(super) fn accept_asset(ui: &Ui, assets: &AssetLibrary) -> Option<(String, AssetKind)> {
    let target = ui.drag_drop_target()?;
    let payload = target.accept_payload::<usize, _>(PAYLOAD, DragDropFlags::empty())?.ok()?;
    assets.files().nth(payload.data).map(|(key, kind)| (key.to_string(), kind))
}

fn use_asset(ctx: &mut EditorContext, key: &str, kind: AssetKind) {
    match kind {
        AssetKind::Model => ctx.add_model(key, None),
        AssetKind::Scene | AssetKind::Prefab => {
            ctx.requests.push(Request::OpenScene(key.to_string()))
        }
        AssetKind::Shader | AssetKind::Script | AssetKind::LuaScript | AssetKind::CSharpScript => {
            let place = CodePlace::start_of(ctx.assets.path_of(key));
            ctx.requests.push(Request::Edit(place));
        }
        AssetKind::Sound => sounds::toggle_preview(ctx.engine, key, 1.0, 1.0),
        AssetKind::Texture => {}
    }
}

/// The part of the name that fits, in the middle of the width when it is `centered`.
fn draw_name(ui: &Ui, name: &str, corner: Vec2, width: f32, centered: bool) {
    let text = widgets::fitted(ui, name, width);
    let text = visual(&text);
    let space = if centered { (width - ui.calc_text_size(&text)[0]).max(0.0) / 2.0 } else { 0.0 };
    let place = [(corner.x + space).floor(), corner.y];
    ui.get_window_draw_list().add_text(place, ui.style_color(StyleColor::Text), text);
}

fn draw_create_menu(ui: &Ui, ctx: &mut EditorContext, folder: &str) {
    let folder = folder.to_string();
    if ui.menu_item("Folder") {
        ctx.requests.push(Request::NewFolder(folder.clone()));
    }
    ui.separator();
    for (name, language) in [
        ("Lua Script", Language::Lua),
        ("C# Script", Language::CSharp),
        ("Rust Script", Language::Rust),
    ] {
        if ui.menu_item(name) {
            ctx.requests.push(Request::NewScript(folder.clone(), Some(language)));
        }
    }
    ui.separator();
    if ui.menu_item("Shader") {
        ctx.requests.push(Request::NewShader(folder.clone()));
    }
    ui.separator();
    if let Some(object) = ctx.selection.object() {
        let name = widgets::fitted(ui, ctx.scene.name(object), px(160.0));
        if ui.menu_item(format!("Prefab of {}", visual(&name))) {
            ctx.requests.push(Request::NewPrefab(Some(object), folder.clone()));
        }
    }
    if ui.menu_item("Empty Prefab") {
        ctx.requests.push(Request::NewPrefab(None, folder));
    }
}

impl ProjectPanel {
    fn refresh(&mut self, ctx: &mut EditorContext) {
        ctx.assets.refresh();
        // the pictures can be different now
        self.thumbnails = Thumbnails::default();
    }

    /// Click a part of the path to go there, or drop a file on it.
    fn draw_path(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        let open = ctx.files.folder.clone();
        let mut target = ui.small_button("Assets").then(String::new);
        self.accept_move(ui, ctx, "");
        let mut folder = String::new();
        for name in open.split_terminator('/') {
            folder = format!("{folder}{name}/");
            ui.same_line_with_spacing(0.0, px(2.0));
            ui.text_disabled(">");
            ui.same_line_with_spacing(0.0, px(2.0));
            if ui.small_button(format!("{}##{folder}", visual(name))) {
                target = Some(folder.clone());
            }
            self.accept_move(ui, ctx, &folder);
        }
        if let Some(target) = target {
            ctx.files.folder = target;
        }
    }

    /// The last item is a folder: a file that is dropped on it moves there, and an object
    /// becomes a prefab.
    fn accept_move(&mut self, ui: &Ui, ctx: &mut EditorContext, folder: &str) {
        if let Some(object) = accept_object(ui) {
            ctx.requests.push(Request::NewPrefab(Some(object), folder.to_string()));
            return;
        }
        let Some(target) = ui.drag_drop_target() else { return };
        let is_file = target.accept_payload::<usize, _>(PAYLOAD, DragDropFlags::empty()).is_some();
        let is_dropped = is_file
            || target.accept_payload::<usize, _>(MOVE_PAYLOAD, DragDropFlags::empty()).is_some();
        if is_dropped && let Some(key) = self.dragged.take() {
            ctx.requests.push(Request::Move(key, folder.to_string()));
        }
    }

    /// Starts to drag the last item. `index` is the place of a file in the list.
    fn drag(&mut self, ui: &Ui, key: &str, payload: &'static str, index: usize) {
        let Some(tooltip) = ui.drag_drop_source_config(payload).begin_payload(index) else {
            return;
        };
        self.dragged = Some(key.to_string());
        ui.text(visual(name_in(key)));
        tooltip.end();
    }

    /// The right click menu of the last item. Returns true when it should open.
    fn draw_item_menu(&mut self, ui: &Ui, ctx: &mut EditorContext, key: &str) -> bool {
        let _space = ui.push_style_var(StyleVar::ItemSpacing(style::get().sizes.spacing.map(px)));
        let Some(_popup) = ui.begin_popup_context_item() else { return false };
        self.selected = Some(key.to_string());
        let open = ui.menu_item("Open");
        if ui.menu_item("Show in Explorer") {
            show_in_explorer(&ctx.assets.path_of(key));
        }
        ui.separator();
        if ui.menu_item_config("Rename").shortcut("F2").build() {
            ctx.requests.push(Request::Rename(key.to_string()));
        }
        if ui.menu_item_config("Delete").shortcut("Del").build() {
            ctx.requests.push(Request::Delete(key.to_string()));
        }
        ui.separator();
        if let Some(_menu) = ui.begin_menu("Create") {
            // in the folder itself, or next to the file
            let folder = if key.ends_with('/') { key } else { folder_of(key) };
            draw_create_menu(ui, ctx, folder);
        }
        open
    }

    /// The right click menu of the space around the files.
    fn draw_folder_menu(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        let _space = ui.push_style_var(StyleVar::ItemSpacing(style::get().sizes.spacing.map(px)));
        let flags = sys::ImGuiPopupFlags_MouseButtonRight | sys::ImGuiPopupFlags_NoOpenOverItems;
        if !unsafe { sys::igBeginPopupContextWindow(std::ptr::null(), flags as i32) } {
            return;
        }
        let folder = ctx.files.folder.clone();
        if let Some(_menu) = ui.begin_menu("Create") {
            draw_create_menu(ui, ctx, &folder);
        }
        ui.separator();
        if ui.menu_item("Show in Explorer") {
            show_in_explorer(&ctx.assets.path_of(&folder));
        }
        if ui.menu_item("Refresh") {
            self.refresh(ctx);
        }
        unsafe { sys::igEndPopup() };
    }

    fn handle_keys(&self, ui: &Ui, ctx: &mut EditorContext) {
        let is_focused =
            ui.is_window_focused_with_flags(WindowFocusedFlags::ROOT_AND_CHILD_WINDOWS);
        let selected = self.selected.as_ref().filter(|_| is_focused && !ui.io().want_text_input);
        ctx.files.has_keys = selected.is_some();
        let Some(key) = selected else { return };
        let input = &ctx.engine.input;
        if input.is_key_pressed(KeyCode::Delete) {
            ctx.requests.push(Request::Delete(key.clone()));
        } else if input.is_key_pressed(KeyCode::F2) {
            ctx.requests.push(Request::Rename(key.clone()));
        }
    }

    fn draw_toolbar(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        if ui.button(format!("{}  Refresh", symbols::REFRESH)) {
            self.refresh(ctx);
        }
        ui.same_line();
        if ui.button(format!("{}  Create", symbols::ADD)) {
            ui.open_popup("create");
        }
        widgets::help(ui, "Make a folder, a script, a shader or a prefab in the open folder");
        let fade = motion::popup(ui, "create");
        if let Some(_popup) = ui.begin_popup("create") {
            let folder = ctx.files.folder.clone();
            draw_create_menu(ui, ctx, &folder);
        }
        fade.pop();
        ui.same_line();
        self.draw_path(ui, ctx);
        let right = ui.window_content_region_max()[0] - px(SLIDER_WIDTH);
        ui.same_line();
        if right - ui.cursor_pos()[0] > ui.calc_text_size(HINT)[0] {
            ui.text_disabled(HINT);
        }
        ui.same_line_with_pos(right);
        ui.set_next_item_width(px(SLIDER_WIDTH));
        ui.slider_config("##icon size", LIST_SIZE, MAX_SIZE)
            .display_format("")
            .build(&mut self.size);
        widgets::help(ui, "Icon size. All the way to the left is a list");
        ui.separator();
    }

    /// The button of a folder or a file, with its icon and name. True when it is clicked.
    fn draw_item(&mut self, ui: &Ui, ctx: &EditorContext, id: &str, icon: Icon) -> bool {
        let name = id.trim_end_matches('/').rsplit('/').next().unwrap_or(id);
        let list = self.size < MIN_GRID_SIZE;
        let line = ui.text_line_height();
        let (tile, padding) = (px(self.size), px(PADDING));
        let size = if list {
            Vec2::new(ui.content_region_avail()[0].max(1.0), px(style::get().panels.row))
        } else {
            Vec2::new(tile + padding * 2.0, tile + line + padding * 3.0)
        };
        if !list {
            // start a new row when it does not fit in this one
            let right = ui.window_pos()[0] + ui.window_content_region_max()[0];
            if !self.first && ui.item_rect_max()[0] + padding + size.x <= right {
                ui.same_line_with_spacing(0.0, padding);
            }
        }
        self.first = false;

        let corner = Vec2::from(ui.cursor_screen_pos());
        let clicked = ui.invisible_button(id, size.to_array());
        if !ui.is_item_visible() {
            return clicked;
        }
        let part = motion::track(ui, motion::id(id), ui.is_item_hovered());
        let selected = self.selected.as_deref() == Some(id);
        let colors = style::get().colors;
        let color = if selected { colors.selected } else { colors.row_hovered.alpha(part) };
        if selected || part > 0.0 {
            let color = color.array();
            ui.get_window_draw_list()
                .add_rect(corner.to_array(), (corner + size).to_array(), color)
                .filled(true)
                .rounding(px(4.0))
                .build();
        }

        let icon_size = if list { px(style::get().panels.icon) } else { tile };
        let center = if list {
            corner + Vec2::new(icon_size / 2.0 + px(4.0), size.y / 2.0)
        } else {
            corner + padding + icon_size / 2.0
        };
        let picture = match icon {
            Icon::Texture => self.thumbnails.get(id, || ctx.assets.path_of(id)),
            _ => None,
        };
        match picture {
            Some(picture) => {
                let shape = Vec2::new(picture.width() as f32, picture.height() as f32);
                let half = shape / shape.max_element() * icon_size / 2.0;
                let (from, to) = ((center - half).to_array(), (center + half).to_array());
                let texture = TextureId::new(picture.id() as usize);
                ui.get_window_draw_list().add_image(texture, from, to).build();
            }
            None => icons::draw(
                ui,
                icon,
                center.floor() + 0.5,
                icon_size * if list { 1.0 } else { 0.8 },
                1.0,
            ),
        }

        if list {
            let start = corner + Vec2::new(icon_size + px(10.0), ((size.y - line) / 2.0).floor());
            draw_name(ui, name, start, size.x - icon_size - px(10.0), false);
        } else {
            let start = corner + Vec2::new(padding, tile + padding * 2.0);
            draw_name(ui, name, start, tile, true);
        }
        clicked
    }

    fn draw_folder(&mut self, ui: &Ui, ctx: &mut EditorContext, key: &str) {
        if self.draw_item(ui, ctx, key, Icon::Folder) {
            self.selected = Some(key.to_string());
        }
        let clicked = ui.is_item_hovered() && ui.is_mouse_double_clicked(MouseButton::Left);
        self.drag(ui, key, MOVE_PAYLOAD, 0);
        self.accept_move(ui, ctx, key);
        if self.draw_item_menu(ui, ctx, key) || clicked {
            ctx.files.folder = key.to_string();
            self.selected = None;
        }
    }

    fn draw_file(
        &mut self,
        ui: &Ui,
        ctx: &mut EditorContext,
        index: usize,
        key: &str,
        kind: AssetKind,
    ) {
        let name = key.rsplit('/').next().unwrap_or(key);
        if self.draw_item(ui, ctx, key, kind.into()) {
            self.selected = Some(key.to_string());
        }
        let clicked = ui.is_item_hovered() && ui.is_mouse_double_clicked(MouseButton::Left);
        let payload = if kind == AssetKind::Scene { MOVE_PAYLOAD } else { PAYLOAD };
        self.drag(ui, key, payload, index);
        if self.draw_item_menu(ui, ctx, key) || clicked {
            use_asset(ctx, key, kind);
        }
        if ui.is_item_hovered() {
            let help = match kind {
                AssetKind::Model => "Double click, or drag it into the scene",
                AssetKind::Scene => "Double click to open",
                AssetKind::Prefab => "Double click to change it, or drag it into the scene",
                AssetKind::Texture => "Drag it to a texture in the Inspector",
                AssetKind::Sound => "Double click to hear it, or drag it on an object",
                AssetKind::Shader => {
                    "Double click to edit it in Zed, or drag it on an object.\n\
                     It is read again when you save it"
                }
                AssetKind::LuaScript => {
                    "Double click to edit it in Zed, or drag it on an object.\n\
                     It works as soon as you save it"
                }
                AssetKind::Script | AssetKind::CSharpScript => {
                    "Double click to edit it in Zed, or drag it on an object.\n\
                     It is compiled when you save it"
                }
            };
            ui.tooltip(|| {
                ui.text(visual(name));
                ui.text_disabled(help);
            });
        }
    }
}

impl EditorPanel for ProjectPanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        self.thumbnails.update();
        let Some(_window) = ui.window(icons::title(symbols::PROJECT, "Project")).begin() else {
            return;
        };
        self.draw_toolbar(ui, ctx);

        // it can be deleted or renamed in the Explorer too
        while !ctx.files.folder.is_empty() && !ctx.assets.path_of(&ctx.files.folder).is_dir() {
            ctx.files.folder = folder_of(&ctx.files.folder).to_string();
        }
        let selected = self.selected.take();
        self.selected = selected.filter(|key| ctx.assets.path_of(key).exists());

        let open = ctx.files.folder.clone();
        let is_here = |key: &str| folder_of(key) == open;
        let folders: Vec<_> =
            ctx.assets.folders().filter(|key| is_here(key)).map(str::to_string).collect();
        let files: Vec<_> = ctx
            .assets
            .files()
            .enumerate()
            .filter(|(_, (key, _))| is_here(key))
            .map(|(index, (key, kind))| (index, key.to_string(), kind))
            .collect();
        if let Some(_list) = ui.child_window("files").begin() {
            // the lines of the list touch each other, the tiles do not
            let space = if self.size < MIN_GRID_SIZE { 0.0 } else { px(PADDING) };
            let _space = ui.push_style_var(StyleVar::ItemSpacing([px(PADDING), space]));
            self.first = true;
            for folder in &folders {
                self.draw_folder(ui, ctx, folder);
            }
            for (index, key, kind) in &files {
                self.draw_file(ui, ctx, *index, key, *kind);
            }
            if folders.is_empty() && files.is_empty() {
                ui.text_disabled("This folder is empty. Right click to create something");
            }
            let on_window = ui.is_window_hovered_with_flags(WindowHoveredFlags::empty());
            if on_window && !ui.is_any_item_hovered() && ui.is_mouse_clicked(MouseButton::Left) {
                self.selected = None;
            }
            self.draw_folder_menu(ui, ctx);
        }
        // anywhere between the files
        if let Some(object) = accept_object(ui) {
            ctx.requests.push(Request::NewPrefab(Some(object), open));
        }
        self.handle_keys(ui, ctx);
    }
}
