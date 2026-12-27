use imgui::Ui;

use super::project_panel::accept_asset;
use super::style::px;
use super::{EditorContext, Selection, widgets};
use VOID::EngineContext;
use VOID::assets::AssetKind;
use VOID::audio::AudioSource;
use VOID::ecs::EngineObject;

const FARTHEST: f32 = 10_000.0;

/// Plays a file, or stops it when it already plays.
pub(super) fn toggle_preview(engine: &mut EngineContext, key: &str, volume: f32, pitch: f32) {
    if engine.audio.preview_time(key).is_some() {
        engine.audio.stop_preview();
    } else {
        engine.audio.preview(key, volume, pitch);
    }
}

/// `75.3` becomes `1:15`.
fn clock(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn draw_preview(ui: &Ui, engine: &mut EngineContext, source: &AudioSource, key: &str) {
    let time = engine.audio.preview_time(key);
    widgets::label(ui, "Preview");
    let text = if time.is_some() { "Stop" } else { "Play" };
    if ui.button_with_size(text, [px(64.0), 0.0]) {
        toggle_preview(engine, key, source.volume, source.pitch);
    }
    if let Some((time, length)) = time {
        ui.same_line();
        ui.text_disabled(format!("{} / {}", clock(time), clock(length)));
    }
}

pub(super) fn draw_audio_source(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let files = ctx.assets.files_of(AssetKind::Sound);
    let Some(source) = ctx.scene.get_component_mut::<AudioSource>(object) else { return };
    let options: Vec<_> = std::iter::once("None").chain(files.iter().map(String::as_str)).collect();
    let current = source.sound.clone().unwrap_or("None".to_string());
    if let Some(index) = widgets::combo(ui, "Sound", &current, &options) {
        source.sound = (index > 0).then(|| options[index].to_string());
    }
    if let Some((key, AssetKind::Sound)) = accept_asset(ui, ctx.assets) {
        source.sound = Some(key);
    }
    widgets::help(ui, "A wav, mp3, ogg or flac file. Drag it here from the Project panel");
    if let Some(key) = &source.sound {
        draw_preview(ui, ctx.engine, source, key);
    }
    widgets::slider(ui, "Volume", &mut source.volume);
    widgets::float(ui, "Pitch", &mut source.pitch, 0.1, 4.0, 0.01);
    widgets::help(ui, "2 is twice as high and twice as fast");
    widgets::checkbox(ui, "Play On Start", &mut source.play_on_start);
    widgets::checkbox(ui, "Looping", &mut source.looping);
    widgets::checkbox(ui, "3D Sound", &mut source.in_3d);
    widgets::help(
        ui,
        "On: it comes from this object, and the main camera hears it.\n\
         Off: it is equally loud everywhere, as music",
    );
    if source.in_3d {
        widgets::float(ui, "Near", &mut source.near, 0.01, FARTHEST, 0.05);
        widgets::help(ui, "Up to this distance it has its full volume");
        widgets::float(ui, "Far", &mut source.far, 0.02, FARTHEST, 0.1);
        widgets::help(ui, "From this distance on it is silent");
        source.far = source.far.max(source.near + 0.01);
    }
}

impl EditorContext<'_> {
    pub fn create_sound(&mut self, key: Option<&str>, parent: Option<EngineObject>) {
        let mut name = "Audio Source";
        if let Some(key) = key {
            let file = key.rsplit('/').next().unwrap_or(key);
            name = file.rsplit_once('.').map_or(file, |(name, _)| name);
        }
        let source = AudioSource { sound: key.map(str::to_string), ..Default::default() };
        let object = self.scene.create_engine_object(&self.scene.unique_name(name));
        self.scene.add_component(object, source);
        self.place_new(object, parent);
        *self.selection = Selection::Object(object);
    }

    /// The object plays this file from now on.
    pub fn set_sound(&mut self, object: EngineObject, key: &str) {
        match self.scene.get_component_mut::<AudioSource>(object) {
            Some(source) => source.sound = Some(key.to_string()),
            None => self.scene.add_component(object, AudioSource::new(key)),
        }
        *self.selection = Selection::Object(object);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_easy_to_read() {
        assert_eq!([0.4, 9.9, 75.3, -1.0].map(clock), ["0:00", "0:09", "1:15", "0:00"]);
    }
}
