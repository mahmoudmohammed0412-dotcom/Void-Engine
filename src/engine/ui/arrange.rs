//! Finds the places of the elements in a UiLayout with Taffy.

use std::collections::{HashMap, HashSet};

use glam::Vec2;
use taffy::TaffyResult;
use taffy::prelude::*;

use super::components::Rect;
use super::game_ui::active;
use super::painter::text_size;
use super::{
    Anchor, CrossAlign, LayoutAlign, RectTransform, UiButton, UiLayout, UiLayoutKind, UiText,
};
use crate::component::Parent;
use crate::ecs::{EngineObject, Scene};

/// An element without a layout of its own.
struct Leaf {
    size: Vec2,
    /// The size comes from the text.
    text: Option<EngineObject>,
}

/// True when the element has the place that a UiLayout above it gives.
pub fn is_arranged(scene: &Scene, object: EngineObject) -> bool {
    let Some(Parent::Object(parent)) = scene.transform(object).parent() else { return false };
    active::<RectTransform>(scene, object).is_some_and(|rect| rect.anchor != Anchor::Stretch)
        && active::<RectTransform>(scene, parent).is_some()
        && active::<UiLayout>(scene, parent).is_some()
}

fn fits_text(scene: &Scene, object: EngineObject, rect: &RectTransform) -> bool {
    rect.fit && active::<UiText>(scene, object).is_some()
}

/// True when the anchor and the size alone do not say where everything is.
pub(super) fn needs_arranging(scene: &Scene, object: EngineObject, rect: &RectTransform) -> bool {
    active::<UiLayout>(scene, object).is_some() || fits_text(scene, object, rect)
}

/// A button keeps some space around its text.
fn text_space(scene: &Scene, object: EngineObject, text: &UiText) -> Vec2 {
    match active::<UiButton>(scene, object) {
        Some(_) => Vec2::new(1.5, 0.8) * text.size,
        None => Vec2::ZERO,
    }
}

fn measure(
    scene: &Scene,
    leaf: &Leaf,
    scale: f32,
    known: Size<Option<f32>>,
    free: Size<AvailableSpace>,
) -> Size<f32> {
    let text = leaf.text.and_then(|object| Some((object, active::<UiText>(scene, object)?)));
    let size = match text {
        Some((object, text)) => {
            let space = text_space(scene, object, text) * scale;
            let width = known.width.unwrap_or(match free.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent => 0.0,
                AvailableSpace::MaxContent => f32::MAX,
            });
            text_size(&text.text, text.size * scale, width - space.x) + space
        }
        None => leaf.size,
    };
    Size { width: known.width.unwrap_or(size.x), height: known.height.unwrap_or(size.y) }
}

fn container_style(layout: &UiLayout, scale: f32) -> Style {
    let (spacing, padding) = (layout.spacing.max(0.0) * scale, layout.padding.max(0.0) * scale);
    let align = match layout.align {
        LayoutAlign::Start => AlignContent::Start,
        LayoutAlign::Center => AlignContent::Center,
        LayoutAlign::End => AlignContent::End,
        LayoutAlign::SpaceBetween => AlignContent::SpaceBetween,
    };
    let cross = match layout.cross_align {
        CrossAlign::Start => AlignItems::Start,
        CrossAlign::Center => AlignItems::Center,
        CrossAlign::End => AlignItems::End,
        CrossAlign::Stretch => AlignItems::Stretch,
    };
    let style = Style {
        gap: length(spacing),
        padding: length(padding),
        justify_content: Some(align),
        align_items: Some(cross),
        ..Default::default()
    };
    if layout.kind != UiLayoutKind::Grid {
        let flex_direction = match layout.kind {
            UiLayoutKind::Row => FlexDirection::Row,
            _ => FlexDirection::Column,
        };
        return Style { display: Display::Flex, flex_direction, ..style };
    }
    let column = match layout.cross_align {
        CrossAlign::Stretch => flex(1.0_f32),
        _ => auto(),
    };
    let columns = layout.columns.clamp(1, UiLayout::MAX_COLUMNS) as usize;
    Style {
        display: Display::Grid,
        grid_template_columns: vec![column; columns],
        align_content: Some(AlignContent::Start),
        justify_items: Some(cross),
        ..style
    }
}

/// The part of the style that says how an element behaves in the layout above it.
fn place_in(parent: &UiLayout, rect: &RectTransform, fit: bool, style: &mut Style) {
    let stretch = parent.cross_align == CrossAlign::Stretch;
    let grow = rect.grow.max(0.0);
    (style.flex_grow, style.flex_shrink) = (grow, if grow > 0.0 { 1.0 } else { 0.0 });
    match parent.kind {
        UiLayoutKind::Row => {
            if stretch {
                style.size.height = auto();
            }
            if grow > 0.0 {
                style.min_size.width = length(0.0_f32);
            } else if fit {
                // a long text breaks instead of leaving the row
                style.flex_shrink = 1.0;
            }
        }
        UiLayoutKind::Column => {
            if stretch {
                style.size.width = auto();
            }
            if grow > 0.0 {
                style.min_size.height = length(0.0_f32);
            }
        }
        UiLayoutKind::Grid => {
            if stretch {
                style.size.width = auto();
            }
        }
    }
}

