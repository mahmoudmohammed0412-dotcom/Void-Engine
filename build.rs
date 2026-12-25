//! Gives the program of the editor its icon. The window has the same one.

fn main() {
    const ICON: &str = "src/editor/pictures/icon.res";
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
        println!("cargo:rustc-link-arg-bin=editor={folder}/{ICON}");
    }
}
