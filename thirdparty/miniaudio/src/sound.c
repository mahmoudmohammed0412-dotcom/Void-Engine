// A small layer over miniaudio, so Rust does not need to know its big structs.

#define STB_VORBIS_HEADER_ONLY
#include "stb_vorbis.c"

#define MA_NO_ENCODING
#define MA_NO_GENERATION
#define MINIAUDIO_IMPLEMENTATION
#include "miniaudio.h"

#undef STB_VORBIS_HEADER_ONLY
#include "stb_vorbis.c"

// Without a device nothing is heard, and the sound is read with void_audio_read.
ma_engine* void_audio_open(int has_device)
{
    ma_engine* engine = (ma_engine*)malloc(sizeof(ma_engine));
    if (engine == NULL)
        return NULL;
    ma_engine_config config = ma_engine_config_init();
    if (!has_device)
    {
        config.noDevice = MA_TRUE;
        config.channels = 2;
        config.sampleRate = 48000;
    }
    if (ma_engine_init(&config, engine) != MA_SUCCESS)
    {
        free(engine);
        return NULL;
    }
    return engine;
}

void void_audio_close(ma_engine* engine)
{
    ma_engine_uninit(engine);
    free(engine);
}

void void_audio_set_volume(ma_engine* engine, float volume)
{
    ma_engine_set_volume(engine, volume);
}

void void_audio_set_listener(ma_engine* engine, const float* position, const float* front, const float* up)
{
    ma_engine_listener_set_position(engine, 0, position[0], position[1], position[2]);
    ma_engine_listener_set_direction(engine, 0, front[0], front[1], front[2]);
    ma_engine_listener_set_world_up(engine, 0, up[0], up[1], up[2]);
}

// `samples` has two floats for each frame.
unsigned long long void_audio_read(ma_engine* engine, float* samples, unsigned long long frames)
{
    ma_uint64 read = 0;
    ma_engine_read_pcm_frames(engine, samples, frames, &read);
    return read;
}

// A stream is read from the disk while it plays, anything else is in the memory.
ma_sound* void_sound_open(ma_engine* engine, const wchar_t* path, int is_stream)
{
    ma_sound* sound = (ma_sound*)malloc(sizeof(ma_sound));
    if (sound == NULL)
        return NULL;
    ma_uint32 flags = is_stream ? MA_SOUND_FLAG_STREAM : MA_SOUND_FLAG_DECODE;
    if (ma_sound_init_from_file_w(engine, path, flags, NULL, NULL, sound) != MA_SUCCESS)
    {
        free(sound);
        return NULL;
    }
    // it is silent at the far distance, not only quiet
    ma_sound_set_attenuation_model(sound, ma_attenuation_model_linear);
    ma_sound_set_doppler_factor(sound, 0.0f);
    return sound;
}

void void_sound_close(ma_sound* sound)
{
    ma_sound_uninit(sound);
    free(sound);
}

void void_sound_start(ma_sound* sound) { ma_sound_start(sound); }
void void_sound_stop(ma_sound* sound) { ma_sound_stop(sound); }
int void_sound_is_at_end(ma_sound* sound) { return ma_sound_at_end(sound) != MA_FALSE; }

void void_sound_set(ma_sound* sound, float volume, float pitch, int looping)
{
    ma_sound_set_volume(sound, volume);
    ma_sound_set_pitch(sound, pitch);
    ma_sound_set_looping(sound, looping ? MA_TRUE : MA_FALSE);
}

// Without a position it is the same everywhere.
void void_sound_set_place(ma_sound* sound, const float* position, float near_distance, float far_distance)
{
    ma_sound_set_spatialization_enabled(sound, position != NULL);
    if (position == NULL)
        return;
    ma_sound_set_position(sound, position[0], position[1], position[2]);
    ma_sound_set_min_distance(sound, near_distance);
    ma_sound_set_max_distance(sound, far_distance);
}

float void_sound_time(ma_sound* sound)
{
    float seconds = 0.0f;
    ma_sound_get_cursor_in_seconds(sound, &seconds);
    return seconds;
}

float void_sound_length(ma_sound* sound)
{
    float seconds = 0.0f;
    ma_sound_get_length_in_seconds(sound, &seconds);
    return seconds;
}
