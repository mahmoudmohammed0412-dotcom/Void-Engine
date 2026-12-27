//! Sounds and music, from everywhere or from a place in the scene.

#[allow(clippy::module_inception)]
mod audio;
mod audio_source;
mod device;

pub use audio::Audio;
pub(crate) use audio::{Listener, VoiceSettings};
pub use audio_source::AudioSource;
pub(crate) use audio_source::Order;

/// The files that can be played.
pub const SOUND_EXTENSIONS: [&str; 4] = ["wav", "mp3", "ogg", "flac"];
