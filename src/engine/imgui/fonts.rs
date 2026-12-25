use std::path::PathBuf;

use imgui::{Context, FontConfig, FontGlyphRanges, FontSource, FontStackToken, Ui, sys};

use super::TextSizes;

/// FreeType moves the lines of a letter onto whole pixels, but only up and down.
const LIGHT_HINTING: u32 = 1 << 3;
/// For pictures that get another size later.
const NO_HINTING: u32 = 1;
/// For the text of a game, which has every size. A picture of a letter gets smaller nicely,
/// but not bigger.
const GAME_SIZES: [f32; 2] = [32.0, 64.0];

/// Latin, Greek, Cyrillic, Arabic and punctuation. The last two are the joined Arabic letters.
const TEXT_RANGES: &[u32] =
    &[0x20, 0x17F, 0x370, 0x52F, 0x600, 0x6FF, 0x2010, 0x205E, 0xFB50, 0xFBFF, 0xFE70, 0xFEFC, 0];
/// Without the rare letters, because these are big.
const GAME_RANGES: &[u32] = &[
    0x20, 0x17F, 0x386, 0x3CE, 0x400, 0x45F, 0x60C, 0x61F, 0x640, 0x66D, 0x6F0, 0x6F9, 0x2010,
    0x2026, 0xFB50, 0xFBFF, 0xFE70, 0xFEFC, 0,
];
const SYMBOL_RANGES: &[u32] = &[0xE700, 0xEA8A, 0];

/// Pictures inside the font, so they can be a part of any label.
pub mod symbols {
    pub const ADD: &str = "\u{E710}";
    pub const CLOSE: &str = "\u{E711}";
    pub const CONSOLE: &str = "\u{E756}";
    pub const GAME: &str = "\u{E7FC}";
    pub const HIERARCHY: &str = "\u{E8FD}";
    pub const INSPECTOR: &str = "\u{E946}";
    pub const MOVE: &str = "\u{E759}";
    pub const PLAY: &str = "\u{E768}";
    pub const PROFILER: &str = "\u{E9D9}";
    pub const PROJECT: &str = "\u{E838}";
    pub const REDO: &str = "\u{E7A6}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const ROTATE: &str = "\u{E7AD}";
    pub const SAVE: &str = "\u{E74E}";
    pub const SCALE: &str = "\u{E740}";
    pub const SCENE: &str = "\u{E909}";
    pub const SEARCH: &str = "\u{E721}";
    pub const STOP: &str = "\u{E71A}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const WORLD: &str = "\u{E774}";
}

/// The fonts of Windows. They are read from the system, so the engine does not ship them.
fn read_font(name: &str) -> Option<Vec<u8>> {
    let folder = PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
    std::fs::read(folder.join(name)).ok()
}

/// The normal font, then the bold one. ImGui uses its own font when they are missing.
/// Replaces the fonts from before.
pub(super) fn load(context: &mut Context, sizes: TextSizes) {
    context.fonts().clear();
    let Some(normal) = read_font("segoeui.ttf") else { return };
    let bold = read_font("seguisb.ttf");
    let symbols = read_font("segmdl2.ttf");
    let fonts = context.fonts();
    for text in std::iter::once(&normal).chain(&bold) {
        let mut sources = vec![FontSource::TtfData {
            data: text,
            size_pixels: sizes.size,
            config: Some(FontConfig {
                glyph_ranges: FontGlyphRanges::from_slice(TEXT_RANGES),
                font_builder_flags: LIGHT_HINTING,
                pixel_snap_h: true,
                ..Default::default()
            }),
        }];
        if let Some(symbols) = &symbols {
            sources.push(FontSource::TtfData {
                data: symbols,
                size_pixels: sizes.symbols,
                config: Some(FontConfig {
                    glyph_ranges: FontGlyphRanges::from_slice(SYMBOL_RANGES),
                    // they stand on the line of the text, move them to its middle
                    glyph_offset: [0.0, (sizes.size / 8.0).round()],
                    font_builder_flags: LIGHT_HINTING,
                    ..Default::default()
                }),
            });
        }
        fonts.add_font(&sources);
    }
    for size_pixels in GAME_SIZES {
        fonts.add_font(&[FontSource::TtfData {
            data: &normal,
            size_pixels,
            config: Some(FontConfig {
                glyph_ranges: FontGlyphRanges::from_slice(GAME_RANGES),
                font_builder_flags: NO_HINTING,
                ..Default::default()
            }),
        }]);
    }
}

/// The smallest font that is not smaller than `size`, or else the biggest one.
pub(crate) fn font_for(size: f32) -> *mut sys::ImFont {
    let fonts = unsafe {
        let fonts = &(*(*sys::igGetIO()).Fonts).Fonts;
        if fonts.Size == 0 {
            return std::ptr::null_mut();
        }
        std::slice::from_raw_parts(fonts.Data, fonts.Size as usize)
    };
    let size_of = |font: &*mut sys::ImFont| unsafe { (**font).FontSize };
    let big_enough = fonts.iter().copied().filter(|font| size_of(font) >= size);
    big_enough
        .min_by(|a, b| size_of(a).total_cmp(&size_of(b)))
        .or_else(|| fonts.iter().copied().max_by(|a, b| size_of(a).total_cmp(&size_of(b))))
        .unwrap_or(std::ptr::null_mut())
}

/// Text is bold while the result is alive.
pub fn push_bold(ui: &Ui) -> Option<FontStackToken<'_>> {
    let bold = *ui.fonts().fonts().get(1)?;
    Some(ui.push_font(bold))
}
