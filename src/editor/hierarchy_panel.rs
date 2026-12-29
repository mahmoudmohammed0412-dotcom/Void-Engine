use imgui::{DragDropFlags, MouseButton, StyleColor, StyleStackToken, StyleVar, TreeNodeFlags, Ui};

use super::actions::{CameraKind, LightKind, UiKind, draw_camera_menu, draw_light_menu};
use super::effects::{NewEffect, draw_effects_menu};
use super::icons::{self, Icon};
use super::prefabs::copy_with;
use super::project_panel::accept_asset;
use super::style::{self, px};
use super::{EditorContext, EditorPanel, Request, Selection, motion, widgets};
use VOID::assets::AssetKind;
use VOID::audio::AudioSource;
use VOID::camera::ViewCamera;
use VOID::component::{Mesh, MeshSource, Parent};
use VOID::core::KeyCode;
use VOID::ecs::EngineObject;
use VOID::geometry::Primitive;
use VOID::imgui::{symbols, text_box, visual};
use VOID::lamp::{Lamp, LampKind};
use VOID::particle::ParticleSystem;
use VOID::render::ReflectionProbe;
use VOID::scene_file::PrefabLink;
use VOID::sprite::SpriteRender;
use VOID::ui::{RectTransform, UiButton, UiImage, UiLayout, UiText};
use VOID::vfx::EffectPlayer;

const PAYLOAD: &str = "EDITOR_OBJECT";

struct Rename {
    object: EngineObject,
    name: String,
    /// The text box takes the keyboard in its first frame.
    focus: bool,
}

/// Applied after the tree is drawn, so the tree does not change while it is read.
enum Action {
    Create(Option<Primitive>, EngineObject),
    CreateSprite(Option<String>, Option<EngineObject>),
    CreateUi(UiKind, EngineObject),
    CreateSound(Option<String>, Option<EngineObject>),
    CreateLight(LightKind, EngineObject),
    CreateEffect(NewEffect, EngineObject),
    CreateCamera(CameraKind, EngineObject),
    Rename(EngineObject),
    Duplicate(EngineObject),
    Delete(EngineObject),
    /// Up or down among the children of its parent.
    Move(EngineObject, i32),
    SetParent(EngineObject, Option<EngineObject>),
    AddModel(String, Option<EngineObject>),
    AddPrefab(String, Option<EngineObject>),
    CreatePrefab(EngineObject),
    Focus,
}

/// The tree of objects.
#[derive(Default)]
pub(super) struct HierarchyPanel {
    rename: Option<Rename>,
    search: String,
    row_height: f32,
    /// Rows above or below the window that wait for their empty space.
    hidden_rows: usize,
}

impl HierarchyPanel {
    fn draw_toolbar(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        if ui.button(symbols::ADD) {
            ui.open_popup("create");
        }
        widgets::help(ui, "Create an object");
        ui.same_line();
        if ui.button(symbols::WORLD) {
            *ctx.selection = Selection::World;
        }
        widgets::help(ui, "The world of this scene: sky, global light and effects");
        {
            let _fade = motion::popup(ui, "create");
            if let Some(_popup) = ui.begin_popup("create") {
                ctx.draw_create_menu(ui, None);
            }
        }
        ui.same_line();
        ui.set_next_item_width(-1.0);
        text_box(ui, &mut self.search, |ui, search| {
            let hint = format!("{}  Search", symbols::SEARCH);
            ui.input_text("##search", search).hint(hint).build()
        });
        ui.dummy([0.0, px(1.0)]);
    }

    /// Rows outside the window only keep their place, so big scenes stay fast.
    fn skip_row(&mut self, ui: &Ui) -> bool {
        let skipped = self.row_height > 0.0 && !self.is_row_visible(ui);
        self.hidden_rows += usize::from(skipped);
        skipped
    }

