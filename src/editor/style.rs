use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use imgui::{Style, sys};
use serde::{Deserialize, Serialize};

use super::project::engine_folder;
use VOID::EngineContext;
use VOID::imgui::{Color, TextSizes, UiColors, UiSizes, UiStyle};

const FILE: &str = "style.json";
/// How often the file is checked.
const FILE_TIME: Duration = Duration::from_millis(500);

/// Everything about the look of the editor. It is in `style.json` next to the engine.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct EditorStyle {
    /// Makes everything bigger, after the scaling of Windows.
    pub scale: f32,
    pub text: TextSizes,
    pub colors: UiColors,
    pub sizes: UiSizes,
    pub panels: PanelSizes,
    pub scene: SceneColors,
    pub profiler: ProfilerColors,
    pub icons: IconColors,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct PanelSizes {
    pub toolbar: f32,
    pub status_bar: f32,
    pub tool_button: [f32; 2],
    /// A line in the Hierarchy and in lists.
    pub row: f32,
    /// The title of a component.
    pub header: f32,
    /// How much of the Inspector the names take, from 0 to 1.
    pub names: f32,
    pub names_min: f32,
    pub icon: f32,
    /// How long a color or a popup needs to appear, in seconds. 0 is at once.
    pub fade: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct SceneColors {
    pub x: Color,
    pub y: Color,
    pub z: Color,
    /// The arrow under the mouse.
    pub grabbed: Color,
    pub center: Color,
    /// Around the selected object.
    pub selected: Color,
    pub collider: Color,
    pub camera: Color,
    pub portal: Color,
    pub lamp: Color,
    pub play: Color,
    pub stop: Color,
    pub playing: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct ProfilerColors {
    pub scripts: Color,
    pub physics: Color,
    pub particles: Color,
    pub transforms: Color,
    pub drawing: Color,
    pub other: Color,
    pub waiting: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct IconColors {
    pub gray: Color,
    pub blue: Color,
    pub green: Color,
    pub yellow: Color,
    pub orange: Color,
    pub red: Color,
    pub purple: Color,
}

impl EditorStyle {
    const fn new() -> Self {
        Self {
            scale: 1.0,
            text: TextSizes::DEFAULT,
            colors: UiColors::DEFAULT,
            sizes: UiSizes::DEFAULT,
            panels: PanelSizes::DEFAULT,
            scene: SceneColors::DEFAULT,
            profiler: ProfilerColors::DEFAULT,
            icons: IconColors::DEFAULT,
        }
    }
}

impl PanelSizes {
    const DEFAULT: Self = Self {
        toolbar: 38.0,
        status_bar: 24.0,
        tool_button: [30.0, 26.0],
        row: 22.0,
        header: 25.0,
        names: 0.36,
        names_min: 96.0,
        icon: 15.0,
        fade: 0.1,
    };
}

impl SceneColors {
    const DEFAULT: Self = Self {
        x: Color::rgb(0xF05A5F),
        y: Color::rgb(0x7CCB4B),
        z: Color::rgb(0x4F8FF9),
        grabbed: Color::rgb(0xFFE533),
        center: Color::rgb(0xD9DEE6),
        selected: Color::rgb(0xFF8C1A),
        collider: Color::rgb(0x73FF73),
        camera: Color::rgb(0xFFFFFF).alpha(0.85),
        portal: Color::rgb(0x8CBFFF).alpha(0.9),
        lamp: Color::rgb(0xFFD966).alpha(0.9),
        play: Color::rgb(0x66D67A),
        stop: Color::rgb(0xFA706B),
        playing: Color::rgb(0xF59E42),
    };
}

impl ProfilerColors {
    const DEFAULT: Self = Self {
        scripts: Color::rgb(0x73D173),
        physics: Color::rgb(0xF59E42),
        particles: Color::rgb(0xF2738C),
        transforms: Color::rgb(0xCC8CF2),
        drawing: Color::rgb(0x5C9EF2),
        other: Color::rgb(0x9EA3AD),
        waiting: Color::rgb(0x4D525C),
    };
}

impl IconColors {
    const DEFAULT: Self = Self {
        gray: Color::rgb(0xB9BEC7),
        blue: Color::rgb(0x62A5F5),
        green: Color::rgb(0x73D173),
        yellow: Color::rgb(0xF5CE5B),
        orange: Color::rgb(0xF5A04B),
        red: Color::rgb(0xF0716C),
        purple: Color::rgb(0xBF8CF0),
    };
}

macro_rules! default_is {
    ($($name:ident = $value:expr;)*) => {
        $(impl Default for $name {
            fn default() -> Self {
                $value
            }
        })*
    };
}

default_is! {
    EditorStyle = Self::new();
    PanelSizes = Self::DEFAULT;
    SceneColors = Self::DEFAULT;
    ProfilerColors = Self::DEFAULT;
    IconColors = Self::DEFAULT;
}

struct Watch {
    next_check: Option<Instant>,
    written: Option<SystemTime>,
    /// The style and the scale of the screen that ImGui has now.
    applied: Option<(EditorStyle, f32)>,
}

thread_local! {
    static STYLE: Cell<EditorStyle> = const { Cell::new(EditorStyle::new()) };
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
    static WATCH: Cell<Watch> =
        const { Cell::new(Watch { next_check: None, written: None, applied: None }) };
}

pub(super) fn get() -> EditorStyle {
    STYLE.get()
}

/// A size for this screen. All sizes in the code are for a screen without scaling.
pub(super) fn px(size: f32) -> f32 {
    (size * SCALE.get()).round()
}

fn path() -> Option<PathBuf> {
    Some(engine_folder()?.join(FILE))
}

/// The style file, made when there is none.
pub(super) fn file() -> std::io::Result<PathBuf> {
    let path = path().ok_or(std::io::ErrorKind::NotFound)?;
    if !path.exists() {
        std::fs::write(&path, text_of(&EditorStyle::default()))?;
    }
    Ok(path)
}

fn text_of(style: &EditorStyle) -> String {
    serde_json::to_string_pretty(style).expect("a style is always text") + "\n"
}

/// Sizes that hide the editor could not be repaired in the editor.
fn is_usable(style: &EditorStyle) -> bool {
    (0.5..=4.0).contains(&style.scale)
        && (8.0..=40.0).contains(&style.text.size)
        && (8.0..=40.0).contains(&style.text.symbols)
}

fn parse(text: &str) -> Result<EditorStyle, String> {
    let style: EditorStyle = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !is_usable(&style) {
        return Err("scale goes from 0.5 to 4, and the text from 8 to 40".into());
    }
    Ok(style)
}

fn read_file(watch: &mut Watch) {
    if watch.next_check.is_some_and(|time| Instant::now() < time) {
        return;
    }
    watch.next_check = Some(Instant::now() + FILE_TIME);
    let Some(path) = path() else { return };
    let written = std::fs::metadata(&path).and_then(|data| data.modified()).ok();
    if written == watch.written {
        return;
    }
    let text = match written {
        Some(_) => std::fs::read_to_string(&path).map_err(|e| e.to_string()),
        None => Ok("{}".to_string()),
    };
    watch.written = written;
    match text.and_then(|text| parse(&text)) {
        Ok(style) => STYLE.set(style),
        // the look from before stays
        Err(reason) => report!(Error, "[Style] {FILE}: {reason}"),
    }
}

/// Once in each frame: reads the file after it was saved, and follows the screen.
pub(super) fn update(ctx: &mut EngineContext) {
    let mut watch = WATCH.replace(Watch { next_check: None, written: None, applied: None });
    read_file(&mut watch);
    let style = get();
    let scale = style.scale * ctx.screen_scale;
    if watch.applied != Some((style, scale)) {
        watch.applied = Some((style, scale));
        SCALE.set(scale);
        let EditorStyle { text, colors, sizes, .. } = style;
        // the engine has its own copy of the style, only for the start
        let current = unsafe { &mut *sys::igGetStyle().cast::<Style>() };
        UiStyle { text, colors, sizes }.apply(current, scale);
        ctx.ui_text = TextSizes { size: px(text.size), symbols: px(text.symbols) };
    }
    WATCH.set(watch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_file_can_have_only_some_values() {
        let style = parse(r##"{"scale": 1.5, "colors": {"accent": "#FF0000"}}"##).unwrap();
        assert_eq!(style.scale, 1.5);
        assert_eq!(style.colors.accent, Color::rgb(0xFF0000));
        assert_eq!(style.colors.panel, UiColors::DEFAULT.panel);
        assert_eq!(parse(&text_of(&style)).unwrap(), style);
    }

    #[test]
    fn mistakes_are_found() {
        for wrong in [
            r##"{"colors": {"acent": "#FF0000"}}"##,
            r##"{"colors": {"accent": "red"}}"##,
            r##"{"scale": 0}"##,
            r##"{"text": {"size": 200}}"##,
            "{",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_shipped_file_is_the_default_style() {
        let text = include_str!("../../style.json");
        assert_eq!(parse(text).unwrap(), EditorStyle::default());
    }
}
