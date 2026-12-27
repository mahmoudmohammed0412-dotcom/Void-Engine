use std::any::TypeId;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use glam::{Vec2, Vec4, Vec4Swizzles};
use imgui::{MouseButton, Ui};

use super::arrange::{arrange, needs_arranging};
use super::components::Rect;
use super::navigation::{Navigation, Wish, first, next};
use super::painter::Painter;
use super::{ButtonAction, RectTransform, UiButton, UiImage, UiText, View};
use crate::EngineContext;
use crate::assets::AssetLibrary;
use crate::camera::CameraOutput;
use crate::component::{Component, Parent};
use crate::ecs::{EngineObject, Scene};
use crate::texture::Texture;
use crate::view::{ScreenArea, screen_areas};

/// The screen that the sizes are made for.
const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);
const HOVERED: f32 = 1.15;
const PRESSED: f32 = 0.8;
/// The line around the selected button.
const FRAME_WIDTH: f32 = 3.0;
const FRAME_COLOR: Vec4 = Vec4::new(1.0, 1.0, 1.0, 0.9);

/// How much bigger the elements are than on a screen of 1280 x 720.
pub fn scale_of(size: Vec2) -> f32 {
    (size / SCREEN).min_element()
}

/// What the UI found in this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct UiFrame {
    /// The highest element under the mouse.
    pub pointed: Option<EngineObject>,
    pub has_button: bool,
    /// How much bigger the elements are where the mouse is.
    pub scale: f32,
}

/// The part of the screen where one camera shows the UI.
struct UiArea {
    screen: Rect,
    scale: f32,
    output: CameraOutput,
}

/// The one on top last.
fn ui_areas(scene: &Scene, view: View) -> Vec<UiArea> {
    let with_ui = screen_areas(scene).into_iter().filter(|area| area.output.show_ui);
    let place = |area: ScreenArea| {
        let min = view.corner + area.corner * view.size;
        let size = area.size * view.size;
        let scale = scale_of(size) * area.output.ui_scale.max(0.0);
        UiArea { screen: Rect { min, max: min + size }, scale, output: area.output }
    };
    with_ui.map(place).collect()
}

/// Every part of the screen that has the UI.
pub(super) fn ui_screens(scene: &Scene, view: View) -> impl Iterator<Item = Rect> {
    ui_areas(scene, view).into_iter().map(|area| area.screen)
}

/// Draws the objects that have a RectTransform, and finds the clicks on the buttons.
#[derive(Default)]
pub struct GameUi {
    pressed: Option<EngineObject>,
    navigation: Navigation,
    last_mouse: Option<Vec2>,
    /// None is a picture that can not be read, so it is not tried again in every frame.
    textures: HashMap<String, Option<Rc<Texture>>>,
}

/// The component, when it is switched on.
pub(super) fn active<T: Component>(scene: &Scene, object: EngineObject) -> Option<&T> {
    let component = scene.get_component::<T>(object)?;
    scene.is_component_active(object, TypeId::of::<T>()).then_some(component)
}

/// `arranged` has the places that a layout above gave.
fn add_elements(
    scene: &Scene,
    object: EngineObject,
    parent: Rect,
    scale: f32,
    used: &HashSet<EngineObject>,
    arranged: &mut HashMap<EngineObject, Rect>,
    elements: &mut Vec<(EngineObject, Rect)>,
) {
    // an object that is not active also hides everything below it
    if !used.contains(&object) || !scene.is_active(object) {
        return;
    }
    let mut rect = parent;
    if let Some(transform) = active::<RectTransform>(scene, object) {
        if !arranged.contains_key(&object) && needs_arranging(scene, object, transform) {
            arranged.extend(arrange(scene, object, transform, parent, scale, used));
        }
        rect = arranged.remove(&object).unwrap_or_else(|| transform.place(parent, scale));
        elements.push((object, rect));
    }
    for child in scene.children(object) {
        add_elements(scene, child, rect, scale, used, arranged, elements);
    }
}

