mod behaviour;
mod component_registry;
mod material;
mod mesh;
mod mesh_render;
mod object_ref;
mod script_call;
mod transform;

use std::any::Any;

use crate::reflect::Reflect;

pub use behaviour::{Behaviour, ScriptContext};
pub use component_registry::{ComponentRegistry, ScriptEntry};
pub use material::Material;
pub use mesh::{Mesh, MeshSource};
pub use mesh_render::MeshRender;
pub use object_ref::{NotAScript, ObjectRef, Ref, ScriptCheck};
/// `#[derive(Behaviour)]`, for the structs of the scripts.
pub use opengl_macros::Behaviour;
pub use script_call::{ScriptCall, ScriptPanic, guard, run_script};
pub use transform::{Parent, Transform};

/// Data that can be added to an engine object, one of each type per object.
pub trait Component: Any {
    fn name(&self) -> &'static str {
        let name = std::any::type_name::<Self>();
        name.rsplit("::").next().unwrap_or(name)
    }

    /// Scripts return themselves here, `#[derive(Behaviour)]` writes it.
    fn as_behaviour(&mut self) -> Option<&mut dyn Behaviour> {
        None
    }

    /// Asks a script to do something, `#[derive(Behaviour)]` writes it.
    fn run_script(
        &mut self,
        _ctx: &mut ScriptContext,
        _call: ScriptCall,
    ) -> Result<(), ScriptPanic> {
        Ok(())
    }

    /// The fields the inspector can show, `#[derive(Behaviour)]` writes it.
    fn as_reflect(&mut self) -> Option<&mut dyn Reflect> {
        None
    }
}

/// What `#[derive(Behaviour)]` writes: `behaviour!(Script)`, or
/// `behaviour!(Script: speed, position)` with the fields for the inspector.
#[macro_export]
macro_rules! behaviour {
    (@run) => {
        fn as_behaviour(&mut self) -> Option<&mut dyn $crate::component::Behaviour> {
            Some(self)
        }

        fn run_script(
            &mut self,
            ctx: &mut $crate::component::ScriptContext,
            call: $crate::component::ScriptCall,
        ) -> Result<(), $crate::component::ScriptPanic> {
            $crate::component::run_script(self, ctx, call)
        }
    };
    ($script:ty) => {
        impl $crate::component::Component for $script {
            $crate::behaviour!(@run);
        }
    };
    ($script:ty: $($field:ident),+ $(,)?) => {
        $crate::reflect!($script: $($field),+);

        impl $crate::component::Component for $script {
            $crate::behaviour!(@run);

            fn as_reflect(&mut self) -> Option<&mut dyn $crate::reflect::Reflect> {
                Some(self)
            }
        }
    };
}
