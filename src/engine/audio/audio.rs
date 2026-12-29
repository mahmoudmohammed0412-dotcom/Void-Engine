use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use glam::Vec3;

use super::device::{Device, Sound};
use crate::assets::asset_file;

/// More sounds than this at once are only noise.
const MAX_SHOTS: usize = 64;
/// Larger files are read while they play.
const MAX_WAV: u64 = 2_000_000;
const MAX_PACKED: u64 = 300_000;
/// Where sounds of `play_at` start to get quieter, and where they are silent.
const NEAR: f32 = 1.0;
const FAR: f32 = 50.0;

/// How a sound is played right now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VoiceSettings {
    pub volume: f32,
    pub pitch: f32,
    pub looping: bool,
    /// None is equally loud everywhere.
    pub place: Option<Vec3>,
    pub near: f32,
    pub far: f32,
}

impl VoiceSettings {
    fn new(volume: f32, pitch: f32, place: Option<Vec3>) -> Self {
        Self { volume, pitch, looping: false, place, near: NEAR, far: FAR }
    }
}

/// Who hears the sounds: the main camera.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Listener {
    pub position: Vec3,
    pub front: Vec3,
    pub up: Vec3,
    /// A flat camera hears by the place on the screen, not by the depth.
    pub flat: bool,
}

impl Listener {
    fn place(&self, place: Vec3, near: f32) -> Vec3 {
        if !self.flat {
            return place;
        }
        // in front of it, so a small step to the side is not at once only in one speaker
        let depth = (place - self.position).dot(self.front);
        place + self.front * (near - depth)
    }
}

/// A sound that plays once and belongs to no object.
struct Shot {
    key: String,
    settings: VoiceSettings,
}

/// Plays the sound files of the `Assets` folder. Its speakers open with the first sound.
pub struct Audio {
    /// Of everything, from 0 to 1.
    pub volume: f32,
    device: Option<Rc<Device>>,
    /// The computer has no speakers, so it does not try again.
    is_missing: bool,
    /// The shots of the scripts, until the end of the frame.
    waiting: Vec<Shot>,
    shots: Vec<(Sound, VoiceSettings)>,
    /// The sounds of the AudioSources.
    voices: HashMap<u64, Sound>,
    last_voice: u64,
    preview: Option<(String, Sound)>,
    /// Short files stay in the memory after their first use.
    kept: HashMap<String, Sound>,
    /// These were already reported.
    broken: HashSet<String>,
    listener: Option<Listener>,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            volume: 1.0,
            device: None,
            is_missing: false,
            waiting: Vec::new(),
            shots: Vec::new(),
            voices: HashMap::new(),
            last_voice: 0,
            preview: None,
            kept: HashMap::new(),
            broken: HashSet::new(),
            listener: None,
        }
    }
}

/// Broken numbers must not reach the speakers.
fn clean(value: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() { value.clamp(low, high) } else { low }
}

fn set(sound: &Sound, settings: VoiceSettings, listener: Option<Listener>) {
    let VoiceSettings { volume, pitch, looping, place, near, far } = settings;
    sound.set(clean(volume, 0.0, 10.0), clean(pitch, 0.01, 10.0), looping);
    let near = clean(near, 0.01, 100_000.0);
    let place = place.filter(|place| place.is_finite());
    let place = place.map(|place| listener.map_or(place, |listener| listener.place(place, near)));
    sound.set_place(place, near, clean(far, near + 0.01, 200_000.0));
}

