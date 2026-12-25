use super::{Builder, MissingScripts, ObjectData};
use crate::assets::AssetLibrary;
use crate::component::{Component, ComponentRegistry};
use crate::ecs::{EngineObject, Scene};
use crate::scripting::FileScripts;

/// The order of the components in the Inspector, by name. A script in Lua or C# has the
/// name of its file. The components that are not in it come after the others.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComponentOrder {
    pub names: Vec<String>,
}

impl Component for ComponentOrder {}

/// One component with all its values, to put it on another object.
#[derive(Clone, Debug)]
pub struct ComponentCopy {
    name: String,
    data: ObjectData,
}

impl ComponentCopy {
    /// None when the object has no component with this name.
    pub fn new(
        scene: &mut Scene,
        registry: &ComponentRegistry,
        assets: &mut AssetLibrary,
        object: EngineObject,
        name: &str,
    ) -> Option<Self> {
        let mut data = super::scene_data::capture_alone(scene, registry, assets, object);
        data.keep_component(name).then(|| Self { name: name.to_string(), data })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Replaces the component with the same name, if there is one.
    pub fn paste(&self, builder: &mut Builder, scene: &mut Scene, object: EngineObject) {
        if self.name == "Transform" {
            let transform = scene.transform_mut(object);
            transform.position = self.data.position;
            transform.rotation = self.data.rotation;
            transform.scale = self.data.scale;
            return;
        }
        if let Some(scripts) = scene.get_component_mut::<FileScripts>(object) {
            scripts.scripts.retain(|script| script.file != self.name);
        }
        if let Some(missing) = scene.get_component_mut::<MissingScripts>(object) {
            missing.scripts.retain(|script| script.name != self.name);
        }
        builder.add_components(scene, object, &self.data);
    }
}
