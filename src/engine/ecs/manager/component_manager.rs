use std::any::{Any, TypeId};
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};
use std::iter::Peekable;

use glam::Mat4;

use super::{ComponentEvent, EngineObject};
use crate::component::{Component, Material, Mesh, MeshRender, Transform};
use crate::view::Portal;

struct Slot {
    active: bool,
    is_behaviour: bool,
    /// It is in the list of the changed objects.
    changed: bool,
    /// None while a system is using the component, see `take`.
    component: Option<Box<dyn Component>>,
}

pub(crate) enum Change {
    Added(ComponentEvent),
    Removed(ComponentEvent),
}

/// The components of one type.
#[derive(Default)]
struct Table {
    slots: BTreeMap<EngineObject, Slot>,
    /// The objects that somebody could have changed, for the systems that keep their own copy.
    changed: Vec<EngineObject>,
}

/// Only for these types there is a system that asks what changed.
fn is_watched(type_id: TypeId) -> bool {
    [
        TypeId::of::<Transform>(),
        TypeId::of::<Mesh>(),
        TypeId::of::<Material>(),
        TypeId::of::<MeshRender>(),
        TypeId::of::<Portal>(),
    ]
    .contains(&type_id)
}

/// A `TypeId` already is a hash, so it only has to be copied. Every lookup does this.
#[derive(Default)]
struct TypeHasher(u64);

impl Hasher for TypeHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*byte);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

/// Goes along a sorted list to this key. The keys that are asked for must be sorted too.
pub(crate) fn seek<K: Ord, V>(
    list: &mut Peekable<impl Iterator<Item = (K, V)>>,
    key: K,
) -> Option<V> {
    while list.next_if(|(other, _)| *other < key).is_some() {}
    list.next_if(|(other, _)| *other == key).map(|(_, value)| value)
}

/// Every component, by type and then by object.
#[derive(Default)]
pub struct ComponentManager {
    store: HashMap<TypeId, Table, BuildHasherDefault<TypeHasher>>,
    changes: Vec<Change>,
    /// The objects with a new world matrix.
    moved: Vec<EngineObject>,
    /// The matrix of the light in the last update of the transforms.
    pub(crate) known_light: Mat4,
}

impl ComponentManager {
    pub fn add<T: Component>(&mut self, object: EngineObject, mut component: T) {
        self.remove(object, TypeId::of::<T>());
        let is_behaviour = component.as_behaviour().is_some();
        let slot = Slot {
            active: true,
            is_behaviour,
            changed: false,
            component: Some(Box::new(component)),
        };
        self.store.entry(TypeId::of::<T>()).or_default().slots.insert(object, slot);
        self.mark_changed(object, TypeId::of::<T>());
        self.changes.push(Change::Added(ComponentEvent {
            object,
            type_id: TypeId::of::<T>(),
            is_behaviour,
        }));
    }

    fn slot(&self, object: EngineObject, type_id: TypeId) -> Option<&Slot> {
        self.store.get(&type_id)?.slots.get(&object)
    }

    fn slot_mut(&mut self, object: EngineObject, type_id: TypeId) -> Option<&mut Slot> {
        self.store.get_mut(&type_id)?.slots.get_mut(&object)
    }

    pub(crate) fn mark_changed(&mut self, object: EngineObject, type_id: TypeId) {
        if !is_watched(type_id) {
            return;
        }
        if let Some(table) = self.store.get_mut(&type_id)
            && let Some(slot) = table.slots.get_mut(&object)
            && !slot.changed
        {
            slot.changed = true;
            table.changed.push(object);
        }
    }

    /// The objects where this component was added, removed, or borrowed to change it.
    pub(crate) fn take_changed<T: Component>(&mut self) -> Vec<EngineObject> {
        let Some(table) = self.store.get_mut(&TypeId::of::<T>()) else { return Vec::new() };
        let changed = std::mem::take(&mut table.changed);
        for object in &changed {
            if let Some(slot) = table.slots.get_mut(object) {
                slot.changed = false;
            }
        }
        changed
    }

