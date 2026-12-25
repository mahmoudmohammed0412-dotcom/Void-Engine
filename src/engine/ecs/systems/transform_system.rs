use std::time::Instant;

use glam::Mat4;

use super::SystemBase;
use crate::EngineContext;
use crate::component::{Parent, Transform};
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentListener, ComponentManager, EngineObject};
use crate::profiler::Section;

/// Computes the world matrices, from the root objects down to their children.
#[derive(Default)]
pub struct TransformSystem;

/// True when the object or one of its parents is in the sorted list.
fn any_changed(
    components: &ComponentManager,
    changed: &[EngineObject],
    object: EngineObject,
) -> bool {
    let mut current = Some(object);
    while let Some(object) = current {
        if changed.binary_search(&object).is_ok() {
            return true;
        }
        current = match components.get::<Transform>(object).and_then(|t| t.parent) {
            Some(Parent::Object(parent)) => Some(parent),
            _ => None,
        };
    }
    false
}

impl TransformSystem {
    /// Only for the objects that changed and everything below them.
    pub(crate) fn update_all(components: &mut ComponentManager, light: &Mat4) {
        let mut changed = components.take_changed::<Transform>();
        if components.known_light != *light {
            components.known_light = *light;
            let all = components.all_of_type::<Transform>();
            let below_light = all.filter(|(_, t)| t.parent == Some(Parent::Light));
            changed.extend(below_light.map(|(object, _)| object));
        }
        changed.sort_unstable();
        changed.dedup();

        let mut pending: Vec<(EngineObject, Mat4)> = Vec::new();
        for &object in &changed {
            let Some(transform) = components.get::<Transform>(object) else { continue };
            let parent_world = match transform.parent {
                None => Mat4::IDENTITY,
                Some(Parent::Light) => *light,
                // the parent comes to this object later, or it did already
                Some(Parent::Object(parent)) if any_changed(components, &changed, parent) => {
                    continue;
                }
                Some(Parent::Object(parent)) => components
                    .get::<Transform>(parent)
                    .map_or(Mat4::IDENTITY, |parent| parent.world_matrix),
            };
            pending.push((object, parent_world));
            while let Some((object, parent_world)) = pending.pop() {
                let Some(transform) = components.get::<Transform>(object) else { continue };
                let world = parent_world * transform.local_matrix();
                pending.extend(transform.children.iter().map(|&child| (child, world)));
                components.set_world_matrix(object, world);
            }
        }
    }

    /// Changes the parent. The object stays where it is in the world.
    pub(crate) fn set_parent(
        components: &mut ComponentManager,
        light: &Mat4,
        child: EngineObject,
        parent: Option<Parent>,
    ) {
        if let Some(Parent::Object(parent)) = parent
            && Self::is_inside(components, parent, child)
        {
            report!(Error, "[Transform] an object can not be a child of itself or of its children");
            return;
        }

        // the matrices may be older than the last position change
        Self::update_all(components, light);
        let parent_world = match parent {
            None => Mat4::IDENTITY,
            Some(Parent::Light) => *light,
            Some(Parent::Object(parent)) => match components.get::<Transform>(parent) {
                Some(parent) => parent.world_matrix,
                None => return,
            },
        };

        Self::detach(components, child);
        let Some(transform) = components.get_mut::<Transform>(child) else { return };
        transform.parent = parent;
        // a parent with a zero scale has no inverse, keep the local values then
        if parent_world.determinant() != 0.0 {
            transform.set_local_matrix(parent_world.inverse() * transform.world_matrix);
        }
        if let Some(Parent::Object(parent)) = parent
            && let Some(parent) = components.get_mut::<Transform>(parent)
        {
            parent.children.push(child);
        }
    }

    /// Removes the object from the list of its parent.
    pub(crate) fn detach(components: &mut ComponentManager, child: EngineObject) {
        let Some(transform) = components.get_mut::<Transform>(child) else { return };
        if let Some(Parent::Object(parent)) = transform.parent.take()
            && let Some(parent) = components.get_mut::<Transform>(parent)
        {
            parent.children.retain(|&other| other != child);
        }
    }

