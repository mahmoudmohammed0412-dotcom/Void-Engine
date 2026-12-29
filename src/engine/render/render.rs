use std::path::PathBuf;
use std::time::Instant;

use glfw::{Action, Context, WindowEvent, WindowHint};
use imgui::Ui;

use super::SyncMode;
use super::gpu_timer::GpuTimer;
use crate::core::{Window, WindowProps};
use crate::imgui::ImGuiLayer;
use crate::profiler::Section;
use crate::{EngineContext, EngineError};

/// A program that runs inside the main loop.
pub trait App: Sized {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError>;
    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui);
    /// The user closed the window. Return false to stay open, for example to ask about unsaved work.
    fn on_close(&mut self) -> bool {
        true
    }

    fn on_end(&mut self, _ctx: &mut EngineContext) {}
}

/// Owns the window and runs the main loop.
// fields drop in order: everything that uses GL goes before the window
pub struct Render {
    ctx: EngineContext,
    imgui: ImGuiLayer,
    gpu_timer: GpuTimer,
    events: glfw::GlfwReceiver<(f64, WindowEvent)>,
    window: glfw::PWindow,
    glfw: glfw::Glfw,
    props: WindowProps,
    sync_mode: SyncMode,
    /// When the FPS limit lets the next frame start.
    next_frame: Instant,
    capture: Option<Capture>,
}

/// Set ENGINE_FRAMES to stop after that many frames, and ENGINE_SCREENSHOT
/// to save the last one as a png. Used to check the demos automatically.
struct Capture {
    frames_left: u32,
    screenshot: Option<PathBuf>,
}

impl Capture {
    fn from_env() -> Option<Self> {
        let frames_left = std::env::var("ENGINE_FRAMES").ok()?.parse().ok()?;
        let screenshot = std::env::var_os("ENGINE_SCREENSHOT").map(PathBuf::from);
        Some(Self { frames_left, screenshot })
    }
}

impl Render {
    pub fn new(props: WindowProps, sync_mode: SyncMode) -> Result<Self, EngineError> {
        let mut glfw = glfw::init(|error, text| report!(Error, "[GLFW] {error:?}: {text}"))
            .map_err(|e| EngineError::Window(format!("unable to initialize GLFW: {e}")))?;
        glfw.window_hint(WindowHint::ContextVersion(3, 3));
        glfw.window_hint(WindowHint::OpenGlProfile(glfw::OpenGlProfileHint::Core));
        glfw.window_hint(WindowHint::Resizable(true));
        // `run` shows it with the first picture, so it is never empty
        glfw.window_hint(WindowHint::Visible(false));

        let (mut window, events) = create_window(&mut glfw, &props)
            .ok_or_else(|| EngineError::Window("failed to create the GLFW window".into()))?;
        window.make_current();
        window.set_all_polling(true);
        gl::load_with(|name| {
            window.get_proc_address(name).map_or(std::ptr::null(), |address| address as *const _)
        });

        let (width, height) = window.get_framebuffer_size();
        let mut render = Self {
            ctx: EngineContext::new(width as u32, height as u32)?,
            imgui: ImGuiLayer::new(props.layout.clone())?,
            gpu_timer: GpuTimer::default(),
            events,
            window,
            glfw,
            props,
            sync_mode,
            next_frame: Instant::now(),
            capture: Capture::from_env(),
        };
        render.set_vsync(sync_mode == SyncMode::VsyncOn);
        render.ctx.graphics.vsync = render.is_vsync();
        Ok(render)
    }

    pub fn run<A: App>(self) -> Result<(), EngineError> {
        self.run_after::<A, ()>(())
    }

    /// Keeps `splash` until the first picture is ready, and only then shows the window.
    pub fn run_after<A: App, S>(mut self, splash: S) -> Result<(), EngineError> {
        let mut splash = Some(splash);
        let mut app = A::init(&mut self.ctx)?;
        self.ctx.time.reset();

        while !self.ctx.is_exiting() {
            if self.window.should_close() {
                if app.on_close() {
                    break;
                }
                self.window.set_should_close(false);
            }
            self.ctx.time.update();
            self.apply_cursor_mode();

            self.gpu_timer.begin();
            let (width, height) = self.ctx.size();
            unsafe {
                gl::Viewport(0, 0, width as i32, height as i32);
                gl::ClearColor(0.0, 0.0, 0.0, 1.0);
                gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            }

            // it changes when the window moves to another monitor
            self.ctx.screen_scale = self.window.get_content_scale().0.max(0.5);
            let ui = self.imgui.new_frame(&self.window, &self.ctx);
            app.on_render(&mut self.ctx, ui);
            self.imgui.render(&mut self.window, &self.ctx);
            let gpu = self.gpu_timer.end();

            self.capture_frame();
            self.ctx.mouse.update();
            self.ctx.input.update();
            self.ctx.gamepads.update();
            self.ctx.network.update();
            self.ctx.dropped_files.clear();
            self.update();
            self.ctx.profiler.end_frame(gpu);
            if splash.take().is_some() {
                self.window.show();
            }
        }

        app.on_end(&mut self.ctx);
        Ok(())
    }

