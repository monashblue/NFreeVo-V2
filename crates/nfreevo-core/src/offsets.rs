//! Translate code-point offsets (what the database stores) and UTF-16 offsets
//! (what a JavaScript or Qt text control reports).

use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub struct OffsetError(pub &'static str);

impl fmt::Display for OffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for OffsetError {}

pub struct OffsetMap {
    length: usize,
    /// Code-point index of every character outside the Basic Multilingual Plane.
    wide: Vec<usize>,
    /// UTF-16 index at which each of those characters starts.
    wide_u16: Vec<usize>,
}

impl OffsetMap {
    pub fn new(text: &str) -> Self {
        let mut length = 0;
        let mut wide = Vec::new();
        for (i, ch) in text.chars().enumerate() {
            length = i + 1;
            if u32::from(ch) > 0xFFFF {
                wide.push(i);
            }
        }
        let wide_u16 = wide.iter().enumerate().map(|(n, &i)| i + n).collect();
        Self { length, wide, wide_u16 }
    }

    pub fn to_utf16(&self, cp: usize) -> Result<usize, OffsetError> {
        if cp > self.length {
            return Err(OffsetError("Code-point offset di luar batas teks."));
        }
        Ok(cp + self.wide.partition_point(|&w| w < cp))
    }

    /// An offset inside a surrogate pair maps to the code point holding that pair.
    pub fn from_utf16(&self, u16_offset: usize) -> Result<usize, OffsetError> {
        if u16_offset > self.length + self.wide.len() {
            return Err(OffsetError("UTF-16 offset di luar batas teks."));
        }
        Ok(u16_offset - self.wide_u16.partition_point(|&w| w < u16_offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_emoji() {
        let text = "A🙂B🧑\u{200d}🎓C";
        let map = OffsetMap::new(text);
        let length = text.chars().count();
        for cp in 0..=length {
            assert_eq!(map.from_utf16(map.to_utf16(cp).unwrap()).unwrap(), cp);
        }
    }

    #[test]
    fn matches_real_utf16_lengths() {
        let text = "A🙂B🧑\u{200d}🎓C";
        let map = OffsetMap::new(text);
        let chars: Vec<char> = text.chars().collect();
        for cp in 0..=chars.len() {
            let prefix: String = chars[..cp].iter().collect();
            assert_eq!(map.to_utf16(cp).unwrap(), prefix.encode_utf16().count());
        }
    }

    #[test]
    fn rejects_out_of_range() {
        let map = OffsetMap::new("ab");
        assert!(map.to_utf16(3).is_err());
        assert!(map.from_utf16(3).is_err());
        assert_eq!(map.to_utf16(2).unwrap(), 2);
    }

    #[test]
    fn empty_text() {
        let map = OffsetMap::new("");
        assert_eq!((map.to_utf16(0).unwrap(), map.from_utf16(0).unwrap()), (0, 0));
    }
}
