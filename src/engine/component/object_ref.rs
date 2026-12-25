use std::any::TypeId;
use std::marker::PhantomData;

use super::{Behaviour, Component};
use crate::ecs::{EngineObject, Scene};
use crate::reflect::{FieldType, FieldValue, NeededComponent};

/// A field of a script that points to another object. Drag one on it in the Inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectRef(Option<EngineObject>);

impl ObjectRef {
    pub fn new(object: EngineObject) -> Self {
        Self(Some(object))
    }

    /// None when nothing was chosen, or when the object is destroyed.
    pub fn get(self, scene: &Scene) -> Option<EngineObject> {
        self.0.filter(|object| scene.contains(*object))
    }
}

impl FieldType for ObjectRef {
    fn value(&self) -> FieldValue {
        FieldValue::Object(self.0)
    }

    fn set(&mut self, value: FieldValue) -> bool {
        let FieldValue::Object(object) = value else { return false };
        self.0 = object;
        true
    }
}

/// Points to a component of another object, such as `Ref<Rigidbody>` or `Ref<MyScript>`.
pub struct Ref<T> {
    object: ObjectRef,
    component: PhantomData<fn() -> T>,
}

// a derive would also ask for T: Default and T: Clone
impl<T> Default for Ref<T> {
    fn default() -> Self {
        Self { object: ObjectRef::default(), component: PhantomData }
    }
}

impl<T> Copy for Ref<T> {}

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Component> Ref<T> {
    pub fn new(object: EngineObject) -> Self {
        Self { object: ObjectRef::new(object), component: PhantomData }
    }

    /// The object that has the component.
    pub fn object(self, scene: &Scene) -> Option<EngineObject> {
        self.object.get(scene)
    }

    /// None when nothing was chosen, or when it is destroyed.
    pub fn get(self, scene: &Scene) -> Option<&T> {
        scene.get_component(self.object(scene)?)
    }

    pub fn get_mut(self, scene: &mut Scene) -> Option<&mut T> {
        let object = self.object(scene)?;
        scene.get_component_mut(object)
    }
}

impl<T: Component> FieldType for Ref<T> {
    fn value(&self) -> FieldValue {
        self.object.value()
    }

    fn set(&mut self, value: FieldValue) -> bool {
        self.object.set(value)
    }

    fn needed_component(&self) -> Option<NeededComponent> {
        let name = std::any::type_name::<T>();
        let name = name.rsplit("::").next().unwrap_or(name);
        Some(NeededComponent { type_id: TypeId::of::<T>(), name })
    }
}

/// Tells `#[derive(Behaviour)]` if the type of a field is a script. Only a script has the
/// constant of its own, any other type uses the one of `NotAScript`.
#[doc(hidden)]
pub struct ScriptCheck<T>(PhantomData<T>);

impl<T: Behaviour> ScriptCheck<T> {
    pub const IS_SCRIPT: bool = true;
}

#[doc(hidden)]
pub trait NotAScript {
    const IS_SCRIPT: bool = false;
}

impl<T> NotAScript for ScriptCheck<T> {}
