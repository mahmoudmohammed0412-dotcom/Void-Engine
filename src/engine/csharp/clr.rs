//! Starts .NET inside this program and finds the methods of `library/Host.cs`.

use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::OnceLock;

use super::bridge::{NativeValue, engine_call};
use crate::component::ScriptCall;
use crate::ecs::EngineObject;
use crate::scripting::ScriptLibrary;

/// The file of the engine library, without `.dll`.
pub(super) const LIBRARY: &str = "VOID";
const HOST_TYPE: &str = "VOID.Host";

type Initialize = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    c_int,
    *const *const c_char,
    *const *const c_char,
    *mut *mut c_void,
    *mut c_uint,
) -> c_int;
type CreateDelegate = unsafe extern "C" fn(
    *mut c_void,
    c_uint,
    *const c_char,
    *const c_char,
    *const c_char,
    *mut *mut c_void,
) -> c_int;

type Connect = extern "C" fn(*const c_void);
type Load = extern "C" fn(*const u8, c_int) -> c_int;
type OfScript = extern "C" fn(u32, *const u8, c_int) -> c_int;
type Run = extern "C" fn(u32, *const u8, c_int, c_int, u32) -> c_int;
type SetField = extern "C" fn(u32, *const u8, c_int, *const u8, c_int, *const NativeValue) -> c_int;
type Remove = extern "C" fn(u32, *const u8, c_int);
type Forget = extern "C" fn(u32);
type Clear = extern "C" fn();

/// The methods of the C# side. A false result means that it called `Fail` before.
pub(super) struct Clr {
    load: Load,
    create: OfScript,
    run: Run,
    set_field: SetField,
    fields: OfScript,
    remove: Remove,
    forget: Forget,
    clear: Clear,
}

/// The same order as `ScriptCall` in `library/Script.cs`.
fn call_number(call: ScriptCall) -> c_int {
    match call {
        ScriptCall::Start => 0,
        ScriptCall::Update => 1,
        ScriptCall::CollisionEnter(_) => 2,
        ScriptCall::CollisionExit(_) => 3,
        ScriptCall::TriggerEnter(_) => 4,
        ScriptCall::TriggerExit(_) => 5,
        ScriptCall::Click => 6,
    }
}

impl Clr {
    /// .NET can only start once in a program, and it never stops.
    pub fn start(library: &ScriptLibrary) -> Result<&'static Self, String> {
        static CLR: OnceLock<Result<Clr, String>> = OnceLock::new();
        CLR.get_or_init(|| start(library)).as_ref().map_err(Clone::clone)
    }

    pub fn load(&self, path: &Path) -> bool {
        let path = path.to_string_lossy();
        (self.load)(path.as_ptr(), path.len() as c_int) != 0
    }

    pub fn create(&self, object: EngineObject, name: &str) -> bool {
        (self.create)(object.id(), name.as_ptr(), name.len() as c_int) != 0
    }

    pub fn run(&self, object: EngineObject, name: &str, call: ScriptCall) -> bool {
        let other = call.other().map_or(0, EngineObject::id);
        let length = name.len() as c_int;
        (self.run)(object.id(), name.as_ptr(), length, call_number(call), other) != 0
    }

    pub fn set_field(
        &self,
        object: EngineObject,
        name: &str,
        field: &str,
        value: &NativeValue,
    ) -> bool {
        let (length, field_length) = (name.len() as c_int, field.len() as c_int);
        let id = object.id();
        (self.set_field)(id, name.as_ptr(), length, field.as_ptr(), field_length, value) != 0
    }

    /// Calls `AddField` for each one.
    pub fn fields(&self, object: EngineObject, name: &str) -> bool {
        (self.fields)(object.id(), name.as_ptr(), name.len() as c_int) != 0
    }

    pub fn remove(&self, object: EngineObject, name: &str) {
        (self.remove)(object.id(), name.as_ptr(), name.len() as c_int);
    }

    pub fn forget(&self, object: EngineObject) {
        (self.forget)(object.id());
    }

    pub fn clear(&self) {
        (self.clear)();
    }
}

fn text(value: &str) -> Result<CString, String> {
    CString::new(value).map_err(|e| e.to_string())
}

/// All files that the scripts can use, as .NET wants them.
fn trusted_files(library: &ScriptLibrary) -> Result<String, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", library.runtime.display());
    let mut files = vec![library.engine.clone()];
    for file in std::fs::read_dir(&library.runtime).map_err(failed)? {
        let path = file.map_err(failed)?.path();
        if path.extension().is_some_and(|extension| extension == "dll") {
            files.push(path);
        }
    }
    Ok(files.iter().map(|path| path.to_string_lossy()).collect::<Vec<_>>().join(";"))
}

