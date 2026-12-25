use std::any::TypeId;

use glam::Vec3;

use crate::ecs::EngineObject;

/// The kinds of field the inspector can show.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Int(i32),
    Float(f32),
    Bool(bool),
    Vec3(Vec3),
    Text(String),
    /// Another object of the scene.
    Object(Option<EngineObject>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeededComponent {
    pub type_id: TypeId,
    pub name: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldInfo {
    pub name: &'static str,
    pub value: FieldValue,
    pub needed_component: Option<NeededComponent>,
}

/// The fields of a script. `#[derive(Behaviour)]` writes it, because Rust has no reflection
/// at run time.
pub trait Reflect {
    fn fields(&self) -> Vec<FieldInfo>;

    /// False when the field does not exist or has another type.
    fn set_field(&mut self, name: &str, value: FieldValue) -> bool;
}

/// A type that a field of a script can have.
pub trait FieldType {
    fn value(&self) -> FieldValue;

    /// False when the value has another type.
    fn set(&mut self, value: FieldValue) -> bool;

    /// The component that a chosen object must have.
    fn needed_component(&self) -> Option<NeededComponent> {
        None
    }
}

macro_rules! field_type {
    ($($type:ty => $variant:ident),+ $(,)?) => {
        $(
            impl FieldType for $type {
                fn value(&self) -> FieldValue {
                    FieldValue::$variant(self.clone())
                }

                fn set(&mut self, value: FieldValue) -> bool {
                    let FieldValue::$variant(value) = value else { return false };
                    *self = value;
                    true
                }
            }
        )+
    };
}

field_type!(i32 => Int, f32 => Float, bool => Bool, Vec3 => Vec3, String => Text);

#[macro_export]
macro_rules! reflect {
    ($type:ty: $($field:ident),+ $(,)?) => {
        impl $crate::reflect::Reflect for $type {
            fn fields(&self) -> Vec<$crate::reflect::FieldInfo> {
                vec![$($crate::reflect::FieldInfo {
                    name: stringify!($field).trim_start_matches("r#"),
                    value: $crate::reflect::FieldType::value(&self.$field),
                    needed_component:
                        $crate::reflect::FieldType::needed_component(&self.$field),
                }),+]
            }

            fn set_field(
                &mut self,
                name: &str,
                value: $crate::reflect::FieldValue,
            ) -> bool {
                $(if name == stringify!($field).trim_start_matches("r#") {
                    return $crate::reflect::FieldType::set(&mut self.$field, value);
                })+
                false
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::{Behaviour, ObjectRef, Ref};
    use crate::ecs::Scene;
    use crate::physics::Rigidbody;
    use crate::scripts::Script;

    #[test]
    fn lists_and_changes_only_the_shown_fields() {
        let mut script = Script::default();
        let names: Vec<_> = script.fields().iter().map(|field| field.name).collect();
        assert_eq!(names, ["position", "rotation", "rotation_speed", "abdo", "box"]);

        assert!(script.set_field("abdo", FieldValue::Int(9)));
        assert_eq!(script.abdo, 9);
        assert!(!script.set_field("abdo", FieldValue::Bool(true)));
        assert!(!script.set_field("speed", FieldValue::Int(1)));
    }

    #[derive(Default, Behaviour)]
    #[allow(dead_code)]
    struct Mixed {
        pub target: ObjectRef,
        pub body: Ref<Rigidbody>,
        pub callback: Option<fn() -> f32>,
        pub list: Vec<Vec3>,
        pub title: String,
        pub(crate) internal: f32,
        pub place: glam::Vec3,
        private: i32,
    }

    impl Behaviour for Mixed {}

    #[test]
    fn public_fields_of_other_types_are_left_out() {
        let mut mixed = Mixed::default();
        let names: Vec<_> = mixed.fields().iter().map(|field| field.name).collect();
        assert_eq!(names, ["target", "body", "title", "place"]);
        assert_eq!(mixed.fields()[1].needed_component.unwrap().name, "Rigidbody");
        assert!(mixed.set_field("title", FieldValue::Text("a".into())));
        assert_eq!(mixed.title, "a");
    }

    #[test]
    fn a_reference_ends_with_its_object() {
        let mut scene = Scene::empty(1.0);
        let object = scene.create_engine_object("a");
        let body = Ref::<Rigidbody>::new(object);
        assert!(body.get(&scene).is_none());
        scene.add_component(object, Rigidbody::with_mass(4.0));
        body.get_mut(&mut scene).unwrap().mass += 1.0;
        assert_eq!(body.get(&scene).unwrap().mass, 5.0);
        scene.destroy_engine_object(object);
        assert!(body.get(&scene).is_none() && body.object(&scene).is_none());
    }

    #[test]
    fn only_a_script_counts_as_a_script() {
        use crate::component::{NotAScript as _, ScriptCheck};
        let checks = [
            ScriptCheck::<Script>::IS_SCRIPT,
            ScriptCheck::<Rigidbody>::IS_SCRIPT,
            ScriptCheck::<Ref<Script>>::IS_SCRIPT,
        ];
        assert_eq!(checks, [true, false, false]);
    }
}