    fn is_row_visible(&self, ui: &Ui) -> bool {
        let hidden = self.hidden_rows as f32 * (self.row_height + row_spacing(ui));
        let row = ui.cursor_screen_pos()[1] + hidden;
        let top = ui.window_pos()[1];
        row + self.row_height >= top && row <= top + ui.window_size()[1]
    }

    /// One empty space for all of them, because thousands of small ones are slow.
    fn end_hidden_rows(&mut self, ui: &Ui) {
        let count = std::mem::take(&mut self.hidden_rows) as f32;
        if count > 0.0 {
            let spacing = row_spacing(ui);
            ui.dummy([0.0, count * (self.row_height + spacing) - spacing]);
        }
    }

    fn draw_object(
        &mut self,
        ui: &Ui,
        ctx: &mut EditorContext,
        object: EngineObject,
        actions: &mut Vec<Action>,
    ) {
        if self.rename.as_ref().is_some_and(|rename| rename.object == object) {
            self.end_hidden_rows(ui);
            self.draw_rename(ui, ctx);
            ui.indent();
            for child in ctx.scene.children(object) {
                self.draw_object(ui, ctx, child, actions);
            }
            ui.unindent();
            return;
        }

        let searching = !self.search.is_empty();
        let is_leaf = searching || ctx.scene.transform(object).children().is_empty();
        if is_leaf && self.skip_row(ui) {
            return;
        }
        self.end_hidden_rows(ui);
        let children = if searching { Vec::new() } else { ctx.scene.children(object) };
        let name = ctx.scene.name(object).to_string();
        let mut flags = TreeNodeFlags::OPEN_ON_ARROW
            | TreeNodeFlags::OPEN_ON_DOUBLE_CLICK
            | TreeNodeFlags::SPAN_AVAIL_WIDTH
            | TreeNodeFlags::FRAME_PADDING
            | TreeNodeFlags::DEFAULT_OPEN;
        flags.set(TreeNodeFlags::LEAF, children.is_empty());

        let text_color = if ctx.scene.is_active(object) {
            // a copy of a prefab has another color, as in Unity
            match copy_with(ctx.scene, object) {
                Some(_) => style::get().icons.blue.array(),
                None => ui.style_color(StyleColor::Text),
            }
        } else {
            ui.style_color(StyleColor::TextDisabled)
        };
        // names are unique and stay the same after an undo, unlike ids
        let id = format!("object{name}");
        let padding = unsafe { ui.style() }.frame_padding[0];
        let text_x = ui.cursor_screen_pos()[0] + ui.current_font_size() + padding * 2.0;
        let label = format!("{}{}", icons::label_space(ui), visual(&name));
        let hover = motion::id(&id);
        let selected = *ctx.selection == Selection::Object(object);
        widgets::row_back(ui, hover, selected, ui.frame_height());
        let node = {
            let _clear = widgets::no_row_colors(ui);
            let _color = ui.push_style_color(StyleColor::Text, text_color);
            ui.tree_node_config(id.as_str()).label::<&str, &str>(&label).flags(flags).push()
        };
        self.row_height = ui.item_rect_size()[1];
        motion::track(ui, hover, ui.is_item_hovered());
        let alpha = if ctx.scene.is_active(object) { 1.0 } else { 0.4 };
        icons::draw_at(ui, icon_of(ctx, object), text_x, alpha);

        // select on release, so a drag does not change the selection
        if ui.is_item_hovered()
            && !ui.is_item_toggled_open()
            && (ui.is_mouse_released(MouseButton::Left) || ui.is_mouse_clicked(MouseButton::Right))
        {
            *ctx.selection = Selection::Object(object);
        }
        if ui.is_item_hovered() && ui.is_mouse_double_clicked(MouseButton::Left) {
            *ctx.selection = Selection::Object(object);
            actions.push(Action::Focus);
        }
        if let Some(tooltip) = ui.drag_drop_source_config(PAYLOAD).begin_payload(object) {
            ui.text(visual(&name));
            tooltip.end();
        }
        if let Some(dragged) = accept_object(ui)
            && dragged != object
        {
            actions.push(Action::SetParent(dragged, Some(object)));
        }
        match accept_asset(ui, ctx.assets) {
            Some((key, AssetKind::Model)) => actions.push(Action::AddModel(key, Some(object))),
            Some((key, AssetKind::Prefab)) => {
                actions.push(Action::AddPrefab(key, Some(object)));
            }
            Some((key, AssetKind::Texture)) => {
                actions.push(Action::CreateSprite(Some(key), Some(object)));
            }
            Some((key, AssetKind::Sound)) => ctx.set_sound(object, &key),
            Some((key, AssetKind::Script | AssetKind::LuaScript | AssetKind::CSharpScript)) => {
                ctx.add_script(object, &key)
            }
            _ => {}
        }
        let menu = menu_style(ui);
        if let Some(_popup) = ui.begin_popup_context_item() {
            let parent = ctx.scene.transform(object).parent();
            let has_parent = matches!(parent, Some(Parent::Object(_)));
            draw_context_menu(ui, object, has_parent, actions);
        }
        drop(menu);

        if let Some(node) = node {
            for child in children {
                self.draw_object(ui, ctx, child, actions);
            }
            node.pop();
        }
    }

