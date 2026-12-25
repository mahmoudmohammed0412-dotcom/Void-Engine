//! ImGui draws one letter after the other, from left to right. Arabic letters change their shape
//! next to others and go from right to left, so the text is prepared here first.

use std::borrow::Cow;

const LAM: char = '\u{644}';
const TATWEEL: char = '\u{640}';
/// Joins the letters next to it, but shows nothing.
const JOINER: char = '\u{200D}';

/// A letter, its first shape in Unicode, and how many shapes it has: alone, at the end,
/// at the start and in the middle of a word. With two shapes it never joins the next letter.
const LETTERS: [(char, u32, u32); 51] = [
    ('\u{621}', 0xFE80, 1),
    ('\u{622}', 0xFE81, 2),
    ('\u{623}', 0xFE83, 2),
    ('\u{624}', 0xFE85, 2),
    ('\u{625}', 0xFE87, 2),
    ('\u{626}', 0xFE89, 4),
    ('\u{627}', 0xFE8D, 2),
    ('\u{628}', 0xFE8F, 4),
    ('\u{629}', 0xFE93, 2),
    ('\u{62A}', 0xFE95, 4),
    ('\u{62B}', 0xFE99, 4),
    ('\u{62C}', 0xFE9D, 4),
    ('\u{62D}', 0xFEA1, 4),
    ('\u{62E}', 0xFEA5, 4),
    ('\u{62F}', 0xFEA9, 2),
    ('\u{630}', 0xFEAB, 2),
    ('\u{631}', 0xFEAD, 2),
    ('\u{632}', 0xFEAF, 2),
    ('\u{633}', 0xFEB1, 4),
    ('\u{634}', 0xFEB5, 4),
    ('\u{635}', 0xFEB9, 4),
    ('\u{636}', 0xFEBD, 4),
    ('\u{637}', 0xFEC1, 4),
    ('\u{638}', 0xFEC5, 4),
    ('\u{639}', 0xFEC9, 4),
    ('\u{63A}', 0xFECD, 4),
    ('\u{641}', 0xFED1, 4),
    ('\u{642}', 0xFED5, 4),
    ('\u{643}', 0xFED9, 4),
    ('\u{644}', 0xFEDD, 4),
    ('\u{645}', 0xFEE1, 4),
    ('\u{646}', 0xFEE5, 4),
    ('\u{647}', 0xFEE9, 4),
    ('\u{648}', 0xFEED, 2),
    ('\u{649}', 0xFEEF, 2),
    ('\u{64A}', 0xFEF1, 4),
    // Persian, Urdu and others
    ('\u{671}', 0xFB50, 2),
    ('\u{679}', 0xFB66, 4),
    ('\u{67E}', 0xFB56, 4),
    ('\u{686}', 0xFB7A, 4),
    ('\u{688}', 0xFB88, 2),
    ('\u{691}', 0xFB8C, 2),
    ('\u{698}', 0xFB8A, 2),
    ('\u{6A4}', 0xFB6A, 4),
    ('\u{6A9}', 0xFB8E, 4),
    ('\u{6AF}', 0xFB92, 4),
    ('\u{6BA}', 0xFB9E, 2),
    ('\u{6BE}', 0xFBAA, 4),
    ('\u{6C1}', 0xFBA6, 4),
    ('\u{6CC}', 0xFBFC, 4),
    ('\u{6D2}', 0xFBAE, 2),
];

/// One shape on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Glyph {
    pub character: char,
    /// The place of its letter in the text, and how many letters it shows.
    pub start: usize,
    pub count: usize,
    pub rtl: bool,
    /// It is drawn above or below a letter.
    pub is_mark: bool,
}

/// The classes of the Unicode rules for text in two directions (UAX #9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Left,
    Right,
    Number,
    ArabicNumber,
    Sign,
    Unit,
    Separator,
    Mark,
    Neutral,
}

fn is_arabic(character: char) -> bool {
    matches!(character as u32,
        0x600..=0x6FF | 0x750..=0x77F | 0x8A0..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFE)
}