/// The elements that show, the highest one last.
fn elements(scene: &Scene, area: &UiArea) -> Vec<(EngineObject, Rect)> {
    // the elements and everything above them, because most objects are no UI
    let mut used = HashSet::new();
    let mut roots = BTreeSet::new();
    for (element, _) in scene.components_of::<RectTransform>() {
        let mut object = element;
        while used.insert(object) {
            let Some(Parent::Object(parent)) = scene.transform(object).parent() else {
                roots.insert(object);
                break;
            };
            object = parent;
        }
    }
    let (mut elements, mut arranged) = (Vec::new(), HashMap::new());
    for object in roots {
        let (screen, scale) = (area.screen, area.scale);
        add_elements(scene, object, screen, scale, &used, &mut arranged, &mut elements);
    }
    elements.retain(|(object, _)| area.output.sees_layer(scene.layer(*object)));
    elements
}

/// Where an element is on the screen. None when it is hidden.
pub fn rect_of(scene: &Scene, view: View, object: EngineObject) -> Option<Rect> {
    ui_areas(scene, view).iter().rev().find_map(|area| {
        let elements = elements(scene, area);
        elements.into_iter().find(|(other, _)| *other == object).map(|(_, rect)| rect)
    })
}

/// The button itself, or the one that the element is a part of.
fn button_of(scene: &Scene, object: EngineObject) -> Option<EngineObject> {
    if active::<UiButton>(scene, object).is_some() {
        return Some(object);
    }
    match scene.transform(object).parent() {
        Some(Parent::Object(parent)) => button_of(scene, parent),
        _ => None,
    }
}

/// An element that shows nothing lets the mouse through.
fn is_solid(scene: &Scene, object: EngineObject) -> bool {
    active::<UiImage>(scene, object).is_some_and(|image| image.color.w > 0.0)
        || active::<UiText>(scene, object).is_some_and(|text| !text.text.is_empty())
        || active::<UiButton>(scene, object).is_some()
}

/// The buttons that the arrow keys and gamepads can select.
fn buttons(
    scene: &Scene,
    areas: &[(UiArea, Vec<(EngineObject, Rect)>)],
) -> Vec<(EngineObject, Rect)> {
    let mut buttons: Vec<(EngineObject, Rect)> = Vec::new();
    for &(object, rect) in areas.iter().flat_map(|(_, elements)| elements) {
        let can_select = active::<UiButton>(scene, object).is_some_and(|button| button.navigation);
        // in a split screen the same button can show twice
        if can_select && !buttons.iter().any(|(other, _)| *other == object) {
            buttons.push((object, rect));
        }
    }
    buttons
}

/// Moves the selection, and returns the button that is clicked with it. A movement starts at
/// `hovered` when nothing is selected.
fn navigate(
    scene: &mut Scene,
    buttons: &[(EngineObject, Rect)],
    hovered: Option<EngineObject>,
    wish: Wish,
) -> Option<EngineObject> {
    let place = |object: Option<EngineObject>| {
        buttons.iter().find(|(other, _)| Some(*other) == object).copied()
    };
    let old = scene.selected_or_lost();
    let mut selected = place(old).map(|(object, _)| object);
    if old.is_some() && selected.is_none() {
        // another page of the menu shows now, and the click was for the last one
        scene.select_button(first(buttons));
        return None;
    }
    if let Some(step) = wish.step {
        selected = match place(selected.or(hovered)) {
            Some(from) => next(buttons, from, step).or(Some(from.0)),
            None => first(buttons),
        };
    }
    scene.select_button(selected);
    selected.filter(|_| wish.clicks)
}

