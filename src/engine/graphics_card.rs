use std::io;

use serde::{Deserialize, Serialize};

/// Which graphics card a program runs on, for computers that have two of them.
/// Windows keeps the choice for each program, and uses it when the program opens its window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsCard {
    /// Windows and the driver choose.
    #[default]
    Automatic,
    PowerSaving,
    Fast,
}

/// The part of the text in Windows that has the choice, such as `GpuPreference=2;`.
const KEY: &str = "GpuPreference=";

impl GraphicsCard {
    pub const ALL: [Self; 3] = [Self::Automatic, Self::PowerSaving, Self::Fast];

    pub fn name(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::PowerSaving => "Power Saving",
            Self::Fast => "Fast",
        }
    }

    /// The number that Windows has for it.
    fn number(self) -> u32 {
        self as u32
    }

    /// What this program will use the next time it starts.
    pub fn chosen() -> Self {
        let text = system::read().unwrap_or_default();
        Self::ALL
            .into_iter()
            .find(|card| Some(card.number()) == number_in(&text))
            .unwrap_or_default()
    }

    /// This program uses it from its next start on.
    pub fn choose(self) -> io::Result<()> {
        let old = system::read().unwrap_or_default();
        let new = with_card(&old, self);
        match new.is_empty() {
            _ if new == old => Ok(()),
            true => system::remove(),
            false => system::write(&new),
        }
    }

    /// For the start of a game, before its window opens. What the player chose is more important.
    pub fn suggest(self) -> io::Result<()> {
        let known = number_in(&system::read().unwrap_or_default()).is_some();
        if known || self == Self::Automatic {
            return Ok(());
        }
        self.choose()
    }

    /// The name of the card that Windows takes for this choice.
    pub fn device_name(self) -> Option<String> {
        system::device_name(self.number())
    }
}

/// The card that draws right now.
pub fn current_device() -> String {
    let name = unsafe { gl::GetString(gl::RENDERER) };
    if name.is_null() {
        return "unknown".to_string();
    }
    let name = unsafe { std::ffi::CStr::from_ptr(name.cast()) }.to_string_lossy();
    // NVIDIA adds how the card is connected: `Name/PCIe/SSE2`
    name.split('/').next().unwrap_or_default().to_string()
}

fn number_in(text: &str) -> Option<u32> {
    text.split(';').find_map(|part| part.trim().strip_prefix(KEY)?.parse().ok())
}

