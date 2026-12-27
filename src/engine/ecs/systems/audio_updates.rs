use std::any::TypeId;
use std::collections::HashSet;

use super::SystemBase;
use crate::EngineContext;
use crate::audio::{Audio, AudioSource, Listener, Order};
use crate::camera::Camera;
use crate::component::Transform;
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentListener, EngineObject};
use crate::vfx::{EffectPart, EffectPlayer};

/// Plays the sounds of the scripts and the AudioSources. It runs after everything that can
/// start one. While the scene does not play, only the preview of the editor is heard.
#[derive(Default)]
pub struct AudioUpdates;

fn update(scene: &mut Scene, object: EngineObject, audio: &mut Audio) {
    let on = scene.is_playing()
        && scene.is_active(object)
        && scene.is_component_active(object, TypeId::of::<AudioSource>());
    let place = scene.get_component::<Transform>(object);
    let place = place.map(|transform| transform.world_matrix().w_axis.truncate());
    // the effect starts it
    let led = scene.get_component::<EffectPart>(object).is_some()
        && EffectPlayer::of(scene, object).is_some();
    let Some(source) = scene.get_component_mut::<AudioSource>(object) else { return };
    if !on {
        // it starts from the beginning when it is switched on again
        source.live = Default::default();
        return;
    }
    if !std::mem::replace(&mut source.live.started, true)
        && source.play_on_start
        && !led
        && source.live.order.is_none()
    {
        source.play();
    }
    let settings = source.settings(place);
    match source.live.order.take() {
        Some(Order::Play) => {
            match source.live.voice.filter(|_| source.live.paused) {
                Some(voice) => audio.pause(voice, false),
                None => {
                    let sound = source.sound.as_deref();
                    source.live.voice = sound.and_then(|sound| audio.start(sound, settings));
                }
            }
            source.live.paused = false;
        }
        Some(Order::Pause) => {
            if let Some(voice) = source.live.voice {
                audio.pause(voice, true);
                source.live.paused = true;
            }
        }
        Some(Order::Stop) => (source.live.voice, source.live.paused) = (None, false),
        None => {}
    }
    let time = source.live.voice.and_then(|voice| audio.update_voice(voice, settings));
    if time.is_none() {
        (source.live.voice, source.live.paused) = (None, false);
    }
    source.live.time = time.unwrap_or(0.0);
}

impl SystemBase for AudioUpdates {
    fn update(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        if !scene.is_playing() {
            ctx.audio.silence();
        }
        ctx.audio.begin(Listener {
            position: scene.camera.position(),
            front: scene.camera.front(),
            up: scene.camera.up(),
            flat: scene.camera.is_orthographic(),
        });
        let mut used = HashSet::new();
        let sources: Vec<_> = scene.components_of::<AudioSource>().map(|(o, _)| o).collect();
        for object in sources {
            update(scene, object, &mut ctx.audio);
            let source = scene.get_component::<AudioSource>(object);
            used.extend(source.and_then(|source| source.live.voice));
        }
        ctx.audio.keep_only(&used);
    }
}

