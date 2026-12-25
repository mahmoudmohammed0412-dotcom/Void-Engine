use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

/// The id of an object. The Scene owns everything about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineObject(u32);

impl EngineObject {
    pub fn id(self) -> u32 {
        self.0
    }

    /// For the scripts in C#, which only know the number.
    pub(crate) fn from_id(id: u32) -> Self {
        Self(id)
    }
}

struct ObjectInfo {
    name: String,
    active: bool,
    layer: u8,
}

#[derive(Default)]
pub struct EngineObjectManager {
    next_id: u32,
    objects: BTreeMap<EngineObject, ObjectInfo>,
    names: HashMap<String, EngineObject>,
    /// For `Cube`: all names from `Cube (1)` up to this number are taken.
    taken_numbers: RefCell<HashMap<String, u32>>,
}

/// `Cube (2)` is number 2 of `Cube`.
fn split_number(name: &str) -> Option<(&str, u32)> {
    let (base, number) = name.strip_suffix(')')?.rsplit_once(" (")?;
    Some((base, number.parse().ok()?))
}

impl EngineObjectManager {
    pub fn create_engine_object(&mut self, name: &str) -> EngineObject {
        let object = EngineObject(self.next_id);
        self.next_id += 1;
        self.objects.insert(object, ObjectInfo { name: name.to_string(), active: true, layer: 0 });
        self.names.insert(name.to_string(), object);
        object
    }

    pub fn destroy_engine_object(&mut self, object: EngineObject) {
        if let Some(info) = self.objects.remove(&object) {
            self.free_name(&info.name);
        }
    }

    fn free_name(&mut self, name: &str) {
        self.names.remove(name);
        if let Some((base, number)) = split_number(name)
            && let Some(taken) = self.taken_numbers.get_mut().get_mut(base)
        {
            *taken = (*taken).min(number.saturating_sub(1));
        }
    }

    pub fn contains(&self, object: EngineObject) -> bool {
        self.objects.contains_key(&object)
    }

    pub fn find(&self, name: &str) -> Option<EngineObject> {
        self.names.get(name).copied()
    }

    /// `Cube`, then `Cube (1)`, `Cube (2)`...
    pub fn unique_name(&self, name: &str) -> String {
        if !self.names.contains_key(name) {
            return name.to_string();
        }
        // a copy of `Cube (1)` is `Cube (2)`, not `Cube (1) (1)`
        let base = split_number(name).map_or(name, |(base, _)| base);
        let mut taken_numbers = self.taken_numbers.borrow_mut();
        let taken = taken_numbers.entry(base.to_string()).or_default();
        loop {
            let name = format!("{base} ({})", *taken + 1);
            if !self.names.contains_key(&name) {
                return name;
            }
            *taken += 1;
        }
    }

    pub fn name(&self, object: EngineObject) -> &str {
        self.objects.get(&object).map_or("", |info| &info.name)
    }

    pub fn rename(&mut self, object: EngineObject, name: &str) {
        let Some(info) = self.objects.get_mut(&object) else { return };
        let old = std::mem::replace(&mut info.name, name.to_string());
        self.free_name(&old);
        self.names.insert(name.to_string(), object);
    }

    pub fn is_active(&self, object: EngineObject) -> bool {
        self.objects.get(&object).is_some_and(|info| info.active)
    }

    pub fn set_active(&mut self, object: EngineObject, active: bool) {
        if let Some(info) = self.objects.get_mut(&object) {
            info.active = active;
        }
    }

    pub fn layer(&self, object: EngineObject) -> u8 {
        self.objects.get(&object).map_or(0, |info| info.layer)
    }

    pub fn set_layer(&mut self, object: EngineObject, layer: u8) {
        if let Some(info) = self.objects.get_mut(&object) {
            info.layer = layer;
        }
    }

    /// In the order they were created.
    pub fn iter(&self) -> impl Iterator<Item = EngineObject> {
        self.objects.keys().copied()
    }
}