    fn draw_rename(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        let Some(rename) = &mut self.rename else { return };
        if rename.focus {
            ui.set_keyboard_focus_here();
        }
        ui.set_next_item_width(-1.0);
        text_box(ui, &mut rename.name, |ui, name| {
            ui.input_text("##rename", name).auto_select_all(true).build()
        });
        // Escape puts the old name back in the box, so it changes nothing
        if ui.is_item_deactivated() {
            ctx.scene.rename(rename.object, &rename.name);
            self.rename = None;
            return;
        }
        rename.focus = false;
    }

    /// The space below the tree: drop here to un-parent, right click to create.
    fn draw_empty_space(&mut self, ui: &Ui, ctx: &mut EditorContext, actions: &mut Vec<Action>) {
        let [width, height] = ui.content_region_avail();
        if ui.invisible_button("empty space", [width.max(1.0), height.max(40.0)]) {
            *ctx.selection = Selection::None;
        }
        if let Some(dragged) = accept_object(ui) {
            actions.push(Action::SetParent(dragged, None));
        }
        match accept_asset(ui, ctx.assets) {
            Some((key, AssetKind::Model)) => actions.push(Action::AddModel(key, None)),
            Some((key, AssetKind::Prefab)) => actions.push(Action::AddPrefab(key, None)),
            Some((key, AssetKind::Texture)) => {
                actions.push(Action::CreateSprite(Some(key), None));
            }
            Some((key, AssetKind::Sound)) => actions.push(Action::CreateSound(Some(key), None)),
            _ => {}
        }
        let _menu = menu_style(ui);
        if let Some(_popup) = ui.begin_popup_context_item() {
            ctx.draw_create_menu(ui, None);
        }
    }

    fn handle_shortcuts(&self, ui: &Ui, ctx: &EditorContext, actions: &mut Vec<Action>) {
        let input = &ctx.engine.input;
        if ui.io().want_text_input || !ctx.engine.mouse.is_cursor_visible() {
            return;
        }
        // these keys are for the game, for the camera or for a file
        let for_game = ctx.game.focused && ctx.scene.is_playing();
        if for_game || ctx.camera.is_active() || ctx.files.has_keys {
            return;
        }
        if input.is_key_pressed(KeyCode::F) && !input.is_key_down(KeyCode::LeftControl) {
            actions.push(Action::Focus);
        }
        let Some(object) = ctx.selection.object() else { return };
        if input.is_key_pressed(KeyCode::Delete) {
            actions.push(Action::Delete(object));
        } else if input.is_key_pressed(KeyCode::F2) {
            actions.push(Action::Rename(object));
        } else if input.is_key_down(KeyCode::LeftControl) && input.is_key_pressed(KeyCode::D) {
            actions.push(Action::Duplicate(object));
        }
    }

