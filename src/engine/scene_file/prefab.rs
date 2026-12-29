use std::path::Path;
use std::rc::Rc;

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::instances::{self, for_each_place};
use super::scene_data::{VERSION, move_keys, read_text, write_whole};
use super::{FieldData, ObjectData, ParentData, SceneData};
use crate::EngineError;
use crate::assets::{PREFAB_EXTENSION, PREFAB_FOLDER};
use crate::component::Component;

/// On the first object of a copy of a prefab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefabLink {
    /// Of the file, such as `Prefabs/Enemy.prefab`.
    pub key: String,
}

impl Component for PrefabLink {}

/// An object with everything below it, in a file. Scenes and scripts make copies of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrefabData {
    version: u32,
    /// The first one is the parent of all others.
    objects: Vec<Rc<ObjectData>>,
}

impl PrefabData {
    /// None without an object. It starts in the middle of the world.
    pub fn new(mut objects: Vec<ObjectData>) -> Option<Self> {
        let root = objects.first_mut()?;
        root.parent = ParentData::None;
        root.position = Vec3::ZERO;
        root.prefab = None;
        for object in &mut objects {
            // a file can not know the objects of a scene
            for_each_place(object, &mut |field| {
                if matches!(field, FieldData::Outside(_)) {
                    *field = FieldData::Object(None);
                }
            });
        }
        Some(Self { version: VERSION, objects: objects.into_iter().map(Rc::new).collect() })
    }

    /// `Enemy` is the short name of `Prefabs/Enemy.prefab`.
    pub fn short_name(key: &str) -> Option<&str> {
        let name = key.strip_prefix(PREFAB_FOLDER)?.strip_prefix('/')?;
        name.strip_suffix(PREFAB_EXTENSION)?.strip_suffix('.')
    }

    pub fn key_of(name: &str) -> String {
        if name.ends_with(&format!(".{PREFAB_EXTENSION}")) {
            return name.to_string();
        }
        format!("{PREFAB_FOLDER}/{name}.{PREFAB_EXTENSION}")
    }

    /// The objects of a new copy. The first one has the name of the file.
    pub fn copy(&self, key: &str) -> Vec<ObjectData> {
        let mut objects: Vec<_> = self.objects.iter().map(|object| (**object).clone()).collect();
        if let Some(root) = objects.first_mut() {
            root.prefab = Some(key.to_string());
            let file = key.rsplit('/').next().unwrap_or(key);
            root.name = file.rsplit_once('.').map_or(file, |(name, _)| name).to_string();
        }
        objects
    }

    /// Objects in a scene have other names and places than in the prefab. This gives them back.
    pub fn keep_names_of(&mut self, old: &Self) {
        instances::keep_names(&mut self.objects, &old.objects);
        if let (Some(root), Some(old)) = (self.objects.first_mut(), old.objects.first()) {
            Rc::make_mut(root).rotation = old.rotation;
        }
    }

    /// True when a copy of the other prefab is in it. Then the other one can not contain it.
    pub fn contains(&self, key: &str) -> bool {
        self.objects.iter().any(|object| object.prefab.as_deref() == Some(key))
    }

    /// It has something for the screen or for a 2D scene, and nothing for a 3D one.
    pub fn is_flat(&self) -> bool {
        let is_solid = |object: &Rc<ObjectData>| object.mesh.is_some() || object.collider.is_some();
        let is_flat = |object: &Rc<ObjectData>| {
            object.sprite.is_some() || object.ui.rect.is_some() || object.collider_2d.is_some()
        };
        !self.objects.iter().any(is_solid) && self.objects.iter().any(is_flat)
    }

    /// Changes the copies of another prefab that are in this one. Returns how many there were.
    pub fn update_copies(&mut self, key: &str, old: &Self, new: &Self) -> usize {
        instances::update(&mut self.objects, key, &old.objects, &new.objects)
    }

    /// The same prefab after the file or folder `from` moved to `to`. None when it does not
    /// name it.
    pub fn after_move(&self, from: &str, to: &str) -> Option<Self> {
        let mut value = serde_json::to_value(self).ok()?;
        move_keys(&mut value, from, to).then(|| serde_json::from_value(value).ok())?
    }

    pub fn save(&self, path: &Path) -> Result<(), EngineError> {
        let failed = |reason: String| EngineError::Scene { path: path.to_path_buf(), reason };
        let text = serde_json::to_string_pretty(self).map_err(|e| failed(e.to_string()))?;
        // numbers such as NaN are written but can not be read again
        serde_json::from_str::<Self>(&text)
            .map_err(|e| failed(format!("not saved, a value is not a normal number ({e})")))?;
        write_whole(path, &text)
    }

    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let failed = |reason: &str| EngineError::Scene {
            path: path.to_path_buf(),
            reason: reason.to_string(),
        };
        let prefab: Self =
            serde_json::from_str(&read_text(path)?).map_err(|e| failed(&e.to_string()))?;
        if prefab.version > VERSION {
            return Err(failed("it was saved by a newer version of the engine"));
        }
        if prefab.objects.is_empty() {
            return Err(failed("there is no object in it"));
        }
        Ok(prefab)
    }
}

