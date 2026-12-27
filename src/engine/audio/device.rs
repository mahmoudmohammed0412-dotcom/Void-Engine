use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::rc::Rc;

use glam::Vec3;
use miniaudio as raw;

/// The speakers of the computer. Its sounds keep it open.
pub(super) struct Device(*mut raw::Engine);

impl Device {
    /// None when the computer has nothing to play a sound with.
    pub fn open() -> Option<Rc<Self>> {
        Self::new(true)
    }

    /// Nobody hears it, `read` gives the samples.
    #[cfg(test)]
    pub fn silent() -> Option<Rc<Self>> {
        Self::new(false)
    }

    fn new(has_speakers: bool) -> Option<Rc<Self>> {
        let engine = unsafe { raw::void_audio_open(has_speakers.into()) };
        (!engine.is_null()).then(|| Rc::new(Self(engine)))
    }

    pub fn set_volume(&self, volume: f32) {
        unsafe { raw::void_audio_set_volume(self.0, volume) }
    }

    pub fn set_listener(&self, position: Vec3, front: Vec3, up: Vec3) {
        let [position, front, up] = [position, front, up].map(|v| v.to_array());
        unsafe {
            raw::void_audio_set_listener(self.0, position.as_ptr(), front.as_ptr(), up.as_ptr())
        }
    }

    /// The next samples, two for each frame: left and right.
    #[cfg(test)]
    pub fn read(&self, frames: usize) -> Vec<f32> {
        let mut samples = vec![0.0; frames * 2];
        unsafe { raw::void_audio_read(self.0, samples.as_mut_ptr(), frames as u64) };
        samples
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { raw::void_audio_close(self.0) }
    }
}

/// One file that is played once at a time.
pub(super) struct Sound {
    sound: *mut raw::Sound,
    _device: Rc<Device>,
}

impl Sound {
    /// A stream is read while it plays, for long music. Anything else is in the memory.
    pub fn open(device: &Rc<Device>, path: &Path, is_stream: bool) -> Option<Self> {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let sound = unsafe { raw::void_sound_open(device.0, path.as_ptr(), is_stream.into()) };
        (!sound.is_null()).then(|| Self { sound, _device: device.clone() })
    }

    /// Goes on where `stop` was called.
    pub fn start(&self) {
        unsafe { raw::void_sound_start(self.sound) }
    }

    pub fn stop(&self) {
        unsafe { raw::void_sound_stop(self.sound) }
    }

    pub fn is_at_end(&self) -> bool {
        unsafe { raw::void_sound_is_at_end(self.sound) != 0 }
    }

    pub fn set(&self, volume: f32, pitch: f32, looping: bool) {
        unsafe { raw::void_sound_set(self.sound, volume, pitch, looping.into()) }
    }

    /// Without a place it is equally loud everywhere.
    pub fn set_place(&self, place: Option<Vec3>, near: f32, far: f32) {
        let place = place.map(|place| place.to_array());
        let pointer = place.as_ref().map_or(std::ptr::null(), |place| place.as_ptr());
        unsafe { raw::void_sound_set_place(self.sound, pointer, near, far) }
    }

    /// Seconds since the beginning of the file.
    pub fn time(&self) -> f32 {
        unsafe { raw::void_sound_time(self.sound) }
    }

    pub fn length(&self) -> f32 {
        unsafe { raw::void_sound_length(self.sound) }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        unsafe { raw::void_sound_close(self.sound) }
    }
}
