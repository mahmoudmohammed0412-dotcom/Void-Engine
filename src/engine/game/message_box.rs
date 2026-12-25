/// A finished game has no console, so the player sees the error in a window.
#[cfg(windows)]
pub fn show_error(text: &str) {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const ERROR_ICON: u32 = 0x10;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }

    let wide = |text: &str| text.replace('\0', " ").encode_utf16().chain([0]).collect::<Vec<_>>();
    let (text, title) = (wide(text), wide("The game stopped"));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), ERROR_ICON) };
}

#[cfg(not(windows))]
pub fn show_error(text: &str) {
    eprintln!("{text}");
}