impl SceneData {
    /// Changes all copies of a prefab from its old version to the new one. A value that is
    /// different in a copy stays. Returns how many copies there were.
    pub fn update_copies(&mut self, key: &str, old: &PrefabData, new: &PrefabData) -> usize {
        instances::update(&mut self.objects, key, &old.objects, &new.objects)
    }

    /// The prefab that this object would be, with everything below it.
    pub fn prefab_of(&self, name: &str) -> Option<PrefabData> {
        PrefabData::new(instances::take(&self.objects, self.index_of(name)?))
    }

    /// The name of the first copy of this prefab.
    pub fn copy_of(&self, key: &str) -> Option<&str> {
        let copy = self.objects.iter().find(|object| object.prefab.as_deref() == Some(key))?;
        Some(&copy.name)
    }

    /// Makes one copy the same as its prefab again. Only its name and its place stay.
    pub fn revert_copy(&mut self, name: &str, prefab: &PrefabData) {
        if let Some(place) = self.index_of(name) {
            instances::revert(&mut self.objects, place, &prefab.objects);
        }
    }

    /// A scene to change a prefab: a copy of it with a camera and light.
    pub fn for_prefab(prefab: &PrefabData, key: &str) -> Self {
        let mut data = if prefab.is_flat() { Self::new_2d() } else { Self::new_3d() };
        let count = data.objects.len();
        for mut object in prefab.copy(key) {
            move_places(&mut object, count);
            data.objects.push(Rc::new(object));
        }
        data
    }
}