struct Arranger<'a> {
    scene: &'a Scene,
    scale: f32,
    /// The elements and everything above them.
    used: &'a HashSet<EngineObject>,
    tree: TaffyTree<Leaf>,
    nodes: Vec<(EngineObject, NodeId, Option<NodeId>)>,
}

impl Arranger<'_> {
    fn add(
        &mut self,
        object: EngineObject,
        rect: &RectTransform,
        parent: Option<(&UiLayout, NodeId)>,
    ) -> TaffyResult<NodeId> {
        let scene = self.scene;
        let layout = active::<UiLayout>(scene, object);
        let text = (layout.is_none() && fits_text(scene, object, rect)).then_some(object);
        let size = rect.size.max(Vec2::ZERO) * self.scale;
        let fit = rect.fit && (layout.is_some() || text.is_some());
        let mut style =
            layout.map_or(Style::default(), |layout| container_style(layout, self.scale));
        if !fit {
            style.size = Size { width: length(size.x), height: length(size.y) };
        }
        if let Some((parent, _)) = parent {
            place_in(parent, rect, fit, &mut style);
        }
        let node = match layout {
            Some(_) => self.tree.new_leaf(style)?,
            None => self.tree.new_leaf_with_context(style, Leaf { size, text })?,
        };
        self.nodes.push((object, node, parent.map(|(_, node)| node)));
        if let Some((_, parent)) = parent {
            self.tree.add_child(parent, node)?;
        }
        if let Some(layout) = layout {
            for child in scene.children(object) {
                let shows = self.used.contains(&child) && scene.is_active(child);
                if let Some(rect) = active::<RectTransform>(scene, child)
                    && shows
                    && rect.anchor != Anchor::Stretch
                {
                    self.add(child, rect, Some((layout, node)))?;
                }
            }
        }
        Ok(node)
    }

    fn places(
        mut self,
        object: EngineObject,
        rect: &RectTransform,
        parent: Rect,
    ) -> TaffyResult<Vec<(EngineObject, Rect)>> {
        let root = self.add(object, rect, None)?;
        let free = parent.size().max(Vec2::ZERO);
        if rect.anchor == Anchor::Stretch {
            let mut style = self.tree.style(root)?.clone();
            style.size = Size { width: length(free.x), height: length(free.y) };
            self.tree.set_style(root, style)?;
        }
        let space = Size {
            width: AvailableSpace::Definite(free.x),
            height: AvailableSpace::Definite(free.y),
        };
        let (scene, scale) = (self.scene, self.scale);
        self.tree.compute_layout_with_measure(
            root,
            space,
            |known, free, _, leaf, _| match leaf {
                Some(leaf) => measure(scene, leaf, scale, known, free),
                None => Size::ZERO,
            },
        )?;

        let mut corners: HashMap<NodeId, Vec2> = HashMap::new();
        let mut places = Vec::new();
        for (object, node, above) in self.nodes {
            let found = self.tree.layout(node)?;
            let size = Vec2::new(found.size.width, found.size.height);
            // a parent is always before its children
            let min = match above {
                Some(above) => corners[&above] + Vec2::new(found.location.x, found.location.y),
                None => rect.place_size(parent, size, scale).min,
            };
            corners.insert(node, min);
            places.push((object, Rect { min, max: min + size }));
        }
        Ok(places)
    }
}