impl GameUi {
    /// `mouse` is None when the mouse is not for the game.
    /// The buttons only work when the scene plays.
    pub fn draw(
        &mut self,
        ui: &Ui,
        scene: &mut Scene,
        ctx: &mut EngineContext,
        assets: &mut AssetLibrary,
        view: View,
        mouse: Option<Vec2>,
    ) -> UiFrame {
        let mut frame = UiFrame::default();
        let areas: Vec<_> = ui_areas(scene, view)
            .into_iter()
            .map(|area| {
                let elements = elements(scene, &area);
                (area, elements)
            })
            .collect();
        for (area, elements) in &areas {
            let is_button =
                |(object, _): &(EngineObject, Rect)| active::<UiButton>(scene, *object).is_some();
            frame.has_button |= elements.iter().any(is_button);
            let Some(mouse) = mouse.filter(|mouse| area.screen.contains(*mouse)) else { continue };
            let hit = |(object, rect): &&(EngineObject, Rect)| {
                rect.contains(mouse) && is_solid(scene, *object)
            };
            // the last area is on top
            if let Some((object, _)) = elements.iter().rev().find(hit) {
                (frame.pointed, frame.scale) = (Some(*object), area.scale);
            }
        }
        let pointed = frame.pointed;

        let mut hovered = None;
        let mut holds = false;
        if scene.is_playing() {
            hovered = pointed.and_then(|object| button_of(scene, object));
            let moved = mouse.is_some() && self.last_mouse.is_some() && mouse != self.last_mouse;
            self.last_mouse = mouse;
            if moved || mouse.is_some() && ui.is_mouse_clicked(MouseButton::Left) {
                scene.select_button(None);
            }
            // the keys are for the game
            let wish = if view.focused { self.navigation.read(ctx) } else { Wish::default() };
            holds = wish.holds;
            let buttons = buttons(scene, &areas);
            if let Some(button) = navigate(scene, &buttons, hovered, wish) {
                click(scene, ctx, button);
            }
            if ui.is_mouse_clicked(MouseButton::Left) {
                self.pressed = hovered;
            }
            if !ui.is_mouse_down(MouseButton::Left)
                && let Some(pressed) = self.pressed.take()
                && hovered == Some(pressed)
            {
                click(scene, ctx, pressed);
            }
        } else {
            self.pressed = None;
        }

        let selected = scene.selected_button().filter(|_| scene.is_playing());
        let painter = Painter::new(ui, view.layer);
        for (area, elements) in &areas {
            painter.clip(area.screen, || {
                for &(object, rect) in elements {
                    let light = match hovered == Some(object) {
                        // the mouse still lies on another one
                        _ if selected == Some(object) => {
                            if holds {
                                PRESSED
                            } else {
                                HOVERED
                            }
                        }
                        _ if selected.is_some() => 1.0,
                        true if self.pressed == hovered => PRESSED,
                        true if self.pressed.is_none() => HOVERED,
                        _ => 1.0,
                    };
                    self.draw_element(&painter, scene, assets, object, rect, area.scale, light);
                    if selected == Some(object) {
                        draw_frame(&painter, scene, object, rect, area.scale);
                    }
                }
            });
        }
        frame
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_element(
        &mut self,
        painter: &Painter,
        scene: &Scene,
        assets: &mut AssetLibrary,
        object: EngineObject,
        rect: Rect,
        scale: f32,
        light: f32,
    ) {
        if let Some(image) = active::<UiImage>(scene, object) {
            let color: Vec4 = (image.color.xyz() * light).extend(image.color.w);
            let rounding = image.rounding.max(0.0) * scale;
            let texture = image.texture.as_deref().and_then(|key| self.texture(assets, key));
            let mut shown = rect;
            shown.max.x = rect.min.x + rect.size().x * image.fill.clamp(0.0, 1.0);
            painter.clip(shown, || match texture {
                Some(texture) => painter.image(rect, texture.id(), color, rounding),
                None => painter.rect(rect, color, rounding),
            });
        }
        if let Some(text) = active::<UiText>(scene, object) {
            let size = text.size.clamp(1.0, 1000.0) * scale;
            let shadow = text.shadow.then_some((size * 0.06).max(1.0));
            painter.text(rect, &text.text, size, text.color, text.align, shadow);
        }
    }

    fn texture(&mut self, assets: &mut AssetLibrary, key: &str) -> Option<Rc<Texture>> {
        if !self.textures.contains_key(key) {
            let texture = assets.texture(key).inspect_err(|e| report!(Error, "{e}")).ok();
            self.textures.insert(key.to_string(), texture);
        }
        self.textures.get(key).cloned().flatten()
    }
}

fn draw_frame(painter: &Painter, scene: &Scene, object: EngineObject, rect: Rect, scale: f32) {
    let width = (FRAME_WIDTH * scale).max(1.0);
    let image = active::<UiImage>(scene, object);
    let rounding = image.map_or(0.0, |image| image.rounding.max(0.0) * scale) + width;
    let around = Rect { min: rect.min - width, max: rect.max + width };
    painter.frame(around, FRAME_COLOR, rounding, width);
}

/// The scripts hear about it in the next frame.
fn click(scene: &mut Scene, ctx: &mut EngineContext, button: EngineObject) {
    let action = active::<UiButton>(scene, button).map(|button| button.action.clone());
    scene.add_click(button);
    match action {
        Some(ButtonAction::LoadScene(scene)) => ctx.load_scene(&scene),
        Some(ButtonAction::Quit) => ctx.quit_game(),
        Some(ButtonAction::None) | None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Layout, ViewCamera};
    use crate::ui::{Anchor, Layer};

    #[test]
    fn keys_select_and_click_buttons() {
        let mut scene = Scene::empty(1.0);
        let mut add = |y: f32| {
            let object = scene.create_engine_object(&format!("button {y}"));
            let min = Vec2::new(0.0, y);
            (object, Rect { min, max: min + Vec2::splat(40.0) })
        };
        let [play, quit, back] = [add(0.0), add(50.0), add(20.0)];
        let menu = [play, quit];
        let down = Wish { step: Some(Vec2::Y), ..Default::default() };
        let enter = Wish { clicks: true, holds: true, ..Default::default() };
        // nothing is selected yet, so the key is for the game
        assert_eq!(navigate(&mut scene, &menu, None, enter), None);
        assert_eq!(scene.selected_button(), None);
        navigate(&mut scene, &menu, None, down);
        assert_eq!(scene.selected_button(), Some(play.0));
        navigate(&mut scene, &menu, None, down);
        assert_eq!(navigate(&mut scene, &menu, None, enter), Some(quit.0));
        // the next page of the menu starts at its first button, without a click
        assert_eq!(navigate(&mut scene, &[back], None, enter), None);
        assert_eq!(scene.selected_button(), Some(back.0));
        assert_eq!(navigate(&mut scene, &[], None, enter), None);
        assert_eq!(scene.selected_button(), None);
        // it goes on from the mouse
        navigate(&mut scene, &menu, Some(play.0), down);
        assert_eq!(scene.selected_button(), Some(quit.0));
        // a script can select one, and it can be destroyed
        scene.select_button(Some(play.0));
        assert_eq!(navigate(&mut scene, &menu, None, enter), Some(play.0));
        scene.destroy_engine_object(play.0);
        assert_eq!(scene.selected_button(), None);
    }

    #[test]
    fn each_camera_shows_the_ui_of_its_layers() {
        let mut scene = Scene::empty(1.0);
        let mut add = |name: &str, layer| {
            let object = scene.create_engine_object(name);
            let rect = RectTransform::new(Anchor::TopLeft, Vec2::ZERO, Vec2::splat(100.0));
            scene.add_component(object, rect);
            scene.set_layer(object, layer);
            object
        };
        let [both, second] = [add("both", 0), add("second", 2)];
        let right = scene.create_engine_object("right");
        let mut camera = ViewCamera::default();
        camera.output.set_layout(Layout::RightHalf);
        (camera.output.show_ui, camera.output.ui_scale) = (true, 2.0);
        scene.add_component(right, camera);
        scene.camera.output.set_layout(Layout::LeftHalf);
        scene.camera.output.layers = !(1 << 2);

        let view = View {
            corner: Vec2::ZERO,
            size: SCREEN,
            layer: Layer::Window,
            hovered: true,
            focused: true,
            lock_mouse: false,
        };
        let areas = ui_areas(&scene, view);
        let shown: Vec<_> = areas.iter().map(|area| elements(&scene, area)).collect();
        assert_eq!(shown[0].len(), 1);
        assert_eq!(shown[1].iter().map(|(object, _)| *object).collect::<Vec<_>>(), [both, second]);
        // half of the width is half of the size, and the second one is twice as big
        assert_eq!((shown[0][0].1.size(), areas[0].scale), (Vec2::splat(50.0), 0.5));
        assert_eq!(shown[1][0].1.size(), Vec2::splat(100.0));
        assert_eq!(rect_of(&scene, view, second).unwrap().min, Vec2::new(640.0, 0.0));

        scene.get_component_mut::<ViewCamera>(right).unwrap().output.show_ui = false;
        assert!(rect_of(&scene, view, second).is_none());
    }
}