    fn apply(&mut self, action: Action, ctx: &mut EditorContext) {
        match action {
            Action::Create(primitive, parent) => ctx.create_object(primitive, Some(parent)),
            Action::CreateSprite(picture, parent) => ctx.create_sprite(picture.as_deref(), parent),
            Action::CreateSound(key, parent) => ctx.create_sound(key.as_deref(), parent),
            Action::CreateLight(kind, parent) => ctx.create_light(kind, Some(parent)),
            Action::CreateEffect(effect, parent) => ctx.create_effect(effect, Some(parent)),
            Action::CreateCamera(kind, parent) => ctx.create_camera(kind, Some(parent)),
            Action::CreateUi(kind, parent) => ctx.create_ui(kind, Some(parent)),
            Action::Rename(object) => {
                let name = ctx.scene.name(object).to_string();
                self.rename = Some(Rename { object, name, focus: true });
            }
            Action::Duplicate(object) => ctx.duplicate(object),
            Action::Delete(object) => ctx.delete(object),
            Action::Move(object, step) => ctx.move_child(object, step),
            Action::SetParent(object, parent) => ctx.scene.set_parent(object, parent),
            Action::AddModel(key, parent) => ctx.add_model(&key, parent),
            Action::AddPrefab(key, parent) => ctx.add_prefab(&key, parent),
            Action::CreatePrefab(object) => {
                ctx.requests.push(Request::NewPrefab(Some(object), String::new()));
            }
            Action::Focus => ctx.focus_selection(),
        }
    }
}

/// Rows of the same height without space between them.
fn row_style(ui: &Ui) -> [StyleStackToken<'_>; 2] {
    let height = px(style::get().panels.row);
    let padding = ((height - ui.current_font_size()) / 2.0).max(0.0).floor();
    [
        ui.push_style_var(StyleVar::FramePadding([px(4.0), padding])),
        ui.push_style_var(StyleVar::ItemSpacing([px(6.0), 0.0])),
    ]
}

/// A menu in the list has the normal space between its lines.
fn menu_style(ui: &Ui) -> StyleStackToken<'_> {
    ui.push_style_var(StyleVar::ItemSpacing(style::get().sizes.spacing.map(px)))
}

fn row_spacing(ui: &Ui) -> f32 {
    unsafe { ui.style() }.item_spacing[1]
}

fn draw_context_menu(ui: &Ui, object: EngineObject, has_parent: bool, actions: &mut Vec<Action>) {
    if ui.menu_item_config("Rename").shortcut("F2").build() {
        actions.push(Action::Rename(object));
    }
    if ui.menu_item_config("Duplicate").shortcut("Ctrl+D").build() {
        actions.push(Action::Duplicate(object));
    }
    if ui.menu_item_config("Delete").shortcut("Del").build() {
        actions.push(Action::Delete(object));
    }
    ui.separator();
    if ui.menu_item("Create Prefab") {
        actions.push(Action::CreatePrefab(object));
    }
    if has_parent {
        ui.separator();
        for (label, step) in [("Move Up", -1), ("Move Down", 1)] {
            if ui.menu_item(label) {
                actions.push(Action::Move(object, step));
            }
        }
    }
    ui.separator();
    if ui.menu_item("Create Empty Child") {
        actions.push(Action::Create(None, object));
    }
    if let Some(_menu) = ui.begin_menu("3D Object") {
        for primitive in Primitive::ALL {
            if ui.menu_item(primitive.name()) {
                actions.push(Action::Create(Some(primitive), object));
            }
        }
    }
    if let Some(_menu) = ui.begin_menu("2D Object")
        && ui.menu_item("Sprite")
    {
        actions.push(Action::CreateSprite(None, Some(object)));
    }
    if let Some(kind) = draw_light_menu(ui) {
        actions.push(Action::CreateLight(kind, object));
    }
    if ui.menu_item("Audio Source") {
        actions.push(Action::CreateSound(None, Some(object)));
    }
    if let Some(effect) = draw_effects_menu(ui) {
        actions.push(Action::CreateEffect(effect, object));
    }
    if let Some(kind) = draw_camera_menu(ui) {
        actions.push(Action::CreateCamera(kind, object));
    }
    if let Some(kind) = UiKind::draw_menu(ui) {
        actions.push(Action::CreateUi(kind, object));
    }
}

