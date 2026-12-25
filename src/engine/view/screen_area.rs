use std::any::TypeId;

use glam::Vec2;

use crate::camera::{CameraOutput, ECamera, ViewCamera, ViewTarget};
use crate::ecs::{EngineObject, Scene};

/// The part of the screen where a camera shows its picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenArea {
    /// None is the main camera.
    pub camera: Option<EngineObject>,
    /// The upper left corner. The whole screen goes from 0 to 1.
    pub corner: Vec2,
    pub size: Vec2,
    pub output: CameraOutput,
}

impl ScreenArea {
    /// None when nothing of it is on the screen.
    fn new(camera: Option<EngineObject>, output: CameraOutput) -> Option<Self> {
        let clamp = |point: Vec2| point.clamp(Vec2::ZERO, Vec2::ONE);
        let low = clamp(output.area_position);
        let high = clamp(output.area_position + output.area_size);
        let size = high - low;
        let shows = size.x > 0.0 && size.y > 0.0;
        shows.then_some(Self { camera, corner: Vec2::new(low.x, 1.0 - high.y), size, output })
    }

    pub fn is_full(&self) -> bool {
        self.size == Vec2::ONE
    }

    /// The left, upper, right and lower side. Two areas next to each other have no gap.
    pub(crate) fn pixels(&self, (width, height): (u32, u32)) -> [u32; 4] {
        let size = Vec2::new(width as f32, height as f32);
        let low = (self.corner * size).round();
        let high = ((self.corner + self.size) * size).round();
        [low.x as u32, low.y as u32, high.x as u32, high.y as u32]
    }

    /// The camera that draws it. The main camera must be put back into the scene.
    pub(super) fn view_camera(&self, scene: &Scene) -> Option<ECamera> {
        let object = self.camera?;
        let camera = scene.get_component::<ViewCamera>(object)?;
        camera.camera(&scene.transform(object).world_matrix())
    }
}

/// Every camera that shows on the screen, the one on top last.
pub fn screen_areas(scene: &Scene) -> Vec<ScreenArea> {
    let mut areas = Vec::new();
    if scene.camera.shown {
        areas.extend(ScreenArea::new(None, scene.camera.output));
    }
    for (object, camera) in scene.components_of::<ViewCamera>() {
        let shows = scene.main_camera() != Some(object)
            && camera.target == ViewTarget::Screen
            && scene.is_active(object)
            && scene.is_component_active(object, TypeId::of::<ViewCamera>());
        if shows {
            areas.extend(ScreenArea::new(Some(object), camera.output));
        }
    }
    areas.sort_by_key(|area| area.output.order);
    areas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Layout;

    fn add(scene: &mut Scene, name: &str, order: i32, layout: Layout) -> EngineObject {
        let object = scene.create_engine_object(name);
        let mut camera = ViewCamera::default();
        camera.output.order = order;
        camera.output.set_layout(layout);
        scene.add_component(object, camera);
        object
    }

    #[test]
    fn the_cameras_are_sorted_and_can_be_hidden() {
        let mut scene = Scene::empty(1.0);
        assert!(screen_areas(&scene)[0].is_full());
        let map = add(&mut scene, "map", 5, Layout::Corner);
        let back = add(&mut scene, "back", -1, Layout::FullScreen);
        let cameras = |scene: &Scene| -> Vec<_> {
            screen_areas(scene).into_iter().map(|area| area.camera).collect()
        };
        assert_eq!(cameras(&scene), [Some(back), None, Some(map)]);
        scene.camera.shown = false;
        scene.set_active(back, false);
        assert_eq!(cameras(&scene), [Some(map)]);
        scene.get_component_mut::<ViewCamera>(map).unwrap().target = ViewTarget::Texture;
        assert!(cameras(&scene).is_empty());
    }

    #[test]
    fn halves_touch_each_other_at_every_size() {
        let area = |layout: Layout| {
            let mut output = CameraOutput::default();
            output.set_layout(layout);
            assert_eq!(output.layout(), Some(layout));
            ScreenArea::new(None, output).unwrap()
        };
        let (left, right) = (area(Layout::LeftHalf), area(Layout::RightHalf));
        for width in [801, 1000] {
            let (left, right) = (left.pixels((width, 600)), right.pixels((width, 600)));
            assert_eq!((left[0], left[2], right[2]), (0, right[0], width));
        }
        assert_eq!(area(Layout::TopHalf).pixels((100, 100)), [0, 0, 100, 50]);

        let far = CameraOutput { area_position: Vec2::splat(2.0), ..Default::default() };
        assert_eq!(ScreenArea::new(None, far), None);
    }
}