    /// Sets a new world matrix. The TransformSystem is the only one that does this.
    pub(crate) fn set_world_matrix(&mut self, object: EngineObject, world: Mat4) {
        let Some(transform) = self.get_mut_quiet::<Transform>(object) else { return };
        if transform.world_matrix == world {
            return;
        }
        transform.world_matrix = world;
        if !std::mem::replace(&mut transform.moved, true) {
            self.moved.push(object);
        }
    }

    /// The objects with a new world matrix since the last time.
    pub(crate) fn take_moved(&mut self) -> Vec<EngineObject> {
        let moved = std::mem::take(&mut self.moved);
        for object in &moved {
            if let Some(transform) = self.get_mut_quiet::<Transform>(*object) {
                transform.moved = false;
            }
        }
        moved
    }

    pub fn get<T: Component>(&self, object: EngineObject) -> Option<&T> {
        let component: &dyn Any = self.slot(object, TypeId::of::<T>())?.component.as_deref()?;
        component.downcast_ref()
    }

    pub fn get_mut<T: Component>(&mut self, object: EngineObject) -> Option<&mut T> {
        self.mark_changed(object, TypeId::of::<T>());
        self.get_mut_quiet(object)
    }

    /// Without telling the systems.
    fn get_mut_quiet<T: Component>(&mut self, object: EngineObject) -> Option<&mut T> {
        let slot = self.slot_mut(object, TypeId::of::<T>())?;
        let component: &mut dyn Any = slot.component.as_deref_mut()?;
        component.downcast_mut()
    }

    pub fn has<T: Component>(&self, object: EngineObject) -> bool {
        self.slot(object, TypeId::of::<T>()).is_some()
    }

    pub fn all_of_type<T: Component>(&self) -> impl Iterator<Item = (EngineObject, &T)> {
        let slots = self.store.get(&TypeId::of::<T>()).map(|table| &table.slots);
        slots.into_iter().flatten().filter_map(|(object, slot)| {
            let component: &dyn Any = slot.component.as_deref()?;
            Some((*object, component.downcast_ref()?))
        })
    }

    /// The switched on components of one type, each with its transform.
    /// Both lists are sorted, so walking along them is faster than looking for every object.
    pub(crate) fn active_with_transform<T: Component>(
        &self,
    ) -> Vec<(EngineObject, &T, &Transform)> {
        let (Some(table), Some(transforms)) =
            (self.store.get(&TypeId::of::<T>()), self.store.get(&TypeId::of::<Transform>()))
        else {
            return Vec::new();
        };
        // a few objects among very many are found faster one by one
        let walks = transforms.slots.len() / 8 <= table.slots.len();
        let mut all = transforms.slots.iter().map(|(object, slot)| (*object, slot)).peekable();
        let mut found = Vec::with_capacity(table.slots.len());
        for (&object, slot) in table.slots.iter().filter(|(_, slot)| slot.active) {
            let transform =
                if walks { seek(&mut all, object) } else { transforms.slots.get(&object) };
            let part = slot.component.as_deref().map(|part| part as &dyn Any);
            let transform = transform.and_then(|slot| slot.component.as_deref());
            let transform = transform.map(|part| part as &dyn Any);
            if let Some(part) = part.and_then(|part| part.downcast_ref())
                && let Some(transform) = transform.and_then(|part| part.downcast_ref())
            {
                found.push((object, part, transform));
            }
        }
        found
    }

    /// Without the ones that are switched off.
    pub(crate) fn active_of_type<T: Component>(&self) -> impl Iterator<Item = EngineObject> {
        let slots = self.store.get(&TypeId::of::<T>()).map(|table| &table.slots);
        let slots = slots.into_iter().flatten();
        slots.filter(|(_, slot)| slot.active).map(|(object, _)| *object)
    }

    pub(crate) fn has_any<T: Component>(&self) -> bool {
        self.store.get(&TypeId::of::<T>()).is_some_and(|table| !table.slots.is_empty())
    }