impl ComponentListener for AudioUpdates {}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    /// One second of a tone. The file is deleted at the end of the test.
    struct Tone(PathBuf);

    impl Tone {
        fn new(name: &str) -> Self {
            const RATE: u32 = 8000;
            let path = std::env::temp_dir().join(format!("void_{}_{name}.wav", std::process::id()));
            let mut file = b"RIFF".to_vec();
            file.extend((36 + RATE * 2).to_le_bytes());
            file.extend(b"WAVEfmt ");
            file.extend(16u32.to_le_bytes());
            file.extend([1u16, 1].map(u16::to_le_bytes).concat());
            file.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
            file.extend([2u16, 16].map(u16::to_le_bytes).concat());
            file.extend(b"data");
            file.extend((RATE * 2).to_le_bytes());
            for i in 0..RATE {
                let height = (i as f32 * 0.3).sin() * 16_000.0;
                file.extend((height as i16).to_le_bytes());
            }
            std::fs::write(&path, file).unwrap();
            Self(path)
        }

        fn key(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for Tone {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn world() -> (EngineContext, Scene, EngineObject) {
        let mut scene = Scene::for_tests();
        let object = scene.create_engine_object("Radio");
        (EngineContext::for_tests(), scene, object)
    }

    fn source(scene: &mut Scene, object: EngineObject) -> &mut AudioSource {
        scene.get_component_mut::<AudioSource>(object).unwrap()
    }

    #[test]
    fn a_source_plays_pauses_and_ends() {
        let tone = Tone::new("source");
        let (mut ctx, mut scene, object) = world();
        scene.add_component(object, AudioSource::new(tone.key()));
        scene.update(&mut ctx);
        assert!(source(&mut scene, object).is_playing());
        assert!(ctx.audio.listen(0.2)[0] > 0.2);

        source(&mut scene, object).pause();
        assert!(!source(&mut scene, object).is_playing());
        scene.update(&mut ctx);
        ctx.audio.listen(0.1);
        assert_eq!(ctx.audio.listen(0.2), [0.0; 2]);
        let time = source(&mut scene, object).time();
        assert!(time > 0.1);
        source(&mut scene, object).play();
        scene.update(&mut ctx);
        assert!(ctx.audio.listen(0.2)[0] > 0.2);
        assert!(source(&mut scene, object).time() >= time);

        ctx.audio.listen(1.5);
        scene.update(&mut ctx);
        assert!(!source(&mut scene, object).is_playing());

        source(&mut scene, object).looping = true;
        source(&mut scene, object).play();
        scene.update(&mut ctx);
        ctx.audio.listen(2.5);
        scene.update(&mut ctx);
        assert!(source(&mut scene, object).is_playing() && ctx.audio.listen(0.2)[0] > 0.2);
        // the sound goes with its object
        scene.destroy_engine_object(object);
        scene.update(&mut ctx);
        assert_eq!(ctx.audio.listen(0.2), [0.0; 2]);
    }

    #[test]
    fn a_place_is_heard_from_its_side() {
        let tone = Tone::new("place");
        let (mut ctx, mut scene, object) = world();
        let right = scene.camera.position() + scene.camera.right() * 5.0;
        scene.transform_mut(object).position = right;
        scene.add_component(object, AudioSource { in_3d: true, ..AudioSource::new(tone.key()) });
        scene.update(&mut ctx);
        scene.update(&mut ctx);
        let [left, right] = ctx.audio.listen(0.2);
        assert!(right > left * 1.5, "{left} {right}");
        // too far away
        scene.transform_mut(object).position.x += 500.0;
        scene.update(&mut ctx);
        scene.update(&mut ctx);
        ctx.audio.listen(0.1);
        assert!(ctx.audio.listen(0.2)[1] < 0.001);
    }

    #[test]
    fn sounds_only_play_with_the_scene() {
        let tone = Tone::new("shot");
        let (mut ctx, mut scene, object) = world();
        scene.add_component(object, AudioSource { looping: true, ..AudioSource::new(tone.key()) });
        ctx.audio.play(tone.key());
        scene.set_playing(false);
        scene.update(&mut ctx);
        assert_eq!(ctx.audio.listen(0.2), [0.0; 2]);
        scene.set_playing(true);
        scene.set_active(object, false);
        ctx.audio.play(tone.key());
        scene.update(&mut ctx);
        assert!(ctx.audio.listen(0.2)[0] > 0.2);
        ctx.audio.volume = 0.0;
        scene.update(&mut ctx);
        ctx.audio.listen(0.1);
        assert!(ctx.audio.listen(0.2)[0] < 0.001);
        scene.set_playing(false);
        scene.update(&mut ctx);
        assert_eq!((ctx.audio.listen(0.2), ctx.audio.volume), ([0.0; 2], 1.0));

        ctx.audio.preview(tone.key(), 1.0, 1.0);
        scene.update(&mut ctx);
        assert!(ctx.audio.listen(0.2)[0] > 0.2);
        let (time, length) = ctx.audio.preview_time(tone.key()).unwrap();
        assert!(time > 0.0 && (length - 1.0).abs() < 0.01);
        ctx.audio.listen(1.2);
        scene.update(&mut ctx);
        assert_eq!(ctx.audio.preview_time(tone.key()), None);
    }

    #[test]
    fn a_missing_file_is_only_silent() {
        let (mut ctx, mut scene, object) = world();
        assert!(!Path::new("no.wav").exists());
        scene.add_component(object, AudioSource::new("no.wav"));
        scene.update(&mut ctx);
        assert!(!source(&mut scene, object).is_playing());
    }

    #[test]
    fn an_effect_starts_its_sound() {
        let tone = Tone::new("effect");
        let (mut ctx, mut scene, object) = world();
        ctx.time.advance(0.05);
        scene.add_component(object, EffectPlayer { destroy_on_end: true, ..Default::default() });
        let boom = scene.create_engine_object("Boom");
        scene.set_parent(boom, Some(object));
        scene.add_component(boom, EffectPart { start: 0.2, length: 0.1, ..Default::default() });
        scene.add_component(boom, AudioSource::new(tone.key()));
        scene.update(&mut ctx);
        assert!(!source(&mut scene, boom).is_playing());
        for _ in 0..12 {
            scene.update(&mut ctx);
        }
        // the effect waits for the end of the sound
        assert!(source(&mut scene, boom).is_playing());
        ctx.audio.listen(1.2);
        for _ in 0..3 {
            scene.update(&mut ctx);
        }
        assert!(!scene.contains(object));
    }

    #[test]
    fn an_effect_with_a_sound_repeats_in_the_editor() {
        let tone = Tone::new("repeat");
        let (mut ctx, mut scene, object) = world();
        ctx.time.advance(0.05);
        scene.set_playing(false);
        scene.preview = Some(object);
        scene.add_component(object, EffectPlayer::default());
        scene.add_component(object, EffectPart { length: 0.1, ..Default::default() });
        scene.add_component(object, AudioSource::new(tone.key()));
        let mut last = 0.0;
        let mut rounds = 0;
        for _ in 0..30 {
            scene.update(&mut ctx);
            let time = scene.get_component::<EffectPlayer>(object).unwrap().time();
            rounds += u32::from(time < last);
            last = time;
        }
        assert!(rounds > 2 && !source(&mut scene, object).is_playing());
    }
}
