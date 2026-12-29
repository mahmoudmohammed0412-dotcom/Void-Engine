//! Brings a change of a prefab to its copies. What was changed in a copy stays.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{Map, Value};

use super::{FieldData, ObjectData, ParentData};

/// Between the names of a path, because a name can have a `/`.
const BELOW: char = '\u{1}';
/// The places of objects that do not belong to the copy start here.
const OUTSIDE: usize = 1 << 40;
/// A copy never takes these from the prefab.
const KEPT: [&str; 2] = ["name", "parent"];

pub(super) type Objects = Vec<Rc<ObjectData>>;

/// An object and everything below it. The same object has the same path in all copies.
/// All places in the objects are numbers of `Numbers`, or an old place after `OUTSIDE`.
type Tree = Vec<(String, ObjectData)>;

#[derive(Default)]
struct Numbers(HashMap<String, usize>);

impl Numbers {
    fn of(&mut self, path: &str) -> usize {
        if let Some(number) = self.0.get(path) {
            return *number;
        }
        self.0.insert(path.to_string(), self.0.len());
        self.0.len() - 1
    }
}

/// `Wheel (2)` is a `Wheel`, because all names in a scene are different.
fn base_name(name: &str) -> &str {
    let base = name.strip_suffix(')').and_then(|name| name.rsplit_once(" ("));
    let is_number = |number: &str| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    base.filter(|(_, number)| is_number(number)).map_or(name, |(base, _)| base)
}

fn parent_path(path: &str) -> &str {
    path.rsplit_once(BELOW).map_or("", |(parent, _)| parent)
}

pub(super) fn for_each_place(object: &mut ObjectData, change: &mut impl FnMut(&mut FieldData)) {
    let scripts = object.scripts.iter_mut().chain(&mut object.lua);
    scripts.flat_map(|script| script.fields.values_mut()).for_each(change);
}

fn renumber(object: &mut ObjectData, number: impl Fn(usize) -> Option<usize>) {
    if let ParentData::Object(place) = object.parent {
        object.parent = number(place).map_or(ParentData::None, ParentData::Object);
    }
    for_each_place(object, &mut |field| {
        if let FieldData::Object(Some(place)) = field {
            *field = FieldData::Object(number(*place));
        }
    });
}

/// The places of the objects of a tree with their paths. The first one has an empty path.
fn paths(objects: &[Rc<ObjectData>], root: usize) -> Vec<(usize, String)> {
    let mut found = vec![(root, String::new())];
    let mut known = HashMap::from([(root, String::new())]);
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (place, object) in objects.iter().enumerate().skip(root + 1) {
        let ParentData::Object(parent) = object.parent else { continue };
        let Some(parent) = known.get(&parent) else { continue };
        let name = format!("{parent}{BELOW}{}", base_name(&object.name));
        let count = counts.entry(name.clone()).or_default();
        let path = format!("{name}#{count}");
        *count += 1;
        known.insert(place, path.clone());
        found.push((place, path));
    }
    found
}

fn tree(objects: &[Rc<ObjectData>], root: usize, numbers: &mut Numbers) -> Tree {
    let paths = paths(objects, root);
    let places: HashMap<_, _> =
        paths.iter().map(|(place, path)| (*place, numbers.of(path))).collect();
    let take = |(place, path): (usize, String)| {
        let mut object = objects[place].as_ref().clone();
        renumber(&mut object, |place| Some(places.get(&place).copied().unwrap_or(OUTSIDE + place)));
        (path, object)
    };
    paths.into_iter().map(take).collect()
}

/// Lists such as the scripts are compared by name.
fn by_name(value: &Value) -> Option<Map<String, Value>> {
    let values = value.as_array()?;
    let mut named = Map::new();
    for value in values {
        let name = value.get("name")?.as_str()?;
        if named.insert(name.to_string(), value.clone()).is_some() {
            return None;
        }
    }
    Some(named)
}

fn merge_maps(
    old: &Map<String, Value>,
    new: &Map<String, Value>,
    own: &Map<String, Value>,
) -> Map<String, Value> {
    let mut names: Vec<&String> = own.keys().collect();
    names.extend(new.keys().filter(|name| !own.contains_key(*name)));
    let merge = |name: &String| {
        let value = merge(old.get(name), new.get(name), own.get(name))?;
        Some((name.clone(), value))
    };
    names.into_iter().filter_map(merge).collect()
}