/// The places of the element and of everything that its layout arranges.
pub(super) fn arrange(
    scene: &Scene,
    object: EngineObject,
    rect: &RectTransform,
    parent: Rect,
    scale: f32,
    used: &HashSet<EngineObject>,
) -> Vec<(EngineObject, Rect)> {
    let mut tree = TaffyTree::new();
    // half pixels would make a text too narrow for its own size
    tree.disable_rounding();
    let arranger = Arranger { scene, scale, used, tree, nodes: Vec::new() };
    arranger.places(object, rect, parent).unwrap_or_else(|error| {
        report!(Error, "[UiLayout] {}: {error}", scene.name(object));
        Vec::new()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { min: Vec2::ZERO, max: Vec2::new(1000.0, 500.0) };

    struct Menu {
        scene: Scene,
        panel: EngineObject,
    }

    impl Menu {
        fn new(layout: UiLayout, size: Vec2) -> Self {
            let mut scene = Scene::empty(1.0);
            let panel = scene.create_engine_object("panel");
            scene.add_component(panel, RectTransform::new(Anchor::TopLeft, Vec2::ZERO, size));
            scene.add_component(panel, layout);
            Self { scene, panel }
        }

        fn add(&mut self, parent: EngineObject, rect: RectTransform) -> EngineObject {
            let object = self.scene.create_engine_object(&self.scene.unique_name("child"));
            self.scene.set_parent(object, Some(parent));
            self.scene.add_component(object, rect);
            object
        }

        fn add_box(&mut self, x: f32, y: f32) -> EngineObject {
            let rect = RectTransform::new(Anchor::Center, Vec2::splat(9.0), Vec2::new(x, y));
            self.add(self.panel, rect)
        }

        /// x, y, width and height of each element, the panel first.
        fn places(&self, scale: f32) -> Vec<[f32; 4]> {
            let used = self.scene.objects().into_iter().collect();
            let rect = self.scene.get_component::<RectTransform>(self.panel).unwrap();
            let places = arrange(&self.scene, self.panel, rect, SCREEN, scale, &used);
            let numbers = |(_, rect): &(EngineObject, Rect)| {
                [rect.min.x, rect.min.y, rect.size().x, rect.size().y]
            };
            places.iter().map(numbers).collect()
        }
    }

    #[test]
    fn a_column_puts_the_elements_under_each_other() {
        let layout = UiLayout::new(UiLayoutKind::Column, 10.0, 20.0);
        let mut menu = Menu::new(layout, Vec2::new(200.0, 300.0));
        let first = menu.add_box(100.0, 40.0);
        menu.add_box(60.0, 40.0);
        let panel = [0.0, 0.0, 200.0, 300.0];
        assert_eq!(menu.places(1.0), [panel, [50.0, 20.0, 100.0, 40.0], [70.0, 70.0, 60.0, 40.0]]);
        // everything is half as big on a small screen
        assert_eq!(menu.places(0.5)[1], [25.0, 10.0, 50.0, 20.0]);

        menu.scene.set_child_index(first, 9);
        assert_eq!(menu.places(1.0)[1], [70.0, 20.0, 60.0, 40.0]);
        // a hidden one leaves no hole
        menu.scene.set_active(first, false);
        assert_eq!(menu.places(1.0).len(), 2);

        let layout = menu.scene.get_component_mut::<UiLayout>(menu.panel).unwrap();
        (layout.align, layout.cross_align) = (LayoutAlign::End, CrossAlign::Stretch);
        assert_eq!(menu.places(1.0)[1], [20.0, 240.0, 160.0, 40.0]);
    }

    #[test]
    fn a_growing_element_takes_the_free_space() {
        let layout = UiLayout::new(UiLayoutKind::Row, 10.0, 0.0);
        let mut menu = Menu::new(layout, Vec2::new(300.0, 50.0));
        menu.add_box(90.0, 50.0);
        let bar = menu.add_box(500.0, 50.0);
        menu.scene.get_component_mut::<RectTransform>(bar).unwrap().grow = 1.0;
        assert_eq!(menu.places(1.0)[2], [100.0, 0.0, 200.0, 50.0]);
        // one that fills the panel is not arranged
        let back = RectTransform { anchor: Anchor::Stretch, ..Default::default() };
        let back = menu.add(menu.panel, back);
        assert_eq!(menu.places(1.0).len(), 3);
        assert!(is_arranged(&menu.scene, bar) && !is_arranged(&menu.scene, back));
    }

    #[test]
    fn a_grid_starts_a_new_row_after_its_columns() {
        let layout = UiLayout { columns: 2, ..UiLayout::new(UiLayoutKind::Grid, 5.0, 10.0) };
        let mut menu = Menu::new(layout, Vec2::splat(400.0));
        for _ in 0..3 {
            menu.add_box(50.0, 50.0);
        }
        let places = menu.places(1.0);
        assert_eq!(places[2], [65.0, 10.0, 50.0, 50.0]);
        assert_eq!(places[3], [10.0, 65.0, 50.0, 50.0]);
        let layout = menu.scene.get_component_mut::<UiLayout>(menu.panel).unwrap();
        layout.cross_align = CrossAlign::Stretch;
        assert_eq!(menu.places(1.0)[2], [202.5, 10.0, 187.5, 50.0]);
        // no columns would be a mistake, not a crash
        menu.scene.get_component_mut::<UiLayout>(menu.panel).unwrap().columns = 0;
        assert_eq!(menu.places(1.0).len(), 4);
    }

    #[test]
    fn a_panel_is_as_big_as_what_is_in_it() {
        let layout = UiLayout::new(UiLayoutKind::Column, 10.0, 10.0);
        let mut menu = Menu::new(layout, Vec2::splat(400.0));
        let fit = |anchor| RectTransform { anchor, fit: true, ..Default::default() };
        menu.scene.add_component(menu.panel, fit(Anchor::BottomRight));
        menu.add_box(100.0, 40.0);
        let row = menu.add(menu.panel, fit(Anchor::Center));
        menu.scene.add_component(row, UiLayout::new(UiLayoutKind::Row, 5.0, 0.0));
        for _ in 0..2 {
            menu.add(row, RectTransform::new(Anchor::Center, Vec2::ZERO, Vec2::splat(30.0)));
        }
        let places = menu.places(1.0);
        assert_eq!(places[0], [880.0, 400.0, 120.0, 100.0]);
        assert_eq!(places[2], [907.5, 460.0, 65.0, 30.0]);
        assert_eq!(places[4], [942.5, 460.0, 30.0, 30.0]);
    }
}