/// For objects that come after `count` others.
fn move_places(object: &mut ObjectData, count: usize) {
    if let ParentData::Object(place) = &mut object.parent {
        *place += count;
    }
    for_each_place(object, &mut |field| {
        if let FieldData::Object(Some(place)) = field {
            *place += count;
        }
    });
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::scene_file::ScriptData;

    const KEY: &str = "Prefabs/Car.prefab";

    fn object(name: &str, parent: ParentData, x: f32) -> ObjectData {
        ObjectData { parent, position: Vec3::X * x, ..ObjectData::new(name) }
    }

    fn script(target: usize, speed: f32) -> ScriptData {
        let fields = [
            ("speed".to_string(), FieldData::Float(speed)),
            ("target".to_string(), FieldData::Object(Some(target))),
        ];
        ScriptData { name: "Drive.lua".into(), active: true, fields: BTreeMap::from(fields) }
    }

    /// A car with two wheels, whose script knows the second one.
    fn car() -> PrefabData {
        let root = ObjectData { lua: vec![script(2, 1.0)], ..object("Car", ParentData::None, 9.0) };
        let wheel = |x| object("Wheel", ParentData::Object(0), x);
        PrefabData::new(vec![root, wheel(1.0), wheel(2.0)]).unwrap()
    }

    fn change(prefab: &PrefabData, change: impl Fn(&mut Vec<ObjectData>)) -> PrefabData {
        let mut objects = prefab.copy(KEY);
        change(&mut objects);
        PrefabData::new(objects).unwrap()
    }

    /// A house, a changed copy of the car and a tree that knows the car.
    fn street() -> SceneData {
        let mut data = SceneData::new_3d();
        data.objects.clear();
        data.objects.push(Rc::new(object("House", ParentData::None, 0.0)));
        for (place, mut object) in car().copy(KEY).into_iter().enumerate() {
            move_places(&mut object, 1);
            object.name = ["My Car", "Wheel (4)", "Wheel (7)"][place].into();
            if place == 0 {
                object.position = Vec3::Y;
                object.scale = Vec3::splat(3.0);
            }
            data.objects.push(Rc::new(object));
        }
        data.objects.push(Rc::new(object("Flag", ParentData::Object(1), 5.0)));
        let tree =
            ObjectData { lua: vec![script(3, 8.0)], ..object("Tree", ParentData::None, 0.0) };
        data.objects.push(Rc::new(tree));
        data
    }

    fn names(data: &SceneData) -> Vec<&str> {
        data.objects.iter().map(|object| object.name.as_str()).collect()
    }

    #[test]
    fn a_copy_gets_what_is_new_and_keeps_its_own_values() {
        let (old, mut street) = (car(), street());
        let new = change(&old, |car| {
            car[0].scale = Vec3::splat(2.0);
            car[0].layer = 3;
            car[0].lua[0].fields.insert("speed".into(), FieldData::Float(4.0));
            car[1].position = Vec3::Z;
            car.insert(1, object("Light", ParentData::Object(0), 0.0));
            car[0].lua[0].fields.insert("target".into(), FieldData::Object(Some(3)));
        });
        assert_eq!(street.update_copies(KEY, &old, &new), 1);
        assert_eq!(
            names(&street),
            ["House", "My Car", "Light", "Wheel (4)", "Wheel (7)", "Flag", "Tree"]
        );
        let root = &street.objects[1];
        assert_eq!((root.position, root.scale, root.layer), (Vec3::Y, Vec3::splat(3.0), 3));
        assert_eq!(root.prefab.as_deref(), Some(KEY));
        assert_eq!(root.lua[0].fields["speed"], FieldData::Float(4.0));
        assert_eq!(root.lua[0].fields["target"], FieldData::Object(Some(4)));
        assert_eq!(street.objects[3].position, Vec3::Z);
        assert_eq!(street.objects[5].parent, ParentData::Object(1));
        // another object still knows the second wheel
        assert_eq!(street.objects[6].lua[0].fields["target"], FieldData::Object(Some(4)));
        // once more changes nothing
        let before = street.clone();
        street.update_copies(KEY, &new, &new);
        assert_eq!(street, before);
    }

    #[test]
    fn a_part_that_was_deleted_stays_away() {
        let (old, mut street) = (car(), street());
        // the first wheel of this copy is gone
        street.objects.remove(2);
        for object in &mut street.objects {
            Rc::make_mut(object).lua.clear();
        }
        street.update_copies(KEY, &old, &change(&old, |car| car[0].layer = 1));
        // the one that is left counts as the first wheel, so nothing comes back
        assert_eq!(names(&street), ["House", "My Car", "Wheel (7)", "Flag", "Tree"]);

        // and what the prefab loses goes away, but not what was added
        let new = change(&old, |car| car.truncate(1));
        street.update_copies(KEY, &old, &new);
        assert_eq!(names(&street), ["House", "My Car", "Flag", "Tree"]);
        assert_eq!(street.objects[2].parent, ParentData::Object(1));
    }

    #[test]
    fn revert_keeps_only_the_name_and_the_place() {
        let mut street = street();
        street.revert_copy("My Car", &car());
        assert_eq!(names(&street), ["House", "My Car", "Wheel", "Wheel", "Tree"]);
        let root = &street.objects[1];
        assert_eq!((root.position, root.scale), (Vec3::Y, Vec3::ONE));
        assert_eq!(street.objects[4].lua[0].fields["target"], FieldData::Object(Some(3)));
    }

    #[test]
    fn a_changed_copy_becomes_the_prefab() {
        let (street, old) = (street(), car());
        let mut new = street.prefab_of("My Car").unwrap();
        new.keep_names_of(&old);
        let names: Vec<_> = new.objects.iter().map(|object| object.name.as_str()).collect();
        assert_eq!(names, ["Car", "Wheel", "Wheel", "Flag"]);
        assert_eq!((new.objects[0].position, new.objects[0].scale), (Vec3::ZERO, Vec3::splat(3.0)));
        assert_eq!(new.objects[0].lua[0].fields["target"], FieldData::Object(Some(2)));
        assert_eq!(new.objects[3].parent, ParentData::Object(0));
        assert_eq!(street.copy_of(KEY), Some("My Car"));
        // the copy that it comes from does not change
        let mut after = street.clone();
        after.update_copies(KEY, &old, &new);
        assert_eq!(after, street);
    }

    #[test]
    fn two_shapes_are_not_mixed() {
        use crate::geometry::Primitive;
        use crate::scene_file::MeshData;
        let with = |mesh| change(&car(), move |car| car[0].mesh = Some(MeshData::Primitive(mesh)));
        let (cube, plane) =
            (with(Primitive::Cube), with(Primitive::Plane { size: 2.0, segments: 1 }));
        let ball = Primitive::Sphere { radius: 1.0, segments: 8, rings: 8 };
        let mut data = SceneData::for_prefab(&with(ball), KEY);
        let old = with(Primitive::Capsule { radius: 1.0, height: 1.0, segments: 8, rings: 8 });
        data.update_copies(KEY, &old, &plane);
        let place = data.index_of("Car").unwrap();
        assert_eq!(data.objects[place].mesh, Some(MeshData::Primitive(ball)));
        data.update_copies(KEY, &with(ball), &cube);
        assert_eq!(data.objects[place].mesh, Some(MeshData::Primitive(Primitive::Cube)));
    }

    #[test]
    fn a_file_keeps_everything_and_moves_with_its_name() {
        let path = std::env::temp_dir().join(format!("void_prefab_{}.prefab", std::process::id()));
        let mut garage = PrefabData::new(vec![object("Garage", ParentData::None, 0.0)]).unwrap();
        let inside =
            ObjectData { prefab: Some(KEY.into()), ..object("Car", ParentData::Object(0), 1.) };
        garage.objects.push(Rc::new(inside));
        garage.save(&path).unwrap();
        assert_eq!(PrefabData::load(&path).unwrap(), garage);
        std::fs::remove_file(&path).unwrap();
        assert!(garage.contains(KEY) && !car().contains(KEY));
        let moved = garage.after_move("Prefabs", "Cars").unwrap();
        assert!(moved.contains("Cars/Car.prefab") && car().after_move("Prefabs", "Cars").is_none());
        assert_eq!(PrefabData::short_name(KEY), Some("Car"));
        assert_eq!((PrefabData::key_of("Car"), PrefabData::key_of(KEY)), (KEY.into(), KEY.into()));
    }
}
