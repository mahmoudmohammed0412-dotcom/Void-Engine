/// Same values as GLFW.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum MouseCode {
    Unknown = -1,
    Button0 = 0,
    Button1 = 1,
    Button2 = 2,
    Button3 = 3,
    Button4 = 4,
    Button5 = 5,
    Button6 = 6,
    Button7 = 7,
}

impl MouseCode {
    pub const LEFT: Self = Self::Button0;
    pub const RIGHT: Self = Self::Button1;
    pub const MIDDLE: Self = Self::Button2;
    pub const LAST: Self = Self::Button7;

    pub const fn value(self) -> i32 {
        self as i32
    }
}