/// Models are blue, as in Unity.
pub(super) fn icon_of(ctx: &EditorContext, object: EngineObject) -> Icon {
    if ctx.scene.get_component::<PrefabLink>(object).is_some() {
        return Icon::Prefab;
    }
    if ctx.scene.get_component::<RectTransform>(object).is_some() {
        return if ctx.scene.get_component::<UiButton>(object).is_some() {
            Icon::UiButton
        } else if ctx.scene.get_component::<UiLayout>(object).is_some() {
            Icon::UiLayout
        } else if ctx.scene.get_component::<UiText>(object).is_some() {
            Icon::UiText
        } else if ctx.scene.get_component::<UiImage>(object).is_some() {
            Icon::Texture
        } else {
            Icon::Rect
        };
    }
    if ctx.scene.get_component::<SpriteRender>(object).is_some() {
        return Icon::Texture;
    }
    if ctx.scene.get_component::<ViewCamera>(object).is_some() {
        return Icon::Camera;
    }
    let lamp = ctx.scene.get_component::<Lamp>(object).map(|lamp| lamp.kind);
    match ctx.scene.get_component::<Mesh>(object).map(Mesh::source) {
        None if lamp == Some(LampKind::Sun) => Icon::Light,
        None if lamp.is_some() => Icon::Lamp,
        None if ctx.scene.get_component::<ParticleSystem>(object).is_some() => Icon::Particles,
        None if ctx.scene.get_component::<ReflectionProbe>(object).is_some() => {
            Icon::ReflectionProbe
        }
        None if ctx.scene.get_component::<EffectPlayer>(object).is_some() => Icon::Effect,
        None if ctx.scene.get_component::<AudioSource>(object).is_some() => Icon::Sound,
        Some(MeshSource::Model { .. }) => Icon::Model,
        Some(_) => Icon::Cube,
        None => Icon::Empty,
    }
}

/// The object that was dropped on the last item.
pub(super) fn accept_object(ui: &Ui) -> Option<EngineObject> {
    let target = ui.drag_drop_target()?;
    let payload = target.accept_payload::<EngineObject, _>(PAYLOAD, DragDropFlags::empty())?;
    payload.ok().map(|payload| payload.data)
}

impl EditorPanel for HierarchyPanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        let mut actions = Vec::new();
        self.handle_shortcuts(ui, ctx, &mut actions);

        if let Some(_window) = ui.window(icons::title(symbols::HIERARCHY, "Hierarchy")).begin() {
            self.draw_toolbar(ui, ctx);
            let _rows = row_style(ui);
            if self.search.is_empty() {
                let roots: Vec<_> = ctx
                    .scene
                    .roots()
                    .map(|(object, t)| (object, t.children().is_empty()))
                    .collect();
                let renamed = self.rename.as_ref().map(|rename| rename.object);
                for (object, is_leaf) in roots {
                    if !is_leaf || renamed == Some(object) || !self.skip_row(ui) {
                        self.draw_object(ui, ctx, object, &mut actions);
                    }
                }
            } else {
                let search = self.search.to_lowercase();
                for object in ctx.scene.objects() {
                    if ctx.scene.name(object).to_lowercase().contains(&search) {
                        self.draw_object(ui, ctx, object, &mut actions);
                    }
                }
            }
            self.end_hidden_rows(ui);
            self.draw_empty_space(ui, ctx, &mut actions);
        }

        for action in actions {
            self.apply(action, ctx);
        }
        // a script may have destroyed it
        if self.rename.as_ref().is_some_and(|rename| !ctx.scene.contains(rename.object)) {
            self.rename = None;
        }
    }
}
