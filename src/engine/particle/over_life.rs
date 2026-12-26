use std::ops::{Add, Mul};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LifeKey<T> {
    /// 0 is when a particle appears, and 1 when it is gone.
    pub time: f32,
    pub value: T,
}

/// A value that changes while a particle lives. Between two keys it is mixed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OverLife<T> {
    /// From the lowest time to the highest one.
    pub keys: Vec<LifeKey<T>>,
}

impl<T: Copy + Add<Output = T> + Mul<f32, Output = T>> OverLife<T> {
    pub fn new(keys: &[(f32, T)]) -> Self {
        let keys = keys.iter().map(|&(time, value)| LifeKey { time, value }).collect();
        let mut over_life = Self { keys };
        over_life.sort();
        over_life
    }

    /// From one value to another one.
    pub fn line(from: T, to: T) -> Self {
        Self::new(&[(0.0, from), (1.0, to)])
    }

    pub fn sort(&mut self) {
        self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    /// None without keys.
    pub fn at(&self, time: f32) -> Option<T> {
        let next = self.keys.iter().position(|key| key.time > time);
        let next = next.unwrap_or(self.keys.len());
        let (Some(after), Some(before)) =
            (self.keys.get(next), next.checked_sub(1).map(|index| self.keys[index]))
        else {
            // before the first key or behind the last one
            return if next == 0 { self.keys.first() } else { self.keys.last() }.map(|k| k.value);
        };
        let part = (time - before.time) / (after.time - before.time);
        Some(before.value * (1.0 - part) + after.value * part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_mixed_between_the_keys() {
        let sizes = OverLife::new(&[(0.8, 4.0), (0.2, 2.0)]);
        assert_eq!(sizes.at(0.0), Some(2.0));
        assert_eq!(sizes.at(0.5), Some(3.0));
        assert_eq!(sizes.at(0.8), Some(4.0));
        assert_eq!(sizes.at(1.0), Some(4.0));
        // a jump
        assert_eq!(OverLife::new(&[(0.5, 1.0), (0.5, 9.0)]).at(0.5), Some(9.0));
        assert_eq!(OverLife::<f32>::new(&[]).at(0.5), None);
    }
}
