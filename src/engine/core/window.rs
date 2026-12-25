use std::path::PathBuf;

pub trait Window {
    fn update(&mut self);
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn set_vsync(&mut self, enabled: bool);
    fn is_vsync(&self) -> bool;
}

#[derive(Clone, Debug)]
pub struct WindowProps {
    pub title: String,
    pub width: u32,
    pub height: u32,
    /// Covers the whole screen, and the size is not used.
    pub fullscreen: bool,
    /// Where ImGui keeps the places of its windows. None forgets them.
    pub layout: Option<PathBuf>,
}

impl Default for WindowProps {
    fn default() -> Self {
        Self::new("Window", 1600, 900)
    }
}

impl WindowProps {
    pub fn new(title: &str, width: u32, height: u32) -> Self {
        Self {
            title: title.to_string(),
            width,
            height,
            fullscreen: false,
            layout: Some("imgui.ini".into()),
        }
    }
}