pub(crate) fn has_arabic(text: &str) -> bool {
    // Latin text is the usual case, and it needs no look at the letters
    !text.is_ascii() && text.chars().any(is_arabic)
}

fn is_mark(character: char) -> bool {
    matches!(character as u32,
        0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7 | 0x6E8
        | 0x6EA..=0x6ED | 0x8D3..=0x8E1 | 0x8E3..=0x8FF)
}

/// These only tell how to write the letters around them.
fn is_hidden(character: char) -> bool {
    matches!(character as u32, 0x200B..=0x200F | 0x61C | 0x202A..=0x202E | 0x2066..=0x2069)
}

fn class_of(character: char) -> Class {
    match character {
        _ if is_mark(character) => Class::Mark,
        '0'..='9' | '\u{6F0}'..='\u{6F9}' => Class::Number,
        '\u{660}'..='\u{669}' | '\u{66B}' | '\u{66C}' => Class::ArabicNumber,
        '+' | '-' => Class::Sign,
        '#' | '$' | '%' | '\u{66A}' | '\u{A3}' | '\u{A5}' | '\u{B0}' | '\u{20AC}' => Class::Unit,
        ',' | '.' | '/' | ':' | '\u{60C}' | '\u{A0}' => Class::Separator,
        '\u{200F}' | '\u{61C}' => Class::Right,
        '\u{200E}' => Class::Left,
        _ if is_arabic(character) && character.is_alphabetic() => Class::Right,
        _ if character.is_alphabetic() => Class::Left,
        _ => Class::Neutral,
    }
}

/// The first letter decides the direction of a line.
pub(crate) fn starts_right(text: impl IntoIterator<Item = char>) -> bool {
    let first =
        text.into_iter().map(class_of).find(|class| matches!(class, Class::Left | Class::Right));
    first == Some(Class::Right)
}

/// An even level goes to the right, an odd one to the left.
fn levels_of(text: &[char], rtl: bool) -> Vec<u8> {
    use Class::*;
    let base = u8::from(rtl);
    let side = if rtl { Right } else { Left };
    let mut classes: Vec<_> = text.iter().copied().map(class_of).collect();

    // the letters before a number decide what it is
    let (mut last, mut letter) = (side, side);
    for class in &mut classes {
        if *class == Mark {
            *class = last;
        }
        last = *class;
        match *class {
            Left | Right => letter = *class,
            Number if letter == Right => *class = ArabicNumber,
            _ => {}
        }
    }
    // `1.5` and `10%` are one number
    for index in 0..classes.len() {
        let before = index.checked_sub(1).map(|index| classes[index]);
        let after = text.get(index + 1).map(|_| classes[index + 1]);
        let is_number = |class| matches!(class, Some(Number | ArabicNumber));
        match classes[index] {
            Sign | Separator if is_number(before) && before == after => {
                classes[index] = before.unwrap_or(Neutral);
            }
            Unit if is_number(before) => classes[index] = before.unwrap_or(Neutral),
            Unit => {
                let next = classes[index..].iter().find(|class| **class != Unit);
                let is_next = is_number(next.copied());
                classes[index] = if is_next { *next.unwrap_or(&Neutral) } else { Neutral };
            }
            Sign | Separator => classes[index] = Neutral,
            _ => {}
        }
    }
    let mut letter = side;
    for class in &mut classes {
        match *class {
            Left | Right => letter = *class,
            Number if letter == Left => *class = Left,
            _ => {}
        }
    }
    // spaces between two words of one direction belong to them
    let direction = |class: Class| if class == Left { Left } else { Right };
    let mut index = 0;
    while index < classes.len() {
        let end = classes[index..].iter().position(|class| *class != Neutral);
        let end = end.map_or(classes.len(), |length| index + length);
        if end > index {
            let before = index.checked_sub(1).map_or(side, |index| direction(classes[index]));
            let after = classes.get(end).map_or(side, |class| direction(*class));
            classes[index..end].fill(if before == after { before } else { side });
        }
        index = end + 1;
    }

    let mut levels: Vec<_> = classes
        .iter()
        .map(|class| match class {
            Left => base * 2,
            Right => 1,
            _ => 2,
        })
        .collect();
    let end = text.iter().rposition(|character| !character.is_whitespace()).map_or(0, |i| i + 1);
    levels[end..].fill(base);
    levels
}