/// The new value, unless the copy has another one than the old prefab. None is a value that
/// is not there.
fn merge(old: Option<&Value>, new: Option<&Value>, own: Option<&Value>) -> Option<Value> {
    if own == old {
        return new.cloned();
    }
    if new == old {
        return own.cloned();
    }
    let (Some(old), Some(new), Some(own)) = (old, new, own) else { return own.cloned() };
    if let (Value::Object(old), Value::Object(new), Value::Object(own)) = (old, new, own) {
        return Some(Value::Object(merge_maps(old, new, own)));
    }
    if let (Some(old), Some(new), Some(own)) = (by_name(old), by_name(new), by_name(own)) {
        let merged = merge_maps(&old, &new, &own);
        return Some(Value::Array(merged.into_iter().map(|(_, value)| value).collect()));
    }
    // the numbers of a place or a color
    if let (Value::Array(old), Value::Array(new), Value::Array(own)) = (old, new, own)
        && old.len() == new.len()
        && new.len() == own.len()
        && new.iter().chain(own).all(Value::is_number)
    {
        let parts = old.iter().zip(new).zip(own);
        let part = |((old, new), own)| merge(Some(old), Some(new), Some(own));
        return Some(Value::Array(parts.filter_map(part).collect()));
    }
    Some(own.clone())
}

fn fields(object: &ObjectData) -> Option<Map<String, Value>> {
    match serde_json::to_value(object).ok()? {
        Value::Object(fields) => Some(fields),
        _ => None,
    }
}

fn merge_object(old: &ObjectData, new: &ObjectData, own: &ObjectData, is_root: bool) -> ObjectData {
    let (Some(old), Some(new), Some(mut result)) = (fields(old), fields(new), fields(own)) else {
        return own.clone();
    };
    let mut object = own.clone();
    let mut names: Vec<_> = result.keys().cloned().collect();
    names.extend(new.keys().filter(|name| !result.contains_key(*name)).cloned());
    for name in names {
        // the parent is in the path, so it is the same one
        if KEPT.contains(&name.as_str()) || (is_root && name == "prefab") {
            continue;
        }
        let before = result.get(&name).cloned();
        let merged = merge(old.get(&name), new.get(&name), before.as_ref());
        if merged == before {
            continue;
        }
        let mut put = |value: Option<Value>| match value {
            Some(value) => drop(result.insert(name.clone(), value)),
            None => drop(result.remove(&name)),
        };
        put(merged);
        // two different kinds do not always fit together, then the copy keeps its own
        match serde_json::from_value(Value::Object(result.clone())) {
            Ok(fits) => object = fits,
            Err(_) => match before {
                Some(before) => drop(result.insert(name, before)),
                None => drop(result.remove(&name)),
            },
        }
    }
    object
}

fn merge_trees(old: Tree, new: Tree, own: Tree) -> Tree {
    let old: HashMap<_, _> = old.into_iter().collect();
    let in_new: HashSet<_> = new.iter().map(|(path, _)| path.clone()).collect();
    let mut own_objects: HashMap<_, _> = own.iter().cloned().collect();
    let mut found = HashSet::new();
    let mut result = Tree::new();
    for (path, new) in new {
        let object = match (own_objects.remove(&path), old.get(&path)) {
            (Some(own), Some(old)) => merge_object(old, &new, &own, path.is_empty()),
            (Some(own), None) => own,
            // it was deleted in the copy
            (None, Some(_)) => continue,
            (None, None) => new,
        };
        if path.is_empty() || found.contains(parent_path(&path)) {
            found.insert(path.clone());
            result.push((path, object));
        }
    }
    for (path, object) in own {
        // the others were in the prefab, but are not any more
        let was_added = !in_new.contains(&path) && !old.contains_key(&path);
        if was_added && found.contains(parent_path(&path)) {
            found.insert(path.clone());
            result.push((path, object));
        }
    }
    result
}

