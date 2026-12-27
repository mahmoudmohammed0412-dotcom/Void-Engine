use std::fmt::{Debug, Formatter, Result};
use std::ops::{Deref, DerefMut};

/// What a component only needs while it runs. It is not saved: a copy starts from the beginning,
/// and two components with the same settings are equal.
#[derive(Default)]
pub struct Live<T>(T);

impl<T: Default> Clone for Live<T> {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl<T> PartialEq for Live<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> Debug for Live<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("Live")
    }
}

impl<T> Deref for Live<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Live<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