fn start(library: &ScriptLibrary) -> Result<Clr, String> {
    let absolute = |path: &Path| std::path::absolute(path).map_err(|e| e.to_string());
    let library = ScriptLibrary {
        runtime: absolute(&library.runtime)?,
        engine: absolute(&library.engine)?,
        ..library.clone()
    };
    let core = system::load(&library.runtime.join("coreclr.dll"))?;
    // SAFETY: the types are the ones of coreclrhost.h
    let (initialize, create_delegate) = unsafe {
        (
            std::mem::transmute::<*mut c_void, Initialize>(system::find(
                core,
                c"coreclr_initialize",
            )?),
            std::mem::transmute::<*mut c_void, CreateDelegate>(system::find(
                core,
                c"coreclr_create_delegate",
            )?),
        )
    };
    let folder = format!("{}\\", library.runtime.display());
    let files = trusted_files(&library)?;
    let properties = [
        ("TRUSTED_PLATFORM_ASSEMBLIES", files.as_str()),
        ("NATIVE_DLL_SEARCH_DIRECTORIES", &folder),
        // no text needs the big files with the rules of all languages
        ("System.Globalization.Invariant", "true"),
        // the game must not wait for the garbage collector
        ("System.GC.Concurrent", "true"),
    ];
    let names = properties.map(|(name, _)| text(name));
    let values = properties.map(|(_, value)| text(value));
    let names = names.into_iter().collect::<Result<Vec<_>, _>>()?;
    let values = values.into_iter().collect::<Result<Vec<_>, _>>()?;
    let name_pointers: Vec<_> = names.iter().map(|name| name.as_ptr()).collect();
    let value_pointers: Vec<_> = values.iter().map(|value| value.as_ptr()).collect();
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let (mut host, mut domain) = (null_mut(), 0);
    // SAFETY: all texts live until the end of the call
    let result = unsafe {
        initialize(
            text(&program.to_string_lossy())?.as_ptr(),
            c"VOID".as_ptr(),
            names.len() as c_int,
            name_pointers.as_ptr(),
            value_pointers.as_ptr(),
            &mut host,
            &mut domain,
        )
    };
    if result < 0 {
        return Err(format!(".NET can not start (error {result:#x})"));
    }

    let method = |name: &str| -> Result<*mut c_void, String> {
        let mut function = null_mut();
        let (library, host_type, name) = (text(LIBRARY)?, text(HOST_TYPE)?, text(name)?);
        // SAFETY: all texts live until the end of the call
        let result = unsafe {
            create_delegate(
                host,
                domain,
                library.as_ptr(),
                host_type.as_ptr(),
                name.as_ptr(),
                &mut function,
            )
        };
        if result < 0 || function.is_null() {
            return Err(format!("the C# method {name:?} is missing (error {result:#x})"));
        }
        Ok(function)
    };
    // SAFETY: the types are the same as in library/Host.cs
    unsafe {
        let connect: Connect = std::mem::transmute(method("Connect")?);
        connect(engine_call as *const c_void);
        Ok(Clr {
            load: std::mem::transmute::<*mut c_void, Load>(method("Load")?),
            create: std::mem::transmute::<*mut c_void, OfScript>(method("Create")?),
            run: std::mem::transmute::<*mut c_void, Run>(method("Run")?),
            set_field: std::mem::transmute::<*mut c_void, SetField>(method("SetField")?),
            fields: std::mem::transmute::<*mut c_void, OfScript>(method("Fields")?),
            remove: std::mem::transmute::<*mut c_void, Remove>(method("Remove")?),
            forget: std::mem::transmute::<*mut c_void, Forget>(method("Forget")?),
            clear: std::mem::transmute::<*mut c_void, Clear>(method("Clear")?),
        })
    }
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
        // SAFETY: the path ends with a zero
        let library = unsafe { LoadLibraryW(wide.as_ptr()) };
        if library.is_null() {
            return Err(format!("{}: {}", path.display(), std::io::Error::last_os_error()));
        }
        Ok(library)
    }

    pub fn find(library: *mut c_void, name: &CStr) -> Result<*mut c_void, String> {
        // SAFETY: the library is never unloaded
        let function = unsafe { GetProcAddress(library, name.as_ptr()) };
        if function.is_null() { Err(format!("{name:?} is missing in .NET")) } else { Ok(function) }
    }
}

#[cfg(not(windows))]
mod system {
    use std::ffi::{CStr, c_void};
    use std::path::Path;

    pub fn load(_: &Path) -> Result<*mut c_void, String> {
        Err("scripts in C# only work on Windows".into())
    }

    pub fn find(_: *mut c_void, _: &CStr) -> Result<*mut c_void, String> {
        Err("scripts in C# only work on Windows".into())
    }
}
