use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use glam::{Mat4, Vec3};

use crate::camera::{Frustum, WorldBox};
use crate::component::{Material, Mesh, MeshRender, Transform};
use crate::ecs::Scene;
use crate::ecs::manager::EngineObject;
use crate::geometry::Geometry;
use crate::render::{Areas, LEVELS, level_errors};
use crate::shader::{Blend, Shader};
use crate::view::Portal;

/// Objects that look the same are drawn together.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Look {
    shader: *const Shader,
    geometry: *const Geometry,
    values: u64,
    /// Each portal shows its own picture, so it is alone.
    portal: Option<EngineObject>,
}

/// All objects with the same look.
struct Group {
    look: Look,
    members: usize,
    /// How far each simpler model is from the full one.
    errors: [f32; LEVELS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shadow {
    None,
    /// The shape of the mesh.
    Plain,
    /// The material changes the shape.
    Special,
}

struct Item {
    object: EngineObject,
    layer: u8,
    group: usize,
    blended: bool,
    /// It can be skipped, and drawn with a simpler model.
    keeps_shape: bool,
    shadow: Shadow,
    corners: [Vec3; 2],
    model: Mat4,
    bounds: WorldBox,
    /// The largest scale of the matrix.
    scale: f32,
}

/// From where the scene is drawn.
pub(super) struct Eye {
    pub position: Vec3,
    /// Where an orthographic camera looks. None for a perspective, where far things are smaller.
    pub flat_front: Option<Vec3>,
    pub view_projection: Mat4,
    /// How many pixels high a thing of size 1 is, at distance 1 in a perspective.
    pub pixels: f32,
    /// How many pixels a simpler model may be wrong.
    pub detail_error: f32,
    /// Bit 3 is switched on when it sees the objects on layer 3.
    pub layers: u32,
    pub hidden: Option<EngineObject>,
}

impl Eye {
    fn sees(&self, item: &Item) -> bool {
        self.layers >> item.layer & 1 == 1 && self.hidden != Some(item.object)
    }
}

/// The shadows of these objects.
#[derive(Default)]
pub(super) struct Casters {
    /// The material does not matter, only the mesh.
    pub plain: Vec<Batch>,
    pub special: Vec<Batch>,
}

/// Objects for one draw call.
pub(super) struct Batch {
    /// One of the objects, for its material and mesh.
    pub object: EngineObject,
    pub level: usize,
    /// The world matrix of each object.
    pub models: Vec<Mat4>,
}

/// Remembers what every object looks like and where it is, so only the changes cost time.
#[derive(Default)]
pub(super) struct DrawList {
    /// The place of an object stays the same. None is free.
    items: Vec<Option<Item>>,
    free_items: Vec<usize>,
    places: HashMap<EngineObject, usize>,
    groups: Vec<Option<Group>>,
    free_groups: Vec<usize>,
    looks: HashMap<Look, usize>,
    areas: Areas,
    /// Not in an area, because the shader moves them or their place is not a number.
    everywhere: BTreeSet<usize>,
}

/// How far away the last corner of a mesh is. A lake then counts as behind the things on it,
/// also when its middle is close to the camera.
fn farthest([low, high]: [Vec3; 2], matrix: &Mat4, eye: &Eye) -> f32 {
    let mut distance = f32::MIN;
    for x in [low.x, high.x] {
        for y in [low.y, high.y] {
            for z in [low.z, high.z] {
                let corner = matrix.transform_point3(Vec3::new(x, y, z));
                distance = distance.max(match eye.flat_front {
                    Some(front) => (corner - eye.position).dot(front),
                    None => corner.distance(eye.position),
                });
            }
        }
    }
    distance
}

/// An effect can show the object larger or smaller.
fn shown_matrix(scene: &Scene, object: EngineObject, transform: &Transform) -> Mat4 {
    let scale = scene.effect_look(object).scale;
    let world = transform.world_matrix();
    if scale == 1.0 { world } else { world * Mat4::from_scale(Vec3::splat(scale)) }
}

fn largest_scale(matrix: &Mat4) -> f32 {
    let axes = [matrix.x_axis, matrix.y_axis, matrix.z_axis];
    axes.map(|axis| axis.truncate().length()).into_iter().fold(0.0, f32::max)
}

/// The simplest level that looks the same from here.
fn choose_level(item: &Item, errors: &[f32; LEVELS], eye: &Eye) -> usize {
    if !item.keeps_shape || eye.detail_error <= 0.0 {
        return 0;
    }
    // to the closest point of the box
    let away = (item.bounds.center - eye.position).abs() - item.bounds.half;
    let distance = match eye.flat_front {
        Some(_) => 1.0,
        None => away.max(Vec3::ZERO).length(),
    };
    let allowed = eye.detail_error * distance;
    let size = item.scale * eye.pixels;
    (1..LEVELS).rev().find(|level| errors[*level] * size < allowed).unwrap_or(0)
}

/// Puts a value in a free place, or in a new one at the end.
fn insert<T>(list: &mut Vec<Option<T>>, free: &mut Vec<usize>, value: T) -> usize {
    match free.pop() {
        Some(index) => {
            list[index] = Some(value);
            index
        }
        None => {
            list.push(Some(value));
            list.len() - 1
        }
    }
}

impl DrawList {
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// Reads the changes since the last picture. `added` are objects that a new system
    /// does not know yet.
    pub fn update(&mut self, scene: &mut Scene, added: Vec<EngineObject>) {
        let components = scene.components_mut();
        let mut changed = added;
        changed.extend(components.take_changed::<Mesh>());
        changed.extend(components.take_changed::<Material>());
        changed.extend(components.take_changed::<MeshRender>());
        changed.extend(components.take_changed::<Portal>());
        changed.sort_unstable();
        changed.dedup();
        let moved = components.take_moved();
        for object in changed {
            self.refresh(scene, object);
        }
        for object in moved {
            let Some(&place) = self.places.get(&object) else { continue };
            let Some(transform) = scene.get_component::<Transform>(object) else { continue };
            self.move_item(place, shown_matrix(scene, object, transform));
        }
    }

    fn refresh(&mut self, scene: &Scene, object: EngineObject) {
        let is_drawn = scene.is_active(object)
            && scene.effect_look(object).shown
            && scene.is_component_active(object, std::any::TypeId::of::<MeshRender>());
        let parts = (
            scene.get_component::<Mesh>(object),
            scene.get_component::<Material>(object),
            scene.get_component::<Transform>(object),
        );
        let (true, (Some(mesh), Some(material), Some(transform))) = (is_drawn, parts) else {
            self.remove(object);
            return;
        };
        let shader = material.shader();
        let look = Look {
            shader,
            geometry: Rc::as_ptr(mesh.geometry()),
            values: material.values_hash(),
            portal: scene.get_component::<Portal>(object).map(|_| object),
        };
        // before it leaves the old group, which is often the same one
        let group = self.join_group(look, mesh);
        let model = shown_matrix(scene, object, transform);
        let casts = scene.get_component::<MeshRender>(object).is_some_and(|r| r.cast_shadows);
        let blended = shader.blend() != Blend::Opaque;
        let shadow = match casts && !blended {
            true if material.has_plain_shadow() => Shadow::Plain,
            true => Shadow::Special,
            false => Shadow::None,
        };
        let item = Item {
            object,
            layer: scene.layer(object),
            group,
            shadow,
            blended,
            keeps_shape: shader.keeps_shape(),
            corners: mesh.bounds(),
            model,
            bounds: WorldBox::new(mesh.bounds(), &model),
            scale: 1.0,
        };
        let place = match self.places.get(&object) {
            Some(&place) => {
                if let Some(old) = self.items[place].replace(item) {
                    self.leave_group(old.group);
                }
                place
            }
            None => {
                let place = insert(&mut self.items, &mut self.free_items, item);
                self.places.insert(object, place);
                place
            }
        };
        self.move_item(place, model);
    }

    fn move_item(&mut self, place: usize, model: Mat4) {
        let Some(item) = &mut self.items[place] else { return };
        item.model = model;
        item.bounds = WorldBox::new(item.corners, &model);
        item.scale = largest_scale(&model);
        if item.keeps_shape && item.bounds.is_finite() {
            self.areas.set(place, item.bounds);
            self.everywhere.remove(&place);
        } else {
            self.areas.remove(place);
            self.everywhere.insert(place);
        }
    }

    fn remove(&mut self, object: EngineObject) {
        let Some(place) = self.places.remove(&object) else { return };
        self.areas.remove(place);
        self.everywhere.remove(&place);
        self.free_items.push(place);
        if let Some(item) = self.items[place].take() {
            self.leave_group(item.group);
        }
    }

    fn join_group(&mut self, look: Look, mesh: &Mesh) -> usize {
        let index = *self.looks.entry(look).or_insert_with(|| {
            let group = Group { look, members: 0, errors: level_errors(mesh) };
            insert(&mut self.groups, &mut self.free_groups, group)
        });
        if let Some(group) = &mut self.groups[index] {
            group.members += 1;
        }
        index
    }

    fn leave_group(&mut self, index: usize) {
        let Some(group) = &mut self.groups[index] else { return };
        group.members -= 1;
        if group.members == 0 {
            self.looks.remove(&group.look);
            self.groups[index] = None;
            self.free_groups.push(index);
        }
    }

    /// What the eye sees: the solid objects together, and then the see-through ones one by one,
    /// the farthest first.
    pub fn visible(&mut self, eye: &Eye) -> Vec<Batch> {
        let mut seen: Vec<usize> = self.everywhere.iter().copied().collect();
        self.areas.visit(&Frustum::new(eye.view_projection), |place| seen.push(place));
        // always the same order, or surfaces at the same place would flicker
        seen.sort_unstable();

        let mut solid: Vec<Batch> = Vec::new();
        let mut blended = Vec::new();
        // the batch of each group and level
        let mut known = vec![[None; LEVELS]; self.groups.len()];
        for place in seen {
            let Some(item) = self.items[place].as_ref().filter(|item| eye.sees(item)) else {
                continue;
            };
            let Some(group) = &self.groups[item.group] else { continue };
            let level = choose_level(item, &group.errors, eye);
            let new_batch = || Batch { object: item.object, level, models: Vec::new() };
            if item.blended {
                let distance = farthest(item.corners, &item.model, eye);
                blended.push((distance, Batch { models: vec![item.model], ..new_batch() }));
                continue;
            }
            let index = *known[item.group][level].get_or_insert_with(|| {
                solid.push(new_batch());
                solid.len() - 1
            });
            solid[index].models.push(item.model);
        }
        // changing the shader is slow for the graphics card
        solid.sort_by_key(|batch| self.shader_of(batch.object));
        blended.sort_by(|a, b| b.0.total_cmp(&a.0));
        solid.extend(blended.into_iter().map(|(_, batch)| batch));
        solid
    }

    /// What throws a shadow into a part of the view. The models are the ones that `eye` sees,
    /// so a simpler one does not throw a shadow on itself.
    pub fn casters(&mut self, light: &Frustum, eye: &Eye) -> Casters {
        let mut seen: Vec<usize> = self.everywhere.iter().copied().collect();
        self.areas.visit(light, |place| seen.push(place));

        let mut casters = Casters::default();
        let mut known = vec![[None; LEVELS]; self.groups.len()];
        // groups that only have different colors are together here
        let mut meshes = HashMap::new();
        for place in seen {
            let Some(item) = self.items[place].as_ref().filter(|item| eye.sees(item)) else {
                continue;
            };
            let Some(group) = &self.groups[item.group] else { continue };
            let plain = match item.shadow {
                Shadow::None => continue,
                Shadow::Plain => true,
                Shadow::Special => false,
            };
            let batches = if plain { &mut casters.plain } else { &mut casters.special };
            let level = choose_level(item, &group.errors, eye);
            let mut new_batch = || {
                batches.push(Batch { object: item.object, level, models: Vec::new() });
                batches.len() - 1
            };
            // the objects of a group can have different switches, but not different shapes
            let index = match (plain, known[item.group][level]) {
                (_, Some((index, known_plain))) if known_plain == plain => index,
                (true, _) => *meshes.entry((group.look.geometry, level)).or_insert_with(new_batch),
                (false, _) => new_batch(),
            };
            known[item.group][level] = Some((index, plain));
            batches[index].models.push(item.model);
        }
        casters
    }

    fn shader_of(&self, object: EngineObject) -> Option<*const Shader> {
        let item = self.items[*self.places.get(&object)?].as_ref()?;
        Some(self.groups[item.group].as_ref()?.look.shader)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::CameraOutput;

    #[test]
    fn a_lake_is_behind_the_things_on_it() {
        let mut eye = Eye {
            position: Vec3::new(0.0, 2.0, 6.0),
            flat_front: None,
            view_projection: Mat4::IDENTITY,
            pixels: 1000.0,
            detail_error: 1.0,
            layers: CameraOutput::ALL_LAYERS,
            hidden: None,
        };
        let half = Vec3::new(5.0, 0.0, 5.0);
        let lake = farthest([-half, half], &Mat4::from_scale(Vec3::splat(6.0)), &eye);
        let bolt = Mat4::from_translation(Vec3::new(7.0, 4.0, -9.0));
        assert!(lake > farthest([-half, half], &bolt, &eye));

        // only the depth counts, not how far to the side it is
        eye.flat_front = Some(Vec3::NEG_Z);
        let at =
            |x, z| farthest([Vec3::ZERO; 2], &Mat4::from_translation(Vec3::new(x, 0.0, z)), &eye);
        assert_eq!(at(0.0, -4.0), 10.0);
        assert!(at(100.0, -3.0) < at(0.0, -4.0));
    }

    #[test]
    fn only_far_objects_are_simpler() {
        let mut objects = crate::ecs::manager::EngineObjectManager::default();
        let object = objects.create_engine_object("ball");
        let level_at = |distance: f32, scale: f32, detail_error: f32, flat_front: Option<Vec3>| {
            let corners = [Vec3::splat(-0.5), Vec3::splat(0.5)];
            let place = Mat4::from_translation(Vec3::Z * -distance);
            let model = place * Mat4::from_scale(Vec3::splat(scale));
            let item = Item {
                object,
                layer: 0,
                group: 0,
                blended: false,
                keeps_shape: true,
                shadow: Shadow::Plain,
                corners,
                model,
                bounds: WorldBox::new(corners, &model),
                scale: largest_scale(&model),
            };
            let eye = Eye {
                position: Vec3::ZERO,
                flat_front,
                view_projection: Mat4::IDENTITY,
                pixels: 1000.0,
                detail_error,
                layers: CameraOutput::ALL_LAYERS,
                hidden: None,
            };
            choose_level(&item, &[0.0, 0.01, 0.05, f32::INFINITY], &eye)
        };
        assert_eq!(level_at(0.0, 1.0, 1.0, None), 0);
        assert_eq!(level_at(5.0, 1.0, 1.0, None), 0);
        assert_eq!(level_at(20.0, 1.0, 1.0, None), 1);
        assert_eq!(level_at(20.0, 4.0, 1.0, None), 0);
        assert_eq!(level_at(5000.0, 1.0, 1.0, None), 2);
        assert_eq!(level_at(5000.0, 1.0, 0.0, None), 0);
        // the distance does not matter without a perspective
        let flat = Some(Vec3::NEG_Z);
        assert_eq!(level_at(1.0, 0.01, 1.0, flat), level_at(5000.0, 0.01, 1.0, flat));
        assert_eq!(level_at(5000.0, 1.0, 1.0, flat), 0);
    }
}
