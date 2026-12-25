#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum SyncMode {
    VsyncOff = 0,
    VsyncOn = 1,
}
