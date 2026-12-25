use std::collections::HashMap;

use glam::{IVec3, Vec3};

use crate::camera::{Frustum, Sight, WorldBox};

/// The smallest areas are 2^4 = 16 units wide.
const SMALLEST: i32 = 4;

/// Big objects are in bigger areas, so an area is never much larger than its objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct AreaKey {
    size: i32,
    place: IVec3,
}

impl AreaKey {
    fn of(bounds: &WorldBox) -> Self {
        // an area is at least twice as wide as the objects in it
        let size = (bounds.half.max_element() * 4.0).log2().ceil() as i32;
        let size = size.max(SMALLEST);
        Self { size, place: (bounds.center / 2f32.powi(size)).floor().as_ivec3() }
    }
}

struct Area {
    items: Vec<(usize, WorldBox)>,
    /// Around all items.
    bounds: WorldBox,
    /// An item left or moved, so the bounds can be too big.
    old: bool,
}

fn around(items: &[(usize, WorldBox)]) -> WorldBox {
    let low = items.iter().map(|(_, b)| b.center - b.half).reduce(Vec3::min).unwrap_or_default();
    let high = items.iter().map(|(_, b)| b.center + b.half).reduce(Vec3::max).unwrap_or_default();
    WorldBox { center: (low + high) / 2.0, half: (high - low) / 2.0 }
}

/// The world in areas. When the camera does not see an area, all items in it are skipped.
#[derive(Default)]
pub(crate) struct Areas {
    areas: HashMap<AreaKey, Area>,
    /// Where each item is.
    places: HashMap<usize, (AreaKey, usize)>,
}

impl Areas {
    /// Adds an item, or moves it. The box must be finite.
    pub fn set(&mut self, item: usize, bounds: WorldBox) {
        let key = AreaKey::of(&bounds);
        if let Some((old_key, index)) = self.places.get(&item)
            && *old_key == key
            && let Some(area) = self.areas.get_mut(&key)
        {
            area.items[*index].1 = bounds;
            area.old = true;
            return;
        }
        self.remove(item);
        let area =
            self.areas.entry(key).or_insert_with(|| Area { items: Vec::new(), bounds, old: true });
        area.items.push((item, bounds));
        area.old = true;
        self.places.insert(item, (key, area.items.len() - 1));
    }

    pub fn remove(&mut self, item: usize) {
        let Some((key, index)) = self.places.remove(&item) else { return };
        let Some(area) = self.areas.get_mut(&key) else { return };
        area.items.swap_remove(index);
        area.old = true;
        // the last item took the free place
        if let Some((moved, _)) = area.items.get(index) {
            self.places.insert(*moved, (key, index));
        }
        if area.items.is_empty() {
            self.areas.remove(&key);
        }
    }

    /// Calls `found` for each item that the camera can see.
    pub fn visit(&mut self, frustum: &Frustum, mut found: impl FnMut(usize)) {
        for area in self.areas.values_mut() {
            if std::mem::take(&mut area.old) {
                area.bounds = around(&area.items);
            }
            let sight = frustum.look(area.bounds);
            if sight == Sight::Outside {
                continue;
            }
            for (item, bounds) in &area.items {
                if sight == Sight::Inside || frustum.look(*bounds) != Sight::Outside {
                    found(*item);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::proj::opengl;

    use super::*;

    /// Numbers that look random and are always the same.
    fn numbers() -> impl FnMut() -> f32 {
        let mut state = 7u32;
        move || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 8) as f32 / (1 << 24) as f32
        }
    }

    #[test]
    fn finds_the_same_items_as_a_search_of_all() {
        let mut next = numbers();
        let mut random_box = || WorldBox {
            center: Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * 300.0,
            half: Vec3::splat(next().powi(6) * 60.0),
        };
        let frustum = Frustum::new(opengl::perspective(1.2, 1.5, 0.1, 100.0));
        let mut areas = Areas::default();
        let mut boxes: Vec<_> = (0..800).map(|_| Some(random_box())).collect();
        for (item, bounds) in boxes.iter().enumerate() {
            areas.set(item, bounds.unwrap());
        }
        for round in 0..3 {
            let mut found = Vec::new();
            areas.visit(&frustum, |item| found.push(item));
            found.sort_unstable();
            let sees = |b: &Option<WorldBox>| b.is_some_and(|b| frustum.look(b) != Sight::Outside);
            let expected: Vec<_> = (0..boxes.len()).filter(|item| sees(&boxes[*item])).collect();
            assert!(!expected.is_empty() && found == expected);

            for item in (round..boxes.len()).step_by(3) {
                boxes[item] = (item % 2 == 0).then(&mut random_box);
                match boxes[item] {
                    Some(bounds) => areas.set(item, bounds),
                    None => areas.remove(item),
                }
            }
        }
        for item in 0..boxes.len() {
            areas.remove(item);
        }
        assert!(areas.areas.is_empty() && areas.places.is_empty());
    }
}
