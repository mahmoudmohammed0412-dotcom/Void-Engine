use serde::{Deserialize, Serialize};

use super::VoiceSettings;
use crate::component::Component;
use crate::vfx::Live;

/// Plays a sound file from its object. The main camera hears it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSource {
    /// A file of the `Assits` folder, such as `Sounds/music.ogg`.
    pub sound: Option<String>,
    pub play_on_start: bool,
    pub looping: bool,
    pub volume: f32,
    /// 2 is twice as high and twice as fast.
    pub pitch: f32,
    /// It comes from the place of the object. Off, it is equally loud everywhere, as music.
    pub in_3d: bool,
    /// Up to here it has its full volume.
    pub near: f32,
    /// From here on it is silent.
    pub far: f32,

    /// It is public, so `..Default::default()` works in scripts.
    #[serde(skip)]
    #[doc(hidden)]
    pub live: Live<SourceState>,
}

impl Component for AudioSource {}

impl Default for AudioSource {
    fn default() -> Self {
        Self {
            sound: None,
            play_on_start: true,
            looping: false,
            volume: 1.0,
            pitch: 1.0,
            in_3d: false,
            near: 1.0,
            far: 50.0,
            live: Live::default(),
        }
    }
}

/// What a script wants. `AudioUpdates` does it in the same frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Play,
    Pause,
    Stop,
}

#[derive(Default)]
pub struct SourceState {
    pub(crate) started: bool,
    pub(crate) order: Option<Order>,
    pub(crate) voice: Option<u64>,
    pub(crate) paused: bool,
    pub(crate) time: f32,
}

impl AudioSource {
    pub fn new(sound: &str) -> Self {
        Self { sound: Some(sound.to_string()), ..Default::default() }
    }

    /// From the beginning, also while it plays. After `pause` it goes on.
    pub fn play(&mut self) {
        self.live.order = Some(Order::Play);
    }

    pub fn pause(&mut self) {
        self.live.order = Some(Order::Pause);
    }

    pub fn stop(&mut self) {
        self.live.order = Some(Order::Stop);
    }

    pub fn is_playing(&self) -> bool {
        match self.live.order {
            Some(order) => order == Order::Play,
            None => self.live.voice.is_some() && !self.live.paused,
        }
    }

    /// Seconds since the beginning of the file.
    pub fn time(&self) -> f32 {
        self.live.time
    }

    pub(crate) fn settings(&self, place: Option<glam::Vec3>) -> VoiceSettings {
        VoiceSettings {
            volume: self.volume,
            pitch: self.pitch,
            looping: self.looping,
            place: place.filter(|_| self.in_3d),
            near: self.near,
            far: self.far,
        }
    }
}
