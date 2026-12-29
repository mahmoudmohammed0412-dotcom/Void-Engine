use std::collections::HashMap;
use std::rc::Rc;
use std::time::SystemTime;

use glam::Vec3;

use crate::assets::AssetLibrary;
use crate::component::{ComponentRegistry, ScriptContext};
use crate::ecs::{EngineObject, Scene};
use crate::scene_file::{Builder, PrefabData};
use crate::{EngineContext, EngineError};

/// What scripts need to make copies of prefabs.
#[derive(Default)]
pub struct Prefabs {
    /// Only there while a scene runs, see `run_scene`.
    library: Option<(ComponentRegistry, AssetLibrary)>,
    /// The files that were read, and when they were changed.
    known: HashMap<String, (Option<SystemTime>, Rc<PrefabData>)>,
}

/// Runs one frame of the scene. Its scripts can use the prefabs of the library.
pub fn run_scene(
    scene: &mut Scene,
    ctx: &mut EngineContext,
    registry: &mut ComponentRegistry,
    assets: &mut AssetLibrary,
) {
    let stand_in = assets.stand_in();
    let lent = (std::mem::take(registry), std::mem::replace(assets, stand_in));
    ctx.prefabs.library = Some(lent);
    scene.update(ctx);
    if let Some(lent) = ctx.prefabs.library.take() {
        (*registry, *assets) = lent;
    }
}

impl Prefabs {
    fn load(&mut self, assets: &AssetLibrary, key: &str) -> Result<Rc<PrefabData>, EngineError> {
        let path = assets.path_of(key);
        let time = std::fs::metadata(&path).and_then(|data| data.modified()).ok();
        if let Some((_, prefab)) = self.known.get(key).filter(|(known, _)| *known == time) {
            return Ok(prefab.clone());
        }
        let prefab = Rc::new(PrefabData::load(&path)?);
        self.known.insert(key.to_string(), (time, prefab.clone()));
        Ok(prefab)
    }
}

/// `Enemy` is the same as `Prefabs/Enemy.prefab`. Without a position it stays in the middle.
pub(crate) fn spawn(
    ctx: &mut ScriptContext,
    name: &str,
    position: Option<Vec3>,
) -> Result<EngineObject, String> {
    let key = PrefabData::key_of(name.trim());
    // nobody else needs it until the copy is there
    let Some((registry, mut assets)) = ctx.engine.prefabs.library.take() else {
        return Err("prefabs only work in the scene of a project".to_string());
    };
    let result = match ctx.engine.prefabs.load(&assets, &key) {
        Ok(prefab) => {
            let mut builder =
                Builder { engine: ctx.engine, registry: &registry, assets: &mut assets };
            let object = builder.add(ctx.scene, &prefab.copy(&key), None);
            object.ok_or_else(|| format!("the prefab {key} is empty"))
        }
        Err(e) => Err(format!("the prefab {name} can not be used: {e}")),
    };
    ctx.engine.prefabs.library = Some((registry, assets));
    let object = result?;
    if let Some(position) = position {
        ctx.scene.transform_mut(object).position = position;
    }
    Ok(object)
}

/// A project folder with the prefab `Enemy`, which has a gun and the script `Hunt`.
#[cfg(test)]
pub(crate) fn write_enemy(folder: &std::path::Path) -> (ComponentRegistry, AssetLibrary) {
    let objects = r#"{"version": 11, "objects": [
        {"name": "Enemy", "active": true, "parent": "None", "position": [0, 0, 0],
            "rotation": [0, 0, 0], "scale": [1, 1, 1], "mesh": null, "render": false,
            "material": null, "scripts": [], "rigidbody": null, "collider": null,
            "lua": [{"name": "Scripts/Hunt.lua", "active": true, "fields": {}}]},
        {"name": "Gun", "active": true, "parent": {"Object": 0}, "position": [0, 0, 1],
            "rotation": [0, 0, 0], "scale": [1, 1, 1], "mesh": null, "render": false,
            "material": null, "scripts": [], "rigidbody": null, "collider": null}]}"#;
    let path = folder.join(PrefabData::key_of("Enemy"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, objects).unwrap();
    (ComponentRegistry::default(), AssetLibrary::for_tests(folder))
}
