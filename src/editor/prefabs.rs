//! Prefabs in the editor: makes copies of them, and brings a change to all copies.

use imgui::Ui;

use super::icons::{self, Icon};
use super::style::{self, px};
use super::{EditorContext, Request, Selection, widgets};
use VOID::EngineError;
use VOID::assets::{AssetKind, AssetLibrary, PREFAB_EXTENSION, PREFAB_FOLDER};
use VOID::component::Parent;
use VOID::ecs::{EngineObject, Scene};
use VOID::imgui::visual;
use VOID::scene_file::{PrefabData, PrefabLink, SceneData};

pub(super) fn is_prefab(key: &str) -> bool {
    key.rsplit_once('.').is_some_and(|(_, extension)| extension == PREFAB_EXTENSION)
}

/// The first object of the copy that the object is in, and the key of the prefab.
pub(super) fn copy_with(scene: &Scene, object: EngineObject) -> Option<(EngineObject, String)> {
    let mut place = Some(object);
    while let Some(object) = place {
        if let Some(link) = scene.get_component::<PrefabLink>(object) {
            return Some((object, link.key.clone()));
        }
        place = match scene.transform(object).parent() {
            Some(Parent::Object(parent)) => Some(parent),
            _ => None,
        };
    }
    None
}

/// A key that is free, for the name of an object. An empty folder is the one for prefabs.
pub(super) fn free_key(assets: &AssetLibrary, folder: &str, name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let name = name.trim().trim_matches('.');
    let name = if name.is_empty() { "Prefab" } else { name };
    let folder = if folder.is_empty() { format!("{PREFAB_FOLDER}/") } else { folder.to_string() };
    let names = std::iter::once(name.to_string()).chain((1..).map(|n| format!("{name} {n}")));
    let mut keys = names.map(|name| format!("{folder}{name}.{PREFAB_EXTENSION}"));
    keys.find(|key| !assets.path_of(key).exists()).unwrap_or_default()
}

/// Brings the change to the copies in all scenes and in the other prefabs. Returns how many
/// files have changed.
pub(super) fn update_files(
    assets: &AssetLibrary,
    key: &str,
    old: &PrefabData,
    new: &PrefabData,
) -> usize {
    let scene = |file: &str| -> Result<bool, EngineError> {
        let path = assets.path_of(file);
        let (mut data, view) = SceneData::load(&path)?;
        let has_copy = data.update_copies(key, old, new) > 0;
        if has_copy {
            data.save(view, &path)?;
        }
        Ok(has_copy)
    };
    let prefab = |file: &str| -> Result<bool, EngineError> {
        let path = assets.path_of(file);
        let mut data = PrefabData::load(&path)?;
        let has_copy = data.update_copies(key, old, new) > 0;
        if has_copy {
            data.save(&path)?;
        }
        Ok(has_copy)
    };
    let mut count = 0;
    for (file, kind) in assets.files().filter(|(file, _)| *file != key) {
        let result = match kind {
            AssetKind::Scene => scene(file),
            AssetKind::Prefab => prefab(file),
            _ => continue,
        };
        match result {
            Ok(has_copy) => count += usize::from(has_copy),
            Err(e) => report!(Error, "{e}"),
        }
    }
    count
}

impl EditorContext<'_> {
    /// Adds a copy of a prefab to the scene.
    pub fn add_prefab(&mut self, key: &str, parent: Option<EngineObject>) {
        let prefab = match PrefabData::load(&self.assets.path_of(key)) {
            Ok(prefab) => prefab,
            Err(e) => {
                self.requests.push(Request::Message(e.to_string()));
                return;
            }
        };
        let Some(object) = self.add_objects(&prefab.copy(key), None) else { return };
        let transform = self.scene.transform(object);
        let (rotation, scale) = (transform.rotation, transform.scale);
        self.place_new(object, parent);
        let transform = self.scene.transform_mut(object);
        (transform.rotation, transform.scale) = (rotation, scale);
        *self.selection = Selection::Object(object);
    }
}

/// What the Inspector shows for an object of a copy.
pub(super) fn draw_link(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let Some((root, key)) = copy_with(ctx.scene, object) else { return };
    let name = PrefabData::short_name(&key).unwrap_or(&key).to_string();
    let exists = ctx.assets.path_of(&key).is_file();
    let icon = px(style::get().panels.icon);
    let [x, y] = ui.cursor_screen_pos();
    let middle = glam::Vec2::new(x + icon / 2.0, y + ui.text_line_height() / 2.0);
    icons::draw(ui, Icon::Prefab, middle, icon, 1.0);
    ui.dummy([icon, ui.text_line_height()]);
    ui.same_line();
    if !exists {
        ui.text_colored(style::get().colors.error.array(), format!("{name} is missing"));
    } else if root == object {
        ui.text(format!("Prefab {}", visual(&name)));
    } else {
        ui.text_disabled(format!("Part of the prefab {}", visual(&name)));
    }
    if root != object {
        if ui.small_button("Select Prefab") {
            *ctx.selection = Selection::Object(root);
        }
        return;
    }

    // while playing the scene is only a copy
    let _stopped = ui.begin_disabled(ctx.scene.is_playing());
    let missing = ui.begin_disabled(!exists);
    if ui.small_button("Open") {
        ctx.requests.push(Request::OpenScene(key.clone()));
    }
    widgets::help(ui, "Change the prefab itself");
    ui.same_line();
    if ui.small_button("Apply") {
        ctx.requests.push(Request::ApplyPrefab(root));
    }
    widgets::help(ui, "Give the changes of this copy to the prefab and to all other copies");
    ui.same_line();
    if ui.small_button("Revert") {
        ctx.requests.push(Request::RevertPrefab(root));
    }
    widgets::help(ui, "Make this copy the same as the prefab again");
    missing.end();
    ui.same_line();
    if ui.small_button("Unpack") {
        ctx.scene.remove_component::<PrefabLink>(root);
    }
    widgets::help(ui, "Make it a normal object that does not follow the prefab");
}
