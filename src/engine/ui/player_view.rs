use glam::{Vec2, Vec4};
use imgui::{MouseButton, Ui};

use super::components::Rect;
use super::game_ui::ui_screens;
use super::painter::Painter;
use super::{GameUi, Layer, UiFrame};
use crate::EngineContext;
use crate::assets::AssetLibrary;
use crate::core::KeyCode;
use crate::ecs::Scene;
use crate::input::Mouse;

/// Where the picture of the game is on the screen.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub corner: Vec2,
    pub size: Vec2,
    pub layer: Layer,
    pub hovered: bool,
    /// The keys are for the game.
    pub focused: bool,
    /// The game takes the mouse while there is no button to click.
    pub lock_mouse: bool,
}

/// What the player sees on top of the picture, and who has the mouse.
/// The Game tab and the finished game both use it, so they work the same way.
#[derive(Default)]
pub struct PlayerView {
    ui: GameUi,
    /// The mouse is free because there is a button to click.
    freed_for_button: bool,
}

impl PlayerView {
    /// Call it when the game starts.
    pub fn start(&mut self, mouse: &mut Mouse, lock_mouse: bool) {
        *self = Self::default();
        if lock_mouse {
            mouse.hide_cursor();
        } else {
            mouse.show_cursor();
        }
    }

    pub fn draw(
        &mut self,
        ui: &Ui,
        scene: &mut Scene,
        ctx: &mut EngineContext,
        assets: &mut AssetLibrary,
        view: View,
    ) -> UiFrame {
        let mouse = (view.hovered && ctx.mouse.is_cursor_visible()).then(|| ui.io().mouse_pos);
        let frame = self.ui.draw(ui, scene, ctx, assets, view, mouse.map(Vec2::from));
        if !scene.is_playing() {
            self.freed_for_button = false;
            return frame;
        }
        if !ctx.mouse.is_cursor_visible() {
            for screen in ui_screens(scene, view) {
                draw_crosshair(ui, view.layer, screen);
            }
        }
        if view.lock_mouse {
            self.update_lock(ui, ctx, view, frame);
        } else if view.focused && ctx.input.is_key_pressed(KeyCode::Escape) {
            ctx.mouse.show_cursor();
        }
        frame
    }

    fn update_lock(&mut self, ui: &Ui, ctx: &mut EngineContext, view: View, frame: UiFrame) {
        let mouse = &mut ctx.mouse;
        if frame.has_button {
            if !mouse.is_cursor_visible() {
                mouse.show_cursor();
                self.freed_for_button = true;
            }
            return;
        }
        if std::mem::take(&mut self.freed_for_button) {
            // the menu is closed
            mouse.hide_cursor();
        } else if !mouse.is_cursor_visible() {
            if view.focused && ctx.input.is_key_pressed(KeyCode::Escape) {
                mouse.show_cursor();
            }
        } else if view.hovered && ui.is_mouse_clicked(MouseButton::Left) {
            mouse.hide_cursor();
        }
    }
}

fn draw_crosshair(ui: &Ui, layer: Layer, screen: Rect) {
    let painter = Painter::new(ui, layer);
    let center = ((screen.min + screen.max) / 2.0).floor();
    for arm in [Vec2::new(7.0, 1.0), Vec2::new(1.0, 7.0)] {
        let rect = Rect { min: center - arm, max: center + arm };
        painter.rect(rect, Vec4::new(1.0, 1.0, 1.0, 0.8), 0.0);
    }
}