impl Audio {
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self { device: Device::silent(), ..Default::default() }
    }

    /// The loudest sample on the left and on the right.
    #[cfg(test)]
    pub(crate) fn listen(&self, seconds: f32) -> [f32; 2] {
        let samples = self.device.as_ref().unwrap().read((seconds * 48_000.0) as usize);
        let loudest = |side: usize| {
            samples.iter().skip(side).step_by(2).fold(0.0f32, |max, sample| max.max(sample.abs()))
        };
        [loudest(0), loudest(1)]
    }

    // for scripts

    /// Plays a file once, such as `Sounds/jump.wav`.
    pub fn play(&mut self, key: &str) {
        self.play_with(key, 1.0, 1.0);
    }

    /// `pitch` 2 is twice as high and twice as fast.
    pub fn play_with(&mut self, key: &str, volume: f32, pitch: f32) {
        self.wait(key, VoiceSettings::new(volume, pitch, None));
    }

    /// From a place in the scene: quieter when it is far away, silent after 50 units.
    pub fn play_at(&mut self, key: &str, place: Vec3, volume: f32, pitch: f32) {
        self.wait(key, VoiceSettings::new(volume, pitch, Some(place)));
    }

    fn wait(&mut self, key: &str, settings: VoiceSettings) {
        if self.waiting.len() < MAX_SHOTS {
            self.waiting.push(Shot { key: key.to_string(), settings });
        }
    }

    // files

    fn device(&mut self) -> Option<Rc<Device>> {
        if self.device.is_none() && !self.is_missing {
            self.device = Device::open();
            self.is_missing = self.device.is_none();
            if self.is_missing {
                report!(Warning, "[Audio] this computer has nothing to play sounds with");
            }
        }
        self.device.clone()
    }

    fn open(&mut self, key: &str) -> Option<Sound> {
        let device = self.device()?;
        let path = asset_file(key);
        let is_wav = key.to_lowercase().ends_with(".wav");
        let limit = if is_wav { MAX_WAV } else { MAX_PACKED };
        let is_long = path.metadata().is_ok_and(|file| file.len() > limit);
        let sound = Sound::open(&device, &path, is_long);
        if sound.is_none() && self.broken.insert(key.to_string()) {
            let reason =
                if path.is_file() { "it can not be played" } else { "there is no such file" };
            report!(Error, "[Audio] {key}: {reason}");
        }
        if sound.is_some()
            && !is_long
            && !self.kept.contains_key(key)
            && let Some(copy) = Sound::open(&device, &path, false)
        {
            self.kept.insert(key.to_string(), copy);
        }
        sound
    }

    // for the AudioSources

    pub(crate) fn start(&mut self, key: &str, settings: VoiceSettings) -> Option<u64> {
        let sound = self.open(key)?;
        set(&sound, settings, self.listener);
        sound.start();
        self.last_voice += 1;
        self.voices.insert(self.last_voice, sound);
        Some(self.last_voice)
    }

    /// Returns the time in the file, and None when the sound is over.
    pub(crate) fn update_voice(&mut self, voice: u64, settings: VoiceSettings) -> Option<f32> {
        let sound = self.voices.get(&voice)?;
        if sound.is_at_end() && !settings.looping {
            return None;
        }
        set(sound, settings, self.listener);
        Some(sound.time())
    }

    pub(crate) fn pause(&mut self, voice: u64, paused: bool) {
        let Some(sound) = self.voices.get(&voice) else { return };
        if paused { sound.stop() } else { sound.start() }
    }

    /// Ends the voices of the sources that are gone.
    pub(crate) fn keep_only(&mut self, used: &HashSet<u64>) {
        self.voices.retain(|voice, _| used.contains(voice));
    }

    /// Before the AudioSources.
    pub(crate) fn begin(&mut self, listener: Listener) {
        self.listener = Some(listener);
        if let Some(device) = &self.device {
            device.set_volume(clean(self.volume, 0.0, 1.0));
            device.set_listener(listener.position, listener.front, listener.up);
        }
        if self.preview.as_ref().is_some_and(|(_, sound)| sound.is_at_end()) {
            self.preview = None;
        }
        self.shots.retain(|(sound, _)| !sound.is_at_end());
        for (sound, settings) in &self.shots {
            if settings.place.is_some() {
                set(sound, *settings, self.listener);
            }
        }
        for Shot { key, settings } in std::mem::take(&mut self.waiting) {
            if self.shots.len() < MAX_SHOTS
                && let Some(sound) = self.open(&key)
            {
                set(&sound, settings, self.listener);
                sound.start();
                self.shots.push((sound, settings));
            }
        }
    }

    /// The scene does not play. A file that was changed is read again the next time.
    pub(crate) fn silence(&mut self) {
        self.volume = 1.0;
        self.waiting.clear();
        self.shots.clear();
        self.voices.clear();
        self.kept.clear();
        self.broken.clear();
    }

    // for the editor

    /// Plays a file to hear it while the scene does not play.
    pub fn preview(&mut self, key: &str, volume: f32, pitch: f32) {
        self.preview = None;
        let Some(sound) = self.open(key) else { return };
        set(&sound, VoiceSettings::new(volume, pitch, None), None);
        sound.start();
        self.preview = Some((key.to_string(), sound));
    }

    pub fn stop_preview(&mut self) {
        self.preview = None;
    }

    /// The time and the length in seconds, when this file is the preview.
    pub fn preview_time(&self, key: &str) -> Option<(f32, f32)> {
        let (_, sound) = self.preview.as_ref().filter(|(other, _)| other == key)?;
        Some((sound.time(), sound.length()))
    }
}
