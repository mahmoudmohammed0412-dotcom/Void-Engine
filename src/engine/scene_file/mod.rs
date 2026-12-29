//! Scenes and prefabs as data: saving, loading, undo and Play use it.

mod component_copy;
mod instances;
mod prefab;
mod scene_data;
mod scene_view;

pub use component_copy::{ComponentCopy, ComponentOrder};
pub use prefab::{PrefabData, PrefabLink};
pub use scene_data::{
    Builder, FieldData, MaterialData, MeshData, MissingScripts, ObjectData, ParentData, Saved,
    SceneData, ScriptData, UiData, UniformData, capture_object, short_scene_name,
};
pub use scene_view::SceneView;
