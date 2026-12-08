//! Bytes of a `.txt` file to text: UTF-16 with BOM, UTF-8 (BOM allowed), or Windows-1252 on request.

use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum TxtError {
    /// Not UTF-8 and no fallback was chosen; the caller may offer Windows-1252.
    NotUtf8,
    InvalidUtf16,
    /// A byte that Windows-1252 leaves undefined.
    UndefinedByte(u8),
}

impl fmt::Display for TxtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TxtError::NotUtf8 => f.write_str("File bukan UTF-8; pengguna dapat memilih Windows-1252"),
            TxtError::InvalidUtf16 => f.write_str("File UTF-16 rusak atau terpotong."),
            TxtError::UndefinedByte(b) => write!(f, "Byte 0x{b:02X} tidak terdefinisi di Windows-1252."),
        }
    }
}

impl std::error::Error for TxtError {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fallback {
    None,
    Windows1252,
}

/// Characters for bytes 0x80..=0x9F in Windows-1252; `\0` marks the five undefined bytes.
const CP1252_HIGH: [char; 32] = [
    '€', '\0', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\0', 'Ž', '\0', '\0', '‘', '’', '“', '”',
    '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\0', 'ž', 'Ÿ',
];

fn decode_cp1252(raw: &[u8]) -> Result<String, TxtError> {
    raw.iter()
        .map(|&b| match b {
            0x80..=0x9F => match CP1252_HIGH[usize::from(b - 0x80)] {
                '\0' => Err(TxtError::UndefinedByte(b)),
                c => Ok(c),
            },
            _ => Ok(char::from(b)),
        })
        .collect()
}

fn decode_utf16(raw: &[u8]) -> Result<String, TxtError> {
    let little = raw.starts_with(&[0xFF, 0xFE]);
    let body = &raw[2..];
    let (pairs, remainder) = body.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(TxtError::InvalidUtf16);
    }
    let units = pairs
        .iter()
        .map(|pair| if little { u16::from_le_bytes(*pair) } else { u16::from_be_bytes(*pair) });
    char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| TxtError::InvalidUtf16)
}

pub fn decode_txt(raw: &[u8], fallback: Fallback) -> Result<String, TxtError> {
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(raw);
    }
    let body = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    match std::str::from_utf8(body) {
        Ok(text) => Ok(text.to_string()),
        Err(_) if fallback == Fallback::Windows1252 => decode_cp1252(raw),
        Err(_) => Err(TxtError::NotUtf8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_with_and_without_bom() {
        assert_eq!(decode_txt("halo é".as_bytes(), Fallback::None).unwrap(), "halo é");
        assert_eq!(decode_txt(b"\xEF\xBB\xBFhalo", Fallback::None).unwrap(), "halo");
    }

    #[test]
    fn utf16_both_byte_orders() {
        assert_eq!(decode_txt(b"\xFF\xFEh\0i\0", Fallback::None).unwrap(), "hi");
        assert_eq!(decode_txt(b"\xFE\xFF\0h\0i", Fallback::None).unwrap(), "hi");
        assert_eq!(decode_txt(b"\xFF\xFEh", Fallback::None), Err(TxtError::InvalidUtf16));
    }

    #[test]
    fn non_utf8_needs_a_chosen_fallback() {
        let raw = b"caf\xE9 \x93ok\x94";
        assert_eq!(decode_txt(raw, Fallback::None), Err(TxtError::NotUtf8));
        assert_eq!(decode_txt(raw, Fallback::Windows1252).unwrap(), "café “ok”");
    }

    #[test]
    fn undefined_windows_1252_byte_is_an_error() {
        assert_eq!(decode_txt(b"a\x81", Fallback::Windows1252), Err(TxtError::UndefinedByte(0x81)));
    }

    #[test]
    fn empty_input_is_empty_text() {
        assert_eq!(decode_txt(b"", Fallback::None).unwrap(), "");
    }
}
