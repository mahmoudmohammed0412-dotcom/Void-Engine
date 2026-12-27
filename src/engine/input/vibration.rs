use std::time::{Duration, Instant};

use glam::Vec2;

/// How a gamepad shakes now. x is the strong motor and y the weak one, from 0 to 1.
#[derive(Default)]
pub(super) struct Shake {
    strength: Vec2,
    end: Option<Instant>,
}

impl Shake {
    pub fn new(strength: Vec2, seconds: f32) -> Self {
        let time = Duration::try_from_secs_f32(seconds).unwrap_or_default();
        let strength = if strength.is_finite() { strength } else { Vec2::ZERO };
        Self {
            strength: strength.clamp(Vec2::ZERO, Vec2::ONE),
            end: Instant::now().checked_add(time),
        }
    }

    pub fn strength(&self, now: Instant) -> Vec2 {
        if self.end.is_some_and(|end| now < end) { self.strength } else { Vec2::ZERO }
    }
}

/// The part of Windows that moves the motors. GLFW can only read a gamepad.
pub(super) struct Motors {
    #[cfg(windows)]
    functions: Option<xinput::Functions>,
}

impl Motors {
    pub fn load() -> Self {
        Self {
            #[cfg(windows)]
            functions: xinput::Functions::load(),
        }
    }

    /// The first gamepad that Windows has and nobody uses yet.
    pub fn find(&self, used: &[u32]) -> Option<u32> {
        #[cfg(windows)]
        {
            let functions = self.functions.as_ref()?;
            (0..xinput::MAX_PADS).find(|pad| !used.contains(pad) && functions.is_connected(*pad))
        }
        #[cfg(not(windows))]
        {
            let _ = used;
            None
        }
    }

    pub fn set(&self, pad: u32, strength: Vec2) {
        #[cfg(windows)]
        if let Some(functions) = &self.functions {
            functions.set(pad, strength);
        }
        #[cfg(not(windows))]
        let _ = (pad, strength);
    }
}

#[cfg(windows)]
mod xinput {
    use std::ffi::{CStr, c_char, c_void};

    use glam::Vec2;

    pub const MAX_PADS: u32 = 4;
    const SUCCESS: u32 = 0;
    /// The newest first, in the same order as GLFW.
    const FILES: [&CStr; 5] = [
        c"xinput1_4.dll",
        c"xinput1_3.dll",
        c"xinput9_1_0.dll",
        c"xinput1_2.dll",
        c"xinput1_1.dll",
    ];

    /// XINPUT_STATE. Only its size matters here, because GLFW reads the buttons.
    #[repr(C)]
    #[derive(Default)]
    struct State([u32; 4]);

    /// XINPUT_VIBRATION.
    #[repr(C)]
    struct Vibration {
        strong: u16,
        weak: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    pub struct Functions {
        get_state: unsafe extern "system" fn(u32, *mut State) -> u32,
        set_state: unsafe extern "system" fn(u32, *mut Vibration) -> u32,
    }

    impl Functions {
        /// None on a Windows without XInput. The library stays loaded until the program ends.
        pub fn load() -> Option<Self> {
            FILES.iter().find_map(|file| unsafe {
                let library = LoadLibraryA(file.as_ptr());
                if library.is_null() {
                    return None;
                }
                let get_state = GetProcAddress(library, c"XInputGetState".as_ptr());
                let set_state = GetProcAddress(library, c"XInputSetState".as_ptr());
                if get_state.is_null() || set_state.is_null() {
                    return None;
                }
                Some(Self {
                    get_state: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "system" fn(u32, *mut State) -> u32,
                    >(get_state),
                    set_state: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "system" fn(u32, *mut Vibration) -> u32,
                    >(set_state),
                })
            })
        }

        pub fn is_connected(&self, pad: u32) -> bool {
            unsafe { (self.get_state)(pad, &mut State::default()) == SUCCESS }
        }

        pub fn set(&self, pad: u32, strength: Vec2) {
            let [strong, weak] =
                (strength * f32::from(u16::MAX)).to_array().map(|part| part as u16);
            unsafe { (self.set_state)(pad, &mut Vibration { strong, weak }) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shake_ends_and_ignores_wrong_numbers() {
        let now = Instant::now();
        let later = now + Duration::from_secs(5);
        let shake = Shake::new(Vec2::new(2.0, -1.0), 1.0);
        assert_eq!((shake.strength(now), shake.strength(later)), (Vec2::X, Vec2::ZERO));
        for seconds in [-1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(Shake::new(Vec2::ONE, seconds).strength(later), Vec2::ZERO);
        }
        assert_eq!(Shake::new(Vec2::NAN, 1.0).strength(now), Vec2::ZERO);
    }

    #[test]
    #[cfg(windows)]
    fn windows_has_the_functions() {
        let motors = Motors::load();
        assert!(motors.functions.is_some());
        assert_eq!(motors.find(&[0, 1, 2, 3]), None);
    }
}
