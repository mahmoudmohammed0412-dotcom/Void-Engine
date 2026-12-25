//! The window of Windows that asks for a folder.

use std::path::PathBuf;

/// Waits for the user. None when nothing was chosen.
pub(super) fn ask_folder(title: &str) -> Option<PathBuf> {
    system::ask_folder(title)
}

#[cfg(windows)]
mod system {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};

    const ONLY_FOLDERS: u32 = 0x1;
    /// Can be resized, and has a button for a new folder.
    const NEW_STYLE: u32 = 0x40;
    const LONGEST_PATH: usize = 32768;

    #[repr(C)]
    struct BrowseInfo {
        owner: *mut c_void,
        root: *const c_void,
        name: *mut u16,
        title: *const u16,
        flags: u32,
        callback: *const c_void,
        data: isize,
        image: i32,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHBrowseForFolderW(info: *mut BrowseInfo) -> *mut c_void;
        fn SHGetPathFromIDListEx(id: *const c_void, path: *mut u16, size: u32, flags: u32) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn OleInitialize(reserved: *mut c_void) -> i32;
        fn OleUninitialize();
        fn CoTaskMemFree(memory: *mut c_void);
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> *mut c_void;
    }

    pub fn ask_folder(title: &str) -> Option<PathBuf> {
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let (mut name, mut path) = ([0u16; 260], vec![0u16; LONGEST_PATH]);
        let found = unsafe {
            let is_ready = OleInitialize(null_mut()) >= 0;
            let mut info = BrowseInfo {
                owner: GetActiveWindow(),
                root: null(),
                name: name.as_mut_ptr(),
                title: title.as_ptr(),
                flags: ONLY_FOLDERS | NEW_STYLE,
                callback: null(),
                data: 0,
                image: 0,
            };
            let id = SHBrowseForFolderW(&mut info);
            let found = !id.is_null()
                && SHGetPathFromIDListEx(id, path.as_mut_ptr(), path.len() as u32, 0) != 0;
            CoTaskMemFree(id);
            if is_ready {
                OleUninitialize();
            }
            found
        };
        let end = path.iter().position(|letter| *letter == 0)?;
        found.then(|| OsString::from_wide(&path[..end]).into())
    }
}

#[cfg(not(windows))]
mod system {
    pub fn ask_folder(_title: &str) -> Option<std::path::PathBuf> {
        None
    }
}