    /// True when `object` is `ancestor` or somewhere below it.
    fn is_inside(
        components: &ComponentManager,
        object: EngineObject,
        ancestor: EngineObject,
    ) -> bool {
        let mut current = Some(object);
        while let Some(object) = current {
            if object == ancestor {
                return true;
            }
            current = match components.get::<Transform>(object).and_then(|t| t.parent) {
                Some(Parent::Object(parent)) => Some(parent),
                _ => None,
            };
        }
        false
    }
}

impl SystemBase for TransformSystem {
    fn update(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        let started = Instant::now();
        scene.update_transforms();
        ctx.profiler.add(Section::Transforms, started);
    }
}

impl ComponentListener for TransformSystem {}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::ecs::manager::EngineObjectManager;

    fn world_position(components: &ComponentManager, object: EngineObject) -> Vec3 {
        components.get::<Transform>(object).unwrap().world_matrix.w_axis.truncate()
    }

    #[test]
    fn only_what_changed_moves() {
        let mut objects = EngineObjectManager::default();
        let mut components = ComponentManager::default();
        // the child is older than its parent
        let [child, parent, other, lamp] =
            ["child", "parent", "other", "lamp"].map(|name| objects.create_engine_object(name));
        for object in [child, parent, other, lamp] {
            components.add(object, Transform::at(Vec3::X));
        }
        let light = Mat4::from_translation(Vec3::Y);
        TransformSystem::set_parent(&mut components, &light, child, Some(Parent::Object(parent)));
        components.get_mut::<Transform>(lamp).unwrap().parent = Some(Parent::Light);
        TransformSystem::update_all(&mut components, &light);
        components.take_moved();

        components.get_mut::<Transform>(parent).unwrap().position.x = 5.0;
        components.get_mut::<Transform>(child).unwrap().position.x = 2.0;
        TransformSystem::update_all(&mut components, &light);
        assert_eq!(world_position(&components, child).x, 7.0);
        let mut moved = components.take_moved();
        moved.sort_unstable();
        assert_eq!(moved, [child, parent]);

        TransformSystem::update_all(&mut components, &Mat4::from_translation(Vec3::Y * 3.0));
        assert_eq!(components.take_moved(), [lamp]);
        assert_eq!(world_position(&components, lamp), Vec3::new(1.0, 3.0, 0.0));
    }

    #[test]
    fn reparenting_keeps_the_world_position() {
        let mut objects = EngineObjectManager::default();
        let mut components = ComponentManager::default();
        let light = Mat4::from_translation(Vec3::new(0.0, 5.0, 3.0));
        let [a, b] = ["a", "b"].map(|name| objects.create_engine_object(name));
        components.add(a, Transform::at(Vec3::new(1.0, 0.0, 0.0)));
        components.add(b, Transform::at(Vec3::new(3.0, 2.0, 0.0)));
        components.get_mut::<Transform>(a).unwrap().rotation.y = 90.0;

        TransformSystem::set_parent(&mut components, &light, b, Some(Parent::Object(a)));
        TransformSystem::update_all(&mut components, &light);
        assert!(world_position(&components, b).abs_diff_eq(Vec3::new(3.0, 2.0, 0.0), 1e-4));

        components.get_mut::<Transform>(a).unwrap().position.x += 10.0;
        TransformSystem::update_all(&mut components, &light);
        assert!(world_position(&components, b).abs_diff_eq(Vec3::new(13.0, 2.0, 0.0), 1e-4));

        // a loop is refused
        TransformSystem::set_parent(&mut components, &light, a, Some(Parent::Object(b)));
        assert_eq!(components.get::<Transform>(a).unwrap().parent, None);

        TransformSystem::set_parent(&mut components, &light, b, None);
        assert!(components.get::<Transform>(a).unwrap().children.is_empty());
        assert!(
            components
                .get::<Transform>(b)
                .unwrap()
                .position
                .abs_diff_eq(Vec3::new(13.0, 2.0, 0.0), 1e-4)
        );
    }
}