/// Keeps the other settings that Windows has in the same text.
fn with_card(text: &str, card: GraphicsCard) -> String {
    let others = text.split(';').map(str::trim);
    let others = others.filter(|part| !part.is_empty() && !part.starts_with(KEY));
    let mut new: String = others.map(|part| format!("{part};")).collect();
    if card != GraphicsCard::Automatic {
        new.push_str(&format!("{KEY}{};", card.number()));
    }
    new
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;

    /// The same place as Settings > System > Display > Graphics in Windows.
    const PLACE: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
    const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const TEXT: u32 = 1;
    const ONLY_TEXT: u32 = 2;
    const NOT_FOUND: i32 = 2;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: isize,
            place: *const u16,
            name: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn RegSetKeyValueW(
            key: isize,
            place: *const u16,
            name: *const u16,
            kind: u32,
            data: *const u16,
            size: u32,
        ) -> i32;
        fn RegDeleteKeyValueW(key: isize, place: *const u16, name: *const u16) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn program() -> io::Result<Vec<u16>> {
        Ok(std::env::current_exe()?.as_os_str().encode_wide().chain([0]).collect())
    }

    fn check(code: i32) -> io::Result<()> {
        if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code)) }
    }

    /// None when Windows has nothing about this program.
    pub fn read() -> Option<String> {
        let mut text = [0u16; 512];
        let mut size = size_of_val(&text) as u32;
        let (place, name) = (wide(PLACE), program().ok()?);
        let code = unsafe {
            RegGetValueW(
                CURRENT_USER,
                place.as_ptr(),
                name.as_ptr(),
                ONLY_TEXT,
                null_mut(),
                text.as_mut_ptr(),
                &mut size,
            )
        };
        check(code).ok()?;
        let end = text.iter().position(|letter| *letter == 0)?;
        Some(String::from_utf16_lossy(&text[..end]))
    }

    pub fn write(text: &str) -> io::Result<()> {
        let (place, name, text) = (wide(PLACE), program()?, wide(text));
        let size = size_of_val(&text[..]) as u32;
        check(unsafe {
            RegSetKeyValueW(CURRENT_USER, place.as_ptr(), name.as_ptr(), TEXT, text.as_ptr(), size)
        })
    }

    pub fn remove() -> io::Result<()> {
        let (place, name) = (wide(PLACE), program()?);
        match unsafe { RegDeleteKeyValueW(CURRENT_USER, place.as_ptr(), name.as_ptr()) } {
            NOT_FOUND => Ok(()),
            code => check(code),
        }
    }

    #[repr(C)]
    struct Id(u32, u16, u16, [u8; 8]);

    const FACTORY: Id =
        Id(0x770a_ae78, 0xf26f, 0x4dba, [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87]);
    /// The first one that knows which card is fast. Windows 10 has it since 2018.
    const FACTORY_6: Id =
        Id(0xc1b6_694f, 0xff09, 0x44a9, [0xb0, 0x3c, 0x77, 0x90, 0x0a, 0x0a, 0x1d, 0x17]);
    const ADAPTER: Id =
        Id(0x2411_e7e1, 0x12ac, 0x4ccf, [0xbd, 0x14, 0x97, 0x98, 0xe8, 0x53, 0x4d, 0xc0]);

    // the places of the functions in the tables of DXGI
    const QUERY_INTERFACE: usize = 0;
    const RELEASE: usize = 2;
    const GET_DESC: usize = 8;
    const ENUM_BY_PREFERENCE: usize = 29;

    #[link(name = "dxgi")]
    unsafe extern "system" {
        fn CreateDXGIFactory1(id: *const Id, factory: *mut *mut c_void) -> i32;
    }

    #[repr(C)]
    struct Description {
        name: [u16; 128],
        ids: [u32; 4],
        memory: [usize; 3],
        luid: [u32; 2],
    }

    /// An object of DXGI. It is released at the end.
    struct Object(*mut c_void);

    impl Object {
        /// `make` writes the object to the pointer and returns an error code.
        fn new(make: impl FnOnce(*mut *mut c_void) -> i32) -> Option<Self> {
            let mut object = null_mut();
            (make(&mut object) >= 0 && !object.is_null()).then_some(Self(object))
        }

        /// # Safety
        /// `F` must be the type of the function at this place.
        unsafe fn function<F: Copy>(&self, place: usize) -> F {
            unsafe {
                let table = *self.0.cast::<*const *const c_void>();
                table.add(place).cast::<F>().read()
            }
        }
    }

    impl Drop for Object {
        fn drop(&mut self) {
            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
            unsafe { self.function::<Release>(RELEASE)(self.0) };
        }
    }

    pub fn device_name(preference: u32) -> Option<String> {
        type Query = unsafe extern "system" fn(*mut c_void, *const Id, *mut *mut c_void) -> i32;
        type Enumerate =
            unsafe extern "system" fn(*mut c_void, u32, u32, *const Id, *mut *mut c_void) -> i32;
        type Describe = unsafe extern "system" fn(*mut c_void, *mut Description) -> i32;

        let first = Object::new(|object| unsafe { CreateDXGIFactory1(&FACTORY, object) })?;
        let factory = Object::new(|object| unsafe {
            first.function::<Query>(QUERY_INTERFACE)(first.0, &FACTORY_6, object)
        })?;
        let adapter = Object::new(|object| unsafe {
            let enumerate = factory.function::<Enumerate>(ENUM_BY_PREFERENCE);
            enumerate(factory.0, 0, preference, &ADAPTER, object)
        })?;
        let mut description =
            Description { name: [0; 128], ids: [0; 4], memory: [0; 3], luid: [0; 2] };
        let code = unsafe { adapter.function::<Describe>(GET_DESC)(adapter.0, &mut description) };
        let end = description.name.iter().position(|letter| *letter == 0)?;
        (code >= 0).then(|| String::from_utf16_lossy(&description.name[..end]))
    }
}

#[cfg(not(windows))]
mod system {
    use std::io;

    pub fn read() -> Option<String> {
        None
    }

    pub fn write(_text: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn remove() -> io::Result<()> {
        Ok(())
    }

    pub fn device_name(_preference: u32) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_choice_changes_in_the_text_of_windows() {
        let old = "SwapEffectUpgradeEnable=1;GpuPreference=1;";
        assert_eq!(number_in(old), Some(1));
        let fast = with_card(old, GraphicsCard::Fast);
        assert_eq!(fast, "SwapEffectUpgradeEnable=1;GpuPreference=2;");
        assert_eq!(with_card(&fast, GraphicsCard::Automatic), "SwapEffectUpgradeEnable=1;");
        assert_eq!(with_card("GpuPreference=2;", GraphicsCard::Automatic), "");
        assert_eq!(number_in("GpuPreference=;"), None);
    }

    /// The program of the tests has its own place in Windows.
    #[cfg(windows)]
    #[test]
    fn windows_remembers_the_choice() {
        GraphicsCard::Automatic.suggest().unwrap();
        assert_eq!(system::read(), None);
        GraphicsCard::Fast.suggest().unwrap();
        assert_eq!(GraphicsCard::chosen(), GraphicsCard::Fast);
        // the choice of the player stays
        GraphicsCard::PowerSaving.suggest().unwrap();
        assert_eq!(GraphicsCard::chosen(), GraphicsCard::Fast);
        GraphicsCard::Automatic.choose().unwrap();
        assert_eq!((GraphicsCard::chosen(), system::read()), (GraphicsCard::Automatic, None));
        for card in GraphicsCard::ALL {
            println!("{}: {:?}", card.name(), card.device_name());
        }
    }
}
