//! miniaudio for the engine. Every function here is in `sound.c`.

use std::ffi::c_int;

#[repr(C)]
pub struct Engine {
    _private: [u8; 0],
}

#[repr(C)]
pub struct Sound {
    _private: [u8; 0],
}

unsafe extern "C" {
    pub fn void_audio_open(has_device: c_int) -> *mut Engine;
    pub fn void_audio_close(engine: *mut Engine);
    pub fn void_audio_set_volume(engine: *mut Engine, volume: f32);
    pub fn void_audio_set_listener(
        engine: *mut Engine,
        position: *const f32,
        front: *const f32,
        up: *const f32,
    );
    pub fn void_audio_read(engine: *mut Engine, samples: *mut f32, frames: u64) -> u64;

    pub fn void_sound_open(engine: *mut Engine, path: *const u16, is_stream: c_int) -> *mut Sound;
    pub fn void_sound_close(sound: *mut Sound);
    pub fn void_sound_start(sound: *mut Sound);
    pub fn void_sound_stop(sound: *mut Sound);
    pub fn void_sound_is_at_end(sound: *mut Sound) -> c_int;
    pub fn void_sound_set(sound: *mut Sound, volume: f32, pitch: f32, looping: c_int);
    pub fn void_sound_set_place(sound: *mut Sound, position: *const f32, near: f32, far: f32);
    pub fn void_sound_time(sound: *mut Sound) -> f32;
    pub fn void_sound_length(sound: *mut Sound) -> f32;
}