/// Puts another tree where the one of `root` is, and corrects all places.
fn replace_tree(objects: &mut Objects, root: usize, tree: Tree, numbers: &mut Numbers) {
    let removed: HashSet<_> = paths(objects, root).into_iter().map(|(place, _)| place).collect();
    // what the others know about the old objects
    let mut old_places: HashMap<usize, usize> = HashMap::new();
    for (place, path) in paths(objects, root) {
        old_places.insert(place, numbers.of(&path));
    }
    enum From {
        Outside(usize),
        Tree(usize),
    }
    let mut from = Vec::new();
    let mut result: Vec<Rc<ObjectData>> = Vec::with_capacity(objects.len());
    let mut tree = Some(tree);
    for (place, object) in objects.iter().enumerate() {
        if place == root {
            for (path, object) in tree.take().unwrap_or_default() {
                from.push(From::Tree(numbers.of(&path)));
                result.push(Rc::new(object));
            }
        } else if !removed.contains(&place) {
            from.push(From::Outside(place));
            result.push(object.clone());
        }
    }
    let (mut outside, mut inside) = (HashMap::new(), HashMap::new());
    for (place, from) in from.iter().enumerate() {
        match from {
            From::Outside(old) => outside.insert(*old, place),
            From::Tree(number) => inside.insert(*number, place),
        };
    }
    for (object, from) in result.iter_mut().zip(&from) {
        let mut changed = object.as_ref().clone();
        renumber(&mut changed, |place| match from {
            From::Tree(_) if place < OUTSIDE => inside.get(&place).copied(),
            From::Tree(_) => outside.get(&(place - OUTSIDE)).copied(),
            From::Outside(_) => match old_places.get(&place) {
                Some(number) => inside.get(number).copied(),
                None => outside.get(&place).copied(),
            },
        });
        // the undo steps share the ones that are the same
        if changed != **object {
            *object = Rc::new(changed);
        }
    }
    *objects = result;
}

/// Changes all copies of the prefab from its old objects to the new ones. Returns how many.
pub(super) fn update(
    objects: &mut Objects,
    key: &str,
    old: &[Rc<ObjectData>],
    new: &[Rc<ObjectData>],
) -> usize {
    let mut count = 0;
    let mut place = 0;
    while place < objects.len() {
        if objects[place].prefab.as_deref() == Some(key) {
            let mut numbers = Numbers::default();
            let old = tree(old, 0, &mut numbers);
            let new = tree(new, 0, &mut numbers);
            let own = tree(objects, place, &mut numbers);
            let merged = merge_trees(old, new, own);
            replace_tree(objects, place, merged, &mut numbers);
            count += 1;
        }
        place += 1;
    }
    count
}

/// Makes one copy the same as the prefab again. Only its name and its place stay.
pub(super) fn revert(objects: &mut Objects, place: usize, prefab: &[Rc<ObjectData>]) {
    let mut numbers = Numbers::default();
    let mut new = tree(prefab, 0, &mut numbers);
    let own = tree(objects, place, &mut numbers);
    if let (Some((_, new)), Some((_, own))) = (new.first_mut(), own.first()) {
        new.name = own.name.clone();
        new.parent = own.parent;
        new.prefab = own.prefab.clone();
        (new.position, new.rotation) = (own.position, own.rotation);
    }
    replace_tree(objects, place, new, &mut numbers);
}

/// An object with everything below it. Its scripts forget the objects outside.
pub(super) fn take(objects: &[Rc<ObjectData>], root: usize) -> Vec<ObjectData> {
    let paths = paths(objects, root);
    let places: HashMap<_, _> =
        paths.iter().enumerate().map(|(new, (old, _))| (*old, new)).collect();
    let take = |(place, _): &(usize, String)| {
        let mut object = objects[*place].as_ref().clone();
        renumber(&mut object, |place| places.get(&place).copied());
        object
    };
    paths.iter().map(take).collect()
}

/// Gives the objects the names that they have in the other tree.
pub(super) fn keep_names(objects: &mut Objects, old: &[Rc<ObjectData>]) {
    let names: HashMap<_, _> =
        paths(old, 0).into_iter().map(|(place, path)| (path, &old[place].name)).collect();
    for (place, path) in paths(objects, 0) {
        if let Some(name) = names.get(&path) {
            Rc::make_mut(&mut objects[place]).name = (*name).clone();
        }
    }
}
