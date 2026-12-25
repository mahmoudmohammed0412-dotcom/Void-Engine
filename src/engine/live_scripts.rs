//! What the library of the scripts and the program that loads it agree on.

use std::any::TypeId;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};

use crate::component::{ComponentRegistry, guard};
use crate::ecs::Scene;
use crate::log::{self, Log};

/// Changes with the code of the engine, see `crates/engine/build.rs`.
pub const BUILD_ID: &str = concat!(env!("ENGINE_BUILD_ID"), "\0");

/// The Rust scripts of a finished game, next to its program.
pub const GAME_LIBRARY: &str = "Scripts.dll";

pub type FindGl = fn(&str) -> *const c_void;
pub type BuildId = extern "C" fn() -> *const c_char;
pub type LoadScripts =
    fn(TypeId, FindGl, &'static Log, &mut ComponentRegistry) -> Result<(), String>;

/// The functions that the editor looks for in the library of the scripts.
#[macro_export]
macro_rules! export_scripts {
    ($register_all:path) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn engine_build_id() -> *const std::ffi::c_char {
            $crate::live_scripts::build_id()
        }

        #[unsafe(no_mangle)]
        pub fn engine_load_scripts(
            engine: std::any::TypeId,
            find_gl: fn(&str) -> *const std::ffi::c_void,
            log: &'static $crate::log::Log,
            registry: &mut $crate::component::ComponentRegistry,
        ) -> Result<(), String> {
            $crate::live_scripts::load_inside(engine, find_gl, log, || $register_all(registry))
        }
    };
}

pub fn build_id() -> *const c_char {
    BUILD_ID.as_ptr().cast()
}

/// Runs inside the library, which has its own copy of the engine.
pub fn load_inside(
    engine: TypeId,
    find_gl: FindGl,
    log: &'static Log,
    register_all: impl FnOnce(),
) -> Result<(), String> {
    if engine != TypeId::of::<Scene>() {
        return Err("the scripts use another engine".into());
    }
    log::connect(log);
    gl::load_with(find_gl);
    guard(register_all).map_err(|e| e.text)
}

/// Runs in the program that has the window.
fn find_gl(name: &str) -> *const c_void {
    let Ok(name) = CString::new(name) else { return std::ptr::null() };
    unsafe { glfw::ffi::glfwGetProcAddress(name.as_ptr()) }
        .map_or(std::ptr::null(), |function| function as *const c_void)
}

/// Returns the scripts of the library. A library is never unloaded, because
/// something in the scene could still use its code.
pub fn load(library: &Path) -> Result<ComponentRegistry, String> {
    let handle = system::load(library)?;
    let build_id = system::find(handle, c"engine_build_id")?;
    let load_scripts = system::find(handle, c"engine_load_scripts")?;
    // the C function comes first: the other one is only the same in the same engine
    let build_id = unsafe {
        let build_id: BuildId = std::mem::transmute(build_id);
        CStr::from_ptr(build_id())
    };
    if build_id.to_bytes_with_nul() != BUILD_ID.as_bytes() {
        return Err("the code of the engine itself has changed too. \
                    Close the editor and run it again"
            .into());
    }
    let load_scripts: LoadScripts = unsafe { std::mem::transmute(load_scripts) };
    let mut registry = ComponentRegistry::default();
    load_scripts(TypeId::of::<Scene>(), find_gl, log::shared(), &mut registry)?;
    Ok(registry)
}

/// The library next to the running game. None when it has no Rust scripts.
pub fn game_library() -> Option<PathBuf> {
    let library = std::env::current_exe().ok()?.with_file_name(GAME_LIBRARY);
    library.is_file().then_some(library)
}

#[cfg(windows)]
mod system {
    use std::ffi::{CStr, c_char, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(path: *const u16) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    pub fn load(path: &Path) -> Result<*mut c_void, String> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let library = unsafe { LoadLibraryW(wide.as_ptr()) };
        if library.is_null() {
            return Err(format!("{}: {}", path.display(), std::io::Error::last_os_error()));
        }
        Ok(library)
    }

    pub fn find(library: *mut c_void, name: &CStr) -> Result<*mut c_void, String> {
        let function = unsafe { GetProcAddress(library, name.as_ptr()) };
        if function.is_null() {
            return Err(format!("the library has no {}", name.to_string_lossy()));
        }
        Ok(function)
    }
}

#[cfg(not(windows))]
mod system {
    use std::ffi::{CStr, c_void};
    use std::path::Path;

    pub fn load(_path: &Path) -> Result<*mut c_void, String> {
        Err("scripts can only be loaded on Windows".into())
    }

    pub fn find(_library: *mut c_void, _name: &CStr) -> Result<*mut c_void, String> {
        Err("scripts can only be loaded on Windows".into())
    }
}
