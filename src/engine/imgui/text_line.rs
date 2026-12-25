use std::borrow::Cow;

use glam::Vec2;
use imgui::{Ui, sys};

use super::arabic::{Glyph, arrange, has_arabic, starts_right, visual};

/// One line of text with the place of every shape. ImGui can not measure or draw it itself
/// when it has Arabic letters.
pub(crate) struct TextLine {
    font: *mut sys::ImFont,
    size: f32,
    glyphs: Vec<Glyph>,
    /// Left side of each shape, and the end of the last one.
    places: Vec<f32>,
    rtl: bool,
}

impl TextLine {
    pub fn new(font: *mut sys::ImFont, size: f32, text: &[char], rtl: bool) -> Self {
        let glyphs = arrange(text, rtl);
        let mut line = Self { font, size, glyphs, places: vec![0.0], rtl };
        let mut x = 0.0;
        for glyph in &line.glyphs {
            x += if glyph.is_mark { 0.0 } else { line.picture(glyph.character).AdvanceX };
            line.places.push(x);
        }
        let scale = line.scale();
        line.places.iter_mut().for_each(|x| *x *= scale);
        line
    }

    fn picture(&self, character: char) -> &sys::ImFontGlyph {
        unsafe { &*sys::ImFont_FindGlyph(self.font, character as u32) }
    }

    fn scale(&self) -> f32 {
        self.size / unsafe { (*self.font).FontSize }
    }

    pub fn width(&self) -> f32 {
        self.places.last().copied().unwrap_or(0.0)
    }

    pub fn is_rtl(&self) -> bool {
        self.rtl
    }

    /// In the middle of its letter.
    fn place_of_mark(&self, index: usize) -> f32 {
        let is_letter = |index: &usize| !self.glyphs[*index].is_mark;
        let base = if self.glyphs[index].rtl {
            (index..self.glyphs.len()).find(is_letter)
        } else {
            (0..index).rev().find(is_letter)
        };
        let Some(base) = base else { return self.places[index] };
        let picture = self.picture(self.glyphs[index].character);
        let middle = (self.places[base] + self.places[base + 1]) / 2.0;
        middle - (picture.X0 + picture.X1) / 2.0 * self.scale()
    }

    /// `list` must be a list of this frame.
    pub fn draw(&self, list: *mut sys::ImDrawList, place: Vec2, color: u32) {
        for (index, glyph) in self.glyphs.iter().enumerate() {
            let x = if glyph.is_mark { self.place_of_mark(index) } else { self.places[index] };
            let character = glyph.character as u32;
            let place = sys::ImVec2::new(place.x + x, place.y);
            unsafe {
                sys::ImFont_RenderChar(self.font, list, self.size, place, color, character);
            }
        }
    }

    /// Where the cursor is after so many letters.
    pub fn cursor(&self, letters: usize) -> f32 {
        let start = if self.rtl { self.width() } else { 0.0 };
        // next to the letter that was typed last
        let last = (0..letters).rev().find_map(|letter| self.glyph_of(letter).map(|g| (letter, g)));
        if let Some((letter, index)) = last {
            return self.edge(index, letter + 1);
        }
        self.glyph_of(0).map_or(start, |index| self.edge(index, 0))
    }

    fn glyph_of(&self, letter: usize) -> Option<usize> {
        self.glyphs.iter().position(|glyph| {
            !glyph.is_mark && (glyph.start..glyph.start + glyph.count).contains(&letter)
        })
    }

    /// The side of a shape before `letter`. Lam and Alef have a place in their middle too.
    fn edge(&self, index: usize, letter: usize) -> f32 {
        let glyph = self.glyphs[index];
        let part = (letter - glyph.start) as f32 / glyph.count as f32;
        let part = if glyph.rtl { 1.0 - part } else { part };
        self.places[index] + (self.places[index + 1] - self.places[index]) * part
    }

    /// How many letters are before the cursor when it is put at `x`.
    pub fn letters_at(&self, x: f32) -> usize {
        let letters = self.glyphs.iter().map(|glyph| glyph.start + glyph.count).max().unwrap_or(0);
        let distance = |count: &usize| (self.cursor(*count) - x).abs();
        (0..=letters).min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap_or(0)
    }

    /// Left and right side of the parts between two places in the text.
    pub fn parts(&self, from: usize, to: usize) -> impl Iterator<Item = (f32, f32)> {
        self.glyphs.iter().enumerate().filter(|(_, glyph)| !glyph.is_mark).filter_map(
            move |(index, glyph)| {
                let first = from.max(glyph.start);
                let last = to.min(glyph.start + glyph.count);
                let (a, b) =
                    (first < last).then(|| (self.edge(index, first), self.edge(index, last)))?;
                Some((a.min(b), a.max(b)))
            },
        )
    }
}

pub(crate) fn measure(font: *mut sys::ImFont, text: &str, size: f32) -> f32 {
    if has_arabic(text) {
        let text: Vec<_> = text.chars().collect();
        return TextLine::new(font, size, &text, starts_right(text.iter().copied())).width();
    }
    let mut result = sys::ImVec2::new(0.0, 0.0);
    let range = text.as_bytes().as_ptr_range();
    unsafe {
        sys::ImFont_CalcTextSizeA(
            &mut result,
            font,
            size,
            f32::MAX,
            0.0,
            range.start.cast(),
            range.end.cast(),
            std::ptr::null_mut(),
        );
    }
    result.x
}

pub(crate) fn split_lines(font: *mut sys::ImFont, text: &str, size: f32, width: f32) -> Vec<&str> {
    wrap(text, |line| measure(font, line, size) <= width)
}

/// Breaks the text between words where a line does not fit. A long word stays whole.
fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<&str> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut start = 0;
        // the end of the last word that fits
        let mut end = 0;
        for (space, _) in paragraph.match_indices(' ').chain([(paragraph.len(), "")]) {
            if end > start && !fits(&paragraph[start..space]) {
                lines.push(&paragraph[start..end]);
                start = end + 1;
            }
            end = space;
        }
        lines.push(&paragraph[start.min(paragraph.len())..]);
    }
    lines
}

/// `visual` for a text that can be longer than the window. ImGui would put the first words
/// of an Arabic text in the last line.
pub fn visual_lines<'a>(ui: &Ui, text: &'a str) -> Cow<'a, str> {
    if !has_arabic(text) {
        return Cow::Borrowed(text);
    }
    let width = ui.content_region_avail()[0];
    let lines = split_lines(unsafe { sys::igGetFont() }, text, ui.current_font_size(), width);
    Cow::Owned(lines.into_iter().map(visual).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_continues_on_the_next_line() {
        let lines = |text| wrap(text, |line| line.chars().count() <= 9);
        assert_eq!(lines("one two three"), ["one two", "three"]);
        assert_eq!(lines("a\n\nextraordinary b"), ["a", "", "extraordinary", "b"]);
        assert_eq!(lines("жизнь это игра"), ["жизнь это", "игра"]);
        assert!(lines("").is_empty());
        assert_eq!(lines("trailing space "), ["trailing", "space "]);
    }
}