    /// The FPS limit of the graphics settings.
    fn wait_for_next_frame(&mut self) {
        let now = Instant::now();
        let Some(time) = self.ctx.graphics.frame_time() else {
            self.next_frame = now;
            return;
        };
        let next = self.next_frame + time;
        std::thread::sleep(next.saturating_duration_since(now));
        // a slow frame does not make the ones after it faster
        self.next_frame = next.max(now);
    }

    fn apply_cursor_mode(&mut self) {
        let mode = if self.ctx.mouse.is_cursor_visible() {
            glfw::CursorMode::Normal
        } else {
            glfw::CursorMode::Disabled
        };
        if self.window.get_cursor_mode() != mode {
            self.window.set_cursor_mode(mode);
        }
    }

    fn handle_event(&mut self, event: WindowEvent) {
        self.imgui.handle_event(&event);
        let ctx = &mut self.ctx;
        match event {
            WindowEvent::Key(key, _, action, _) => {
                // while a text box is active the keys are text, not game controls
                let down = action != Action::Release;
                if !down || !self.imgui.wants_text() {
                    ctx.input.key_callback(key as i32, down);
                }
            }
            WindowEvent::MouseButton(button, action, _) => {
                ctx.mouse.button_callback(button as i32, action != Action::Release)
            }
            WindowEvent::CursorPos(x, y) => ctx.mouse.cursor_pos_callback(x, y),
            WindowEvent::FramebufferSize(width, height) => {
                ctx.set_size(width.max(0) as u32, height.max(0) as u32)
            }
            WindowEvent::FileDrop(files) => ctx.dropped_files.extend(files),
            WindowEvent::Focus(false) => {
                ctx.input.release_all();
                ctx.mouse.release_all();
            }
            _ => {}
        }
    }

    fn capture_frame(&mut self) {
        let Some(capture) = &mut self.capture else { return };
        capture.frames_left = capture.frames_left.saturating_sub(1);
        if capture.frames_left > 0 {
            return;
        }
        if let Some(path) = &capture.screenshot
            && let Err(e) = save_screenshot(path, self.ctx.size())
        {
            report!(Error, "{e}");
        }
        self.ctx.exit();
    }

    pub fn title(&self) -> &str {
        &self.props.title
    }
}

type NewWindow = (glfw::PWindow, glfw::GlfwReceiver<(f64, WindowEvent)>);

fn create_window(glfw: &mut glfw::Glfw, props: &WindowProps) -> Option<NewWindow> {
    let WindowProps { title, width, height, fullscreen, .. } = props;
    if *fullscreen {
        let window = glfw.with_primary_monitor(|glfw, monitor| {
            let monitor = monitor?;
            let mode = monitor.get_video_mode()?;
            // the mode of the desktop, so nothing flickers
            glfw.window_hint(WindowHint::RefreshRate(Some(mode.refresh_rate)));
            let full = glfw::WindowMode::FullScreen(monitor);
            glfw.create_window(mode.width, mode.height, title, full)
        });
        if window.is_some() {
            return window;
        }
    }
    glfw.create_window(*width, *height, title, glfw::WindowMode::Windowed)
}

impl Window for Render {
    fn update(&mut self) {
        if self.ctx.graphics.vsync != self.is_vsync() {
            self.set_vsync(self.ctx.graphics.vsync);
        }
        let started = Instant::now();
        self.window.swap_buffers();
        self.wait_for_next_frame();
        self.ctx.profiler.add(Section::Waiting, started);
        self.glfw.poll_events();
        let events: Vec<_> = glfw::flush_messages(&self.events).collect();
        for (_, event) in events {
            self.handle_event(event);
        }
        self.ctx.gamepads.read(&self.glfw, self.window.is_focused());
    }

    fn width(&self) -> u32 {
        self.ctx.size().0
    }

    fn height(&self) -> u32 {
        self.ctx.size().1
    }

    fn set_vsync(&mut self, enabled: bool) {
        self.sync_mode = if enabled { SyncMode::VsyncOn } else { SyncMode::VsyncOff };
        let interval = if enabled { glfw::SwapInterval::Sync(1) } else { glfw::SwapInterval::None };
        self.glfw.set_swap_interval(interval);
    }

    fn is_vsync(&self) -> bool {
        self.sync_mode == SyncMode::VsyncOn
    }
}

fn save_screenshot(path: &std::path::Path, (width, height): (u32, u32)) -> Result<(), EngineError> {
    let mut pixels = vec![0u8; (width * height * 3) as usize];
    unsafe {
        gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
        gl::ReadPixels(
            0,
            0,
            width as i32,
            height as i32,
            gl::RGB,
            gl::UNSIGNED_BYTE,
            pixels.as_mut_ptr().cast(),
        );
    }
    let failed = |reason: String| EngineError::Image { path: path.to_path_buf(), reason };
    let image = image::RgbImage::from_raw(width, height, pixels)
        .ok_or_else(|| failed("wrong size".into()))?;
    image::imageops::flip_vertical(&image).save(path).map_err(|e| failed(e.to_string()))
}
