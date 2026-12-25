use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// A color of the user interface. In a file it is `#RRGGBB`, or `#RRGGBBAA` when
/// something behind it shows through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(u32);

impl Color {
    pub const CLEAR: Self = Self(0);

    /// `0x3B82F6` is a blue.
    pub const fn rgb(hex: u32) -> Self {
        Self(hex << 8 | 0xFF)
    }

    /// 0 can not be seen, 1 is solid.
    pub const fn alpha(self, alpha: f32) -> Self {
        Self(self.0 & !0xFF | (alpha * 255.0) as u32)
    }

    pub fn array(self) -> [f32; 4] {
        self.0.to_be_bytes().map(|channel| f32::from(channel) / 255.0)
    }

    fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        // the number parser also takes a `+`
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let number = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            6 => Some(Self::rgb(number)),
            8 => Some(Self(number)),
            _ => None,
        }
    }
}

impl From<Color> for [f32; 4] {
    fn from(color: Color) -> Self {
        color.array()
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = match self.0 & 0xFF {
            0xFF => format!("#{:06X}", self.0 >> 8),
            _ => format!("#{:08X}", self.0),
        };
        serializer.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let wrong = || D::Error::custom(format!("{text} is not a color such as #3B82F6"));
        Self::parse(&text).ok_or_else(wrong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_easy_to_write() {
        assert_eq!(Color::parse("#3b82F6"), Some(Color::rgb(0x3B82F6)));
        assert_eq!(Color::parse("#3B82F680"), Some(Color::rgb(0x3B82F6).alpha(0.503)));
        assert_eq!(Color::parse("#FF0000").unwrap().array(), [1.0, 0.0, 0.0, 1.0]);
        for wrong in ["", "red", "3B82F6", "#3B8", "#+B82F6", "#3B82FG"] {
            assert_eq!(Color::parse(wrong), None, "{wrong}");
        }
        for color in [Color::rgb(0x00000A), Color::rgb(0x00000A).alpha(0.5), Color::CLEAR] {
            let text = serde_json::to_string(&color).unwrap();
            assert_eq!(serde_json::from_str::<Color>(&text).unwrap(), color);
        }
    }
}
