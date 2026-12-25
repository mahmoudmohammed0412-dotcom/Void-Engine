//! Finds the window of Zed that has a project open.

/// The title has the folders first, such as `Game, Other — Player.cs`.
fn has_folder(title: &str, folder: &str) -> bool {
    let folders = title.split(" \u{2014} ").next().unwrap_or_default();
    folders.split(", ").any(|name| name == folder)
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;

    use super::has_folder;

    const CLASS: &str = "Zed::Window";

    type Window = *mut c_void;
    type Visit = unsafe extern "system" fn(Window, isize) -> i32;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(visit: Visit, data: isize) -> i32;
        fn GetClassNameW(window: Window, text: *mut u16, size: i32) -> i32;
        fn GetWindowTextW(window: Window, text: *mut u16, size: i32) -> i32;
        fn IsIconic(window: Window) -> i32;
        fn ShowWindow(window: Window, command: i32) -> i32;
        fn SetForegroundWindow(window: Window) -> i32;
    }

    struct Search<'a> {
        folder: &'a str,
        found: Option<Window>,
    }

    fn read(
        function: unsafe extern "system" fn(Window, *mut u16, i32) -> i32,
        window: Window,
    ) -> String {
        let mut text = [0u16; 512];
        // SAFETY: the size is the one of `text`
        let length = unsafe { function(window, text.as_mut_ptr(), text.len() as i32) };
        String::from_utf16_lossy(&text[..length.max(0) as usize])
    }

    unsafe extern "system" fn visit(window: Window, data: isize) -> i32 {
        // SAFETY: `find` gives its `Search`, which lives longer than the call
        let search = unsafe { &mut *(data as *mut Search) };
        if read(GetClassNameW, window) != CLASS
            || !has_folder(&read(GetWindowTextW, window), search.folder)
        {
            return 1;
        }
        search.found = Some(window);
        0
    }

    fn find(folder: &str) -> Option<Window> {
        let mut search = Search { folder, found: None };
        // SAFETY: Windows calls `visit` only during this call
        unsafe { EnumWindows(visit, &raw mut search as isize) };
        search.found
    }

    pub fn is_open(folder: &str) -> bool {
        find(folder).is_some()
    }

    /// Zed opens a file in the window that was used last.
    pub fn bring_to_front(folder: &str) {
        const RESTORE: i32 = 9;
        let Some(window) = find(folder) else { return };
        // SAFETY: a window that closed since then is only an error of these functions
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
}

#[cfg(not(windows))]
mod windows {
    pub fn is_open(_folder: &str) -> bool {
        false
    }

    pub fn bring_to_front(_folder: &str) {}
}

pub(super) use windows::{bring_to_front, is_open};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_has_the_project_only_with_its_own_folder() {
        assert!(has_folder("My Game2 \u{2014} Player.cs", "My Game2"));
        assert!(has_folder("My Game2", "My Game2"));
        assert!(has_folder("Other, My Game2 \u{2014} Player.cs", "My Game2"));
        assert!(!has_folder("play-ground \u{2014} My Game2", "My Game2"));
        assert!(!has_folder("My Game", "My Game2"));
        assert!(!is_open("no project has this name"));
    }
}