fn mirrored(character: char) -> char {
    const PAIRS: [(char, char); 5] =
        [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>'), ('\u{AB}', '\u{BB}')];
    for (open, close) in PAIRS {
        if character == open {
            return close;
        }
        if character == close {
            return open;
        }
    }
    character
}

/// The first shape and the number of shapes.
fn shapes_of(character: char) -> Option<(u32, u32)> {
    let place = LETTERS.binary_search_by_key(&character, |letter| letter.0).ok()?;
    let (_, first, count) = LETTERS[place];
    Some((first, count))
}

fn joins_next(character: char) -> bool {
    matches!(character, TATWEEL | JOINER) || shapes_of(character).is_some_and(|(_, n)| n == 4)
}

fn joins_last(character: char) -> bool {
    matches!(character, TATWEEL | JOINER) || shapes_of(character).is_some_and(|(_, n)| n >= 2)
}

/// Lam and Alef are always written as one shape.
fn lam_alef(alef: char) -> Option<u32> {
    match alef {
        '\u{622}' => Some(0xFEF5),
        '\u{623}' => Some(0xFEF7),
        '\u{625}' => Some(0xFEF9),
        '\u{627}' => Some(0xFEFB),
        _ => None,
    }
}

/// The shapes of one line, in the order of the text.
fn shape(text: &[char], levels: &[u8]) -> Vec<Glyph> {
    let mut glyphs: Vec<Glyph> = Vec::with_capacity(text.len());
    // marks do not separate letters
    let next = |from: usize| (from + 1..text.len()).find(|index| !is_mark(text[*index]));
    let mut last: Option<char> = None;
    let mut alef = None;
    for (index, &character) in text.iter().enumerate() {
        if alef == Some(index) {
            last = Some(character);
            continue;
        }
        let rtl = levels[index] % 2 == 1;
        let mut glyph = Glyph { character, start: index, count: 1, rtl, is_mark: false };
        if is_mark(character) {
            glyphs.push(Glyph { is_mark: true, ..glyph });
            continue;
        }
        if let Some((first, count)) = shapes_of(character) {
            let joined = u32::from(count >= 2 && last.is_some_and(joins_next));
            let after = next(index);
            let pair = after.filter(|_| character == LAM).and_then(|i| lam_alef(text[i]));
            let code = if let (Some(pair), Some(after)) = (pair, after) {
                alef = Some(after);
                glyph.count = after - index + 1;
                pair + joined
            } else {
                let joins = count == 4 && after.is_some_and(|index| joins_last(text[index]));
                first + joined + 2 * u32::from(joins)
            };
            glyph.character = char::from_u32(code).unwrap_or(character);
        } else if rtl {
            glyph.character = mirrored(character);
        }
        last = Some(character);
        if !is_hidden(character) {
            glyphs.push(glyph);
        }
    }
    glyphs
}

/// The shapes of one line from left to right. `rtl` is the direction of the whole line.
pub(crate) fn arrange(text: &[char], rtl: bool) -> Vec<Glyph> {
    let levels = levels_of(text, rtl);
    let mut glyphs = shape(text, &levels);
    let highest = levels.iter().copied().max().unwrap_or(0);
    for level in (1..=highest).rev() {
        let runs =
            glyphs.chunk_by_mut(|a, b| (levels[a.start] >= level) == (levels[b.start] >= level));
        for run in runs.filter(|run| levels[run[0].start] >= level) {
            run.reverse();
        }
    }
    glyphs
}

/// For a label of ImGui. The small marks are left out, because ImGui can not put them
/// above their letter. Other text stays as it is.
pub fn visual(text: &str) -> Cow<'_, str> {
    if !has_arabic(text) {
        return Cow::Borrowed(text);
    }
    let mut result = String::with_capacity(text.len());
    for line in text.split('\n') {
        if !result.is_empty() {
            result.push('\n');
        }
        let line: Vec<_> = line.chars().collect();
        let glyphs = arrange(&line, starts_right(line.iter().copied()));
        result.extend(glyphs.iter().filter(|glyph| !glyph.is_mark).map(|glyph| glyph.character));
    }
    Cow::Owned(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letters again without their shapes, to read the order.
    fn order(text: &str) -> String {
        let text: Vec<_> = text.chars().collect();
        let glyphs = arrange(&text, starts_right(text.iter().copied()));
        glyphs
            .iter()
            .map(|glyph| match text[glyph.start] {
                letter if letter.is_alphanumeric() => letter,
                _ => glyph.character,
            })
            .collect()
    }

    #[test]
    fn letters_are_in_order_for_the_search() {
        assert!(LETTERS.is_sorted_by_key(|letter| letter.0));
    }

    #[test]
    fn letters_join() {
        // salam: seen at the start, lam and alef as one, meem alone
        assert_eq!(visual("سلام"), "\u{FEE1}\u{FEFC}\u{FEB3}");
        // bab: beh at the start, alef at the end, beh alone
        assert_eq!(visual("باب"), "\u{FE8F}\u{FE8E}\u{FE91}");
        // muhammad: start, middle, middle, end
        assert_eq!(visual("محمد"), "\u{FEAA}\u{FEE4}\u{FEA4}\u{FEE3}");
        // a space ends a word
        assert_eq!(visual("ب ب"), "\u{FE8F} \u{FE8F}");
        assert_eq!(visual("لا"), "\u{FEFB}");
        assert_eq!(visual("Play"), "Play");
        assert!(matches!(visual("été"), Cow::Borrowed(_)));
    }

    #[test]
    fn marks_do_not_separate_letters() {
        assert_eq!(visual("بَب"), visual("بب"));
        assert_eq!(visual("لَا"), "\u{FEFB}");
        let text: Vec<_> = "بَ".chars().collect();
        let glyphs = arrange(&text, true);
        assert!(glyphs[0].is_mark && !glyphs[1].is_mark);
    }

    #[test]
    fn numbers_and_english_keep_their_order() {
        assert_eq!(order("نقاط 150"), "150 طاقن");
        assert_eq!(order("نقاط: 1.5"), "1.5 :طاقن");
        assert_eq!(order("نسبة 10%"), "10% ةبسن");
        assert_eq!(order("نقاط ١٥٠"), "١٥٠ طاقن");
        assert_eq!(order("قف Game Over قف"), "فق Game Over فق");
        assert_eq!(order("Score نقاط 5"), "Score 5 طاقن");
        assert_eq!(order("Level 5: مرحلة"), "Level 5: ةلحرم");
        assert_eq!(order("قف!"), "!فق");
        // the brackets are mirrored, so they still open to the word
        assert_eq!(order("قف (قف)"), "(فق) فق");
        assert_eq!(order("قف (A)"), "(A) فق");
    }

    #[test]
    fn every_letter_is_shown_once() {
        for text in ["سلام Hello ١٢ لا", "a ب 1 - 2 ج)", "   ", "", "لَا\u{200C}لا +5%"]
        {
            let text: Vec<_> = text.chars().collect();
            for rtl in [false, true] {
                let mut shown = vec![0; text.len()];
                for glyph in arrange(&text, rtl) {
                    shown[glyph.start..glyph.start + glyph.count].iter_mut().for_each(|n| *n += 1);
                }
                for (index, count) in shown.into_iter().enumerate() {
                    // the mark inside lam and alef is also its own glyph
                    let least = usize::from(!is_hidden(text[index]));
                    let most = least + usize::from(is_mark(text[index]));
                    assert!((least..=most).contains(&count), "{text:?} {index}");
                }
            }
        }
    }
}
