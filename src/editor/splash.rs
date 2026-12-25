//! The video that shows while the engine loads. It is a window of Windows itself,
//! because the one of the engine is not ready yet.

use std::time::Duration;

use image::RgbImage;

/// The last picture of the video, for the start window.
pub(super) const PICTURE: &[u8] = include_bytes!("pictures/title.jpg");
/// JPEG pictures, each one after its size in 4 bytes. `pictures/make.ps1` makes them.
const VIDEO: &[u8] = include_bytes!("pictures/splash.video");
const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// Shows the video until it is dropped and the video is over. A click ends it earlier.
pub struct Splash {
    window: Option<system::Window>,
}

impl Splash {
    pub fn show() -> Self {
        let window = system::Window::show(frames(VIDEO))
            // the engine works without it
            .inspect_err(|reason| report!(Warning, "[Splash] {reason}"))
            .ok();
        Self { window }
    }
}

impl Drop for Splash {
    fn drop(&mut self) {
        if let Some(window) = self.window.take() {
            window.close();
        }
    }
}

fn frames(mut video: &[u8]) -> Vec<&[u8]> {
    let mut frames = Vec::new();
    while let Some((size, rest)) = video.split_first_chunk() {
        let Some((frame, rest)) = rest.split_at_checked(u32::from_le_bytes(*size) as usize) else {
            break;
        };
        frames.push(frame);
        video = rest;
    }
    frames
}

fn decode(frame: &[u8]) -> Result<RgbImage, String> {
    image::load_from_memory(frame).map(|picture| picture.to_rgb8()).map_err(|e| e.to_string())
}

#[cfg(windows)]
mod system {
    use std::ffi::{CStr, c_char, c_void};
    use std::ptr::{null, null_mut};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use image::RgbaImage;

    use super::{FRAME_TIME, decode};

    const TOPMOST: u32 = 0x8;
    const NO_TASKBAR: u32 = 0x80;
    const POPUP: u32 = 0x8000_0000;
    const VISIBLE: u32 = 0x1000_0000;
    /// Without it the window does not get the clicks.
    const NOTIFY: u32 = 0x100;
    const KEY_DOWN: u32 = 0x100;
    const MOUSE_DOWN: u32 = 0x201;
    const REMOVE: u32 = 1;
    const SCREEN_WIDTH: i32 = 0;
    const SCREEN_HEIGHT: i32 = 1;
    /// A kind of window that Windows draws itself.
    const CLASS: &CStr = c"STATIC";

    #[repr(C)]
    #[derive(Default)]
    struct Message {
        window: usize,
        message: u32,
        first: usize,
        second: isize,
        time: u32,
        point: [i32; 2],
        private: u32,
    }

    /// What Windows must know about the pixels.
    #[repr(C)]
    #[derive(Default)]
    struct BitmapHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bits: u16,
        compression: u32,
        image_size: u32,
        resolution: [i32; 2],
        colors: [u32; 2],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExA(
            extended: u32,
            class: *const c_char,
            title: *const c_char,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            program: *mut c_void,
            data: *mut c_void,
        ) -> *mut c_void;
        fn DestroyWindow(window: *mut c_void) -> i32;
        fn PeekMessageA(out: *mut Message, window: *mut c_void, a: u32, b: u32, remove: u32)
        -> i32;
        fn DispatchMessageA(message: *const Message) -> isize;
        fn GetSystemMetrics(index: i32) -> i32;
        fn GetDC(window: *mut c_void) -> *mut c_void;
        fn ReleaseDC(window: *mut c_void, context: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn SetDIBitsToDevice(
            context: *mut c_void,
            x: i32,
            y: i32,
            width: u32,
            height: u32,
            source_x: i32,
            source_y: i32,
            first_line: u32,
            lines: u32,
            pixels: *const c_void,
            header: *const BitmapHeader,
            usage: u32,
        ) -> i32;
    }

    /// Lives on its own thread, so the video goes on while the engine loads.
    pub struct Window {
        closing: Arc<AtomicBool>,
        thread: JoinHandle<()>,
    }

