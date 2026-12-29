use std::path::PathBuf;
use std::time::Duration;

use glfw::{Action, Cursor, StandardCursor, WindowEvent};
use imgui::{BackendFlags, ConfigFlags, Context, Key, MouseButton, MouseCursor, Ui};

use super::fonts;
use super::renderer::ImGuiRenderer;
use super::text_box::{cursor_in_rtl, take_cursor_in_rtl};
use super::{TextSizes, UiStyle};
use crate::{EngineContext, EngineError};

/// Connects ImGui to the GLFW window and to OpenGL.
pub(crate) struct ImGuiLayer {
    renderer: ImGuiRenderer,
    context: Context,
    cursor: Option<MouseCursor>,
    /// The camera had the mouse in the last frame.
    mouse_hidden: bool,
    /// Of the loaded fonts, in pixels of the screen.
    text: TextSizes,
}

impl ImGuiLayer {
    pub fn new(layout: Option<PathBuf>) -> Result<Self, EngineError> {
        let mut context = Context::create();
        context.set_ini_filename(layout);
        context.io_mut().config_flags |= ConfigFlags::DOCKING_ENABLE;
        context.io_mut().backend_flags |= BackendFlags::HAS_MOUSE_CURSORS;
        let style = UiStyle::default();
        style.apply(context.style_mut(), 1.0);
        let mut layer = Self {
            renderer: ImGuiRenderer::new()?,
            context,
            cursor: Some(MouseCursor::Arrow),
            mouse_hidden: false,
            text: style.text,
        };
        layer.load_fonts(style.text);
        Ok(layer)
    }

    fn load_fonts(&mut self, text: TextSizes) {
        self.text = text;
        fonts::load(&mut self.context, text);
        self.renderer.load_fonts(&mut self.context);
    }

    pub fn wants_text(&self) -> bool {
        self.context.io().want_text_input
    }

    pub fn handle_event(&mut self, event: &WindowEvent) {
        let io = self.context.io_mut();
        match *event {
            WindowEvent::CursorPos(x, y) => io.add_mouse_pos_event([x as f32, y as f32]),
            WindowEvent::MouseButton(button, action, _) => {
                let button = match button as i32 {
                    0 => MouseButton::Left,
                    1 => MouseButton::Right,
                    2 => MouseButton::Middle,
                    3 => MouseButton::Extra1,
                    4 => MouseButton::Extra2,
                    _ => return,
                };
                io.add_mouse_button_event(button, action != Action::Release);
            }
            WindowEvent::Scroll(x, y) => io.add_mouse_wheel_event([x as f32, y as f32]),
            WindowEvent::Char(character) => io.add_input_character(character),
            WindowEvent::Key(key, _, action, modifiers) => {
                io.add_key_event(Key::ModCtrl, modifiers.contains(glfw::Modifiers::Control));
                io.add_key_event(Key::ModShift, modifiers.contains(glfw::Modifiers::Shift));
                io.add_key_event(Key::ModAlt, modifiers.contains(glfw::Modifiers::Alt));
                io.add_key_event(Key::ModSuper, modifiers.contains(glfw::Modifiers::Super));
                let Some(key) = map_key(key) else { return };
                let other = match key {
                    Key::LeftArrow => Key::RightArrow,
                    Key::RightArrow => Key::LeftArrow,
                    _ => {
                        io.add_key_event(key, action != Action::Release);
                        return;
                    }
                };
                if action == Action::Release {
                    // the direction can be different since the key went down
                    io.add_key_event(key, false);
                    io.add_key_event(other, false);
                } else {
                    io.add_key_event(if cursor_in_rtl() { other } else { key }, true);
                }
            }
            _ => {}
        }
    }

    pub fn new_frame(&mut self, window: &glfw::Window, ctx: &EngineContext) -> &Ui {
        // not in the middle of a frame, which still draws with the old letters
        if ctx.ui_text != self.text {
            self.load_fonts(ctx.ui_text);
        }
        let io = self.context.io_mut();
        let (width, height) = window.get_size();
        let (pixel_width, pixel_height) = ctx.size();
        if width > 0 && height > 0 {
            io.display_size = [width as f32, height as f32];
            io.display_framebuffer_scale =
                [pixel_width as f32 / width as f32, pixel_height as f32 / height as f32];
        }
        io.update_delta_time(Duration::from_secs_f32(ctx.time.real_delta().max(1e-6)));
        // the camera owns the mouse, so the UI must not react to it
        if !ctx.mouse.is_cursor_visible() {
            io.add_mouse_pos_event([-f32::MAX, -f32::MAX]);
        } else if self.mouse_hidden {
            // there is no event before the mouse moves, but a click must work at once
            let (x, y) = window.get_cursor_pos();
            io.add_mouse_pos_event([x as f32, y as f32]);
        }
        self.mouse_hidden = !ctx.mouse.is_cursor_visible();
        take_cursor_in_rtl();
        self.context.new_frame()
    }

    pub fn render(&mut self, window: &mut glfw::Window, ctx: &EngineContext) {
        let cursor = self.context.mouse_cursor();
        if ctx.mouse.is_cursor_visible() && cursor != self.cursor {
            self.cursor = cursor;
            window.set_cursor(Some(Cursor::standard(match cursor {
                Some(MouseCursor::TextInput) => StandardCursor::IBeam,
                Some(MouseCursor::ResizeNS) => StandardCursor::VResize,
                Some(MouseCursor::ResizeEW) => StandardCursor::HResize,
                Some(MouseCursor::Hand) => StandardCursor::Hand,
                _ => StandardCursor::Arrow,
            })));
        }
        self.renderer.render(self.context.render(), ctx.size());
    }
}

fn map_key(key: glfw::Key) -> Option<Key> {
    Some(match key {
        glfw::Key::Tab => Key::Tab,
        glfw::Key::Left => Key::LeftArrow,
        glfw::Key::Right => Key::RightArrow,
        glfw::Key::Up => Key::UpArrow,
        glfw::Key::Down => Key::DownArrow,
        glfw::Key::PageUp => Key::PageUp,
        glfw::Key::PageDown => Key::PageDown,
        glfw::Key::Home => Key::Home,
        glfw::Key::End => Key::End,
        glfw::Key::Insert => Key::Insert,
        glfw::Key::Delete => Key::Delete,
        glfw::Key::Backspace => Key::Backspace,
        glfw::Key::Space => Key::Space,
        glfw::Key::Enter => Key::Enter,
        glfw::Key::KpEnter => Key::KeypadEnter,
        glfw::Key::Escape => Key::Escape,
        glfw::Key::A => Key::A,
        glfw::Key::C => Key::C,
        glfw::Key::V => Key::V,
        glfw::Key::X => Key::X,
        glfw::Key::Y => Key::Y,
        glfw::Key::Z => Key::Z,
        _ => return None,
    })
}