    pub fn remove(&mut self, object: EngineObject, type_id: TypeId) {
        let Some(slot) = self.store.get_mut(&type_id).and_then(|table| table.slots.remove(&object))
        else {
            return;
        };
        if is_watched(type_id)
            && !slot.changed
            && let Some(table) = self.store.get_mut(&type_id)
        {
            table.changed.push(object);
        }
        let is_behaviour = slot.is_behaviour;
        self.changes.push(Change::Removed(ComponentEvent { object, type_id, is_behaviour }));
    }

    pub fn remove_all(&mut self, object: EngineObject) {
        let types: Vec<TypeId> = self.store.keys().copied().collect();
        for type_id in types {
            self.remove(object, type_id);
        }
    }

    pub fn is_active(&self, object: EngineObject, type_id: TypeId) -> bool {
        self.slot(object, type_id).is_some_and(|slot| slot.active)
    }

    /// The type of every component of an object, always in the same order.
    pub fn types_of(&self, object: EngineObject) -> Vec<TypeId> {
        let mut types: Vec<_> = self
            .store
            .iter()
            .filter_map(|(type_id, table)| {
                Some((table.slots.get(&object)?.component.as_ref()?.name(), *type_id))
            })
            .collect();
        types.sort();
        types.into_iter().map(|(_, type_id)| type_id).collect()
    }

    pub fn names_of(&self, object: EngineObject) -> Vec<&'static str> {
        let components =
            self.store.values().filter_map(|table| table.slots.get(&object)?.component.as_ref());
        components.map(|component| component.name()).collect()
    }

    pub fn get_dyn_mut(
        &mut self,
        object: EngineObject,
        type_id: TypeId,
    ) -> Option<&mut dyn Component> {
        self.mark_changed(object, type_id);
        Some(self.slot_mut(object, type_id)?.component.as_mut()?.as_mut())
    }

    pub fn set_active(&mut self, object: EngineObject, type_id: TypeId, active: bool) {
        if let Some(slot) = self.slot_mut(object, type_id) {
            slot.active = active;
        }
        self.mark_changed(object, type_id);
    }

    /// Borrows a component out of the store, so it can run while the scene is changed.
    /// Give it back with `put_back`.
    pub(crate) fn take(
        &mut self,
        object: EngineObject,
        type_id: TypeId,
    ) -> Option<Box<dyn Component>> {
        self.slot_mut(object, type_id)?.component.take()
    }

    /// Drops the component when it was removed or replaced in the meantime.
    pub(crate) fn put_back(
        &mut self,
        object: EngineObject,
        type_id: TypeId,
        component: Box<dyn Component>,
    ) {
        if let Some(slot) = self.slot_mut(object, type_id)
            && slot.component.is_none()
        {
            slot.component = Some(component);
        }
    }

    pub(crate) fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    pub(crate) fn events(&self) -> Vec<ComponentEvent> {
        self.store
            .iter()
            .flat_map(|(&type_id, table)| {
                table.slots.iter().map(move |(&object, slot)| ComponentEvent {
                    object,
                    type_id,
                    is_behaviour: slot.is_behaviour,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::manager::EngineObjectManager;

    #[test]
    fn knows_what_changed() {
        let mut objects = EngineObjectManager::default();
        let mut components = ComponentManager::default();
        let [a, b] = ["a", "b"].map(|name| objects.create_engine_object(name));
        components.add(a, Transform::default());
        components.add(b, Transform::default());
        assert_eq!(components.take_changed::<Transform>(), [a, b]);

        components.get::<Transform>(a);
        assert!(components.take_changed::<Transform>().is_empty());
        for _ in 0..2 {
            components.get_mut::<Transform>(b).unwrap().position.x += 1.0;
        }
        assert_eq!(components.take_changed::<Transform>(), [b]);
        components.get_dyn_mut(a, TypeId::of::<Transform>());
        components.remove_all(b);
        assert_eq!(components.take_changed::<Transform>(), [a, b]);
    }
}
