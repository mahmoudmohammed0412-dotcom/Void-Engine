fn main() {
    for file in ["src/sound.c", "miniaudio.h", "stb_vorbis.c"] {
        println!("cargo:rerun-if-changed={file}");
    }
    // miniaudio also needs optimized code in a debug build, or the sound can stutter
    cc::Build::new().file("src/sound.c").include(".").opt_level(2).warnings(false).compile("sound");
}