    impl Window {
        pub fn show(video: Vec<&'static [u8]>) -> Result<Self, String> {
            let first = decode_blue_first(video.first().ok_or("the video is empty")?)?;
            let closing = Arc::new(AtomicBool::new(false));
            let is_closing = closing.clone();
            let thread = std::thread::Builder::new()
                .spawn(move || run(&video, first, &is_closing))
                .map_err(|e| e.to_string())?;
            Ok(Self { closing, thread })
        }

        /// Waits for the end of the video.
        pub fn close(self) {
            self.closing.store(true, Ordering::Relaxed);
            self.thread.join().ok();
        }
    }

    /// Windows wants blue first.
    fn decode_blue_first(frame: &[u8]) -> Result<RgbaImage, String> {
        let picture = decode(frame)?;
        let (width, height) = picture.dimensions();
        let pixels = picture.pixels().flat_map(|pixel| {
            let [r, g, b] = pixel.0;
            [b, g, r, 255]
        });
        RgbaImage::from_raw(width, height, pixels.collect()).ok_or("a broken picture".into())
    }

    fn draw(window: *mut c_void, picture: &RgbaImage) {
        let (width, height) = picture.dimensions();
        let header = BitmapHeader {
            size: size_of::<BitmapHeader>() as u32,
            width: width as i32,
            // from the top to the bottom
            height: -(height as i32),
            planes: 1,
            bits: 32,
            ..Default::default()
        };
        unsafe {
            let context = GetDC(window);
            let pixels = picture.as_ptr().cast();
            SetDIBitsToDevice(context, 0, 0, width, height, 0, 0, 0, height, pixels, &header, 0);
            ReleaseDC(window, context);
        }
    }

    /// True after a click or a key.
    fn read_messages() -> bool {
        let mut message = Message::default();
        let mut skipped = false;
        while unsafe { PeekMessageA(&mut message, null_mut(), 0, 0, REMOVE) } != 0 {
            skipped |= matches!(message.message, KEY_DOWN | MOUSE_DOWN);
            unsafe { DispatchMessageA(&message) };
        }
        skipped
    }

    fn run(video: &[&[u8]], mut picture: RgbaImage, closing: &AtomicBool) {
        let (width, height) = (picture.width() as i32, picture.height() as i32);
        let window = unsafe {
            CreateWindowExA(
                TOPMOST | NO_TASKBAR,
                CLASS.as_ptr(),
                null(),
                POPUP | VISIBLE | NOTIFY,
                (GetSystemMetrics(SCREEN_WIDTH) - width) / 2,
                (GetSystemMetrics(SCREEN_HEIGHT) - height) / 2,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if window.is_null() {
            return;
        }
        let (started, last) = (Instant::now(), video.len() - 1);
        let (mut shown, mut skipped) = (0, false);
        loop {
            skipped |= read_messages();
            // a slow computer leaves pictures out, so the video keeps its speed
            let index = (started.elapsed().as_nanos() / FRAME_TIME.as_nanos()) as usize;
            let index = index.min(last);
            if closing.load(Ordering::Relaxed) && (skipped || index == last) {
                break;
            }
            if index != shown
                && let Ok(next) = decode_blue_first(video[index])
            {
                picture = next;
                shown = index;
            }
            draw(window, &picture);
            std::thread::sleep(Duration::from_millis(8));
        }
        unsafe { DestroyWindow(window) };
    }
}

#[cfg(not(windows))]
mod system {
    pub struct Window;

    impl Window {
        pub fn show(_video: Vec<&'static [u8]>) -> Result<Self, String> {
            Err("the video only shows on Windows".into())
        }

        pub fn close(self) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_pictures_of_the_video_can_be_read() {
        let frames = frames(VIDEO);
        assert!(frames.len() > 100);
        let size = decode(frames[0]).unwrap().dimensions();
        for frame in [frames[frames.len() / 2], frames[frames.len() - 1]] {
            assert_eq!(decode(frame).unwrap().dimensions(), size);
        }
    }
}
