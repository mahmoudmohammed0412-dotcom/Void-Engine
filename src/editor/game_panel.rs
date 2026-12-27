use glam::Vec2;
use imgui::{MouseButton, StyleVar, Ui, WindowFlags, sys};

use super::icons;
use super::style::{self, px};
use super::viewport::show_picture;
use super::{EditorContext, EditorPanel, Selection};
use VOID::component::Parent;
use VOID::ecs::EngineObject;
use VOID::imgui::symbols;
use VOID::ui::{Layer, PlayerView, Rect, RectTransform, UiFrame, View, is_arranged, rect_of};
use VOID::view::{GameView, screen_areas};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Scene,
    Game,
}

/// How the Game tab uses the mouse and the keys.
pub(super) struct GameState {
    /// Play hides the mouse and gives it to the game.
    pub lock_mouse: bool,
    /// The game gets the mouse and the keys only while its tab has the focus.
    pub focused: bool,
    /// Comes to the front in the next frame.
    pub open: Option<Tab>,
}

impl Default for GameState {
    fn default() -> Self {
        Self { lock_mouse: true, focused: false, open: Some(Tab::Scene) }
    }
}

impl GameState {
    /// Call it before the window of this tab.
    pub fn open_if_asked(&mut self, tab: Tab) {
        if self.open.take_if(|open| *open == tab).is_some() {
            // also brings a tab to the front
            unsafe { sys::igSetNextWindowFocus() };
        }
    }
}

/// What the player sees, through the camera of the scene.
#[derive(Default)]
pub(super) struct GamePanel {
    game: GameView,
    player: PlayerView,
    was_playing: bool,
    drag: Option<Drag>,
}

/// The mouse moves an element.
struct Drag {
    object: EngineObject,
    /// Where the element was.
    position: Vec2,
    /// Where the mouse was.
    start: Vec2,
    scale: f32,
    /// The neighbor in a layout that it changed places with.
    passed: Option<EngineObject>,
}

impl Drag {
    /// The place of an arranged element is its place among the children.
    fn swap(&mut self, ctx: &mut EditorContext, view: View, mouse: Vec2) {
        let Some(Parent::Object(parent)) = ctx.scene.transform(self.object).parent() else {
            return;
        };
        let children = ctx.scene.children(parent);
        let under = children.iter().position(|child| {
            is_arranged(ctx.scene, *child)
                && rect_of(ctx.scene, view, *child).is_some_and(|rect| rect.contains(mouse))
        });
        let neighbor = under.map(|index| children[index]).filter(|child| *child != self.object);
        // a bigger one can still be under the mouse after the change
        if neighbor != self.passed
            && neighbor.is_some()
            && let Some(index) = under
        {
            ctx.scene.set_child_index(self.object, index);
        }
        self.passed = neighbor;
    }
}

impl GamePanel {
    /// While the game is stopped, a click selects an element and a drag moves it.
    fn edit_ui(&mut self, ui: &Ui, ctx: &mut EditorContext, view: View, frame: UiFrame) {
        let mouse = Vec2::from(ui.io().mouse_pos);
        if !ui.is_mouse_down(MouseButton::Left) {
            self.drag = None;
        }
        if view.hovered && ui.is_mouse_clicked(MouseButton::Left) {
            if let Some(object) = frame.pointed {
                *ctx.selection = Selection::Object(object);
                let rect = ctx.scene.get_component::<RectTransform>(object);
                self.drag = rect.map(|rect| Drag {
                    object,
                    position: rect.position,
                    start: mouse,
                    scale: frame.scale.max(0.01),
                    passed: None,
                });
            } else if selected_rect(ctx, view).is_some() {
                *ctx.selection = Selection::None;
            }
        }
        if let Some(drag) = &mut self.drag
            && is_arranged(ctx.scene, drag.object)
        {
            drag.swap(ctx, view, mouse);
        } else if let Some(drag) = &self.drag
            && mouse != drag.start
            && let Some(rect) = ctx.scene.get_component_mut::<RectTransform>(drag.object)
        {
            let moved = (mouse - drag.start) / drag.scale;
            rect.position = (drag.position + Vec2::new(moved.x, -moved.y)).round();
        }
        if let Some(rect) = selected_rect(ctx, view) {
            ui.get_window_draw_list()
                .add_rect(
                    rect.min.to_array(),
                    rect.max.to_array(),
                    style::get().scene.selected.array(),
                )
                .thickness(1.5)
                .build();
        }
    }
}

fn selected_rect(ctx: &EditorContext, view: View) -> Option<Rect> {
    rect_of(ctx.scene, view, ctx.selection.object()?)
}

impl EditorPanel for GamePanel {
    fn render(&mut self, ui: &Ui, ctx: &mut EditorContext) {
        ctx.game.open_if_asked(Tab::Game);
        let padding = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        let flags = WindowFlags::NO_SCROLLBAR
            | WindowFlags::NO_SCROLL_WITH_MOUSE
            // the editor starts with the Scene tab in front
            | WindowFlags::NO_FOCUS_ON_APPEARING;
        let window = ui.window(icons::title(symbols::GAME, "Game")).flags(flags).begin();
        padding.pop();
        let playing = ctx.scene.is_playing();
        // ImGui takes the focus away when a locked mouse clicks, but the mouse is still the game's
        let locked = playing && !ctx.engine.mouse.is_cursor_visible() && !ctx.camera.is_active();
        ctx.game.focused = window.is_some() && (locked || ui.is_window_focused());
        if window.is_none() {
            return;
        }

        let [x, y] = ui.cursor_pos();
        ui.set_cursor_pos([x + px(8.0), y + px(4.0)]);
        ui.checkbox("Lock mouse on Play", &mut ctx.game.lock_mouse);
        ui.same_line();
        ui.text_disabled(match (playing, ctx.engine.mouse.is_cursor_visible()) {
            (false, _) => "Ctrl+P plays and stops",
            (true, true) if ctx.game.lock_mouse => "the mouse is free, Ctrl+P stops",
            (true, true) => "Ctrl+P stops",
            (true, false) => "Esc frees the mouse, Ctrl+P stops",
        });

        let scene = &mut *ctx.scene;
        let picture =
            show_picture(ui, ctx.engine, |engine, size| self.game.draw(scene, engine, size));
        let Some((corner, size)) = picture else { return };
        if screen_areas(ctx.scene).is_empty() {
            let text = "No camera shows here. Add one with GameObject > Camera";
            let place = corner + (size - Vec2::from(ui.calc_text_size(text))) / 2.0;
            let color = ui.style_color(imgui::StyleColor::Text);
            ui.get_window_draw_list().add_text(place.floor().to_array(), color, text);
        }
        // the camera of the Scene tab can have the mouse now
        let free = !ctx.camera.is_active();
        let view = View {
            corner,
            size,
            layer: Layer::Window,
            hovered: ui.is_item_hovered(),
            focused: free && ctx.game.focused,
            lock_mouse: free && ctx.game.lock_mouse,
        };
        if playing != self.was_playing {
            self.was_playing = playing;
            self.player = PlayerView::default();
        }
        let frame = self.player.draw(ui, ctx.scene, ctx.engine, ctx.assets, view);
        if locked && ctx.engine.mouse.is_cursor_visible() {
            // the keys still belong to the game
            ctx.game.open = Some(Tab::Game);
        }
        if !playing {
            self.edit_ui(ui, ctx, view, frame);
        }
    }
}
