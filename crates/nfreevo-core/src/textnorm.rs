//! Text normalization applied once at import, and to names and notes.

use unicode_normalization::UnicodeNormalization;

use crate::textclean;

/// Line breaks to `\n`, control characters removed, then Unicode NFC.
pub fn normalize_text(text: &str) -> String {
    textclean::clean(text).nfc().collect()
}

/// Same as `normalize_text`, then trimmed. `None` counts as empty.
pub fn normalize_metadata(text: Option<&str>) -> String {
    normalize_text(text.unwrap_or("")).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_and_nfc() {
        assert_eq!(normalize_text("A\r\nB\u{2028}C\u{0b}D"), "A\nB\nC\nD");
        assert_eq!(normalize_text("e\u{0301}"), "é");
    }

    #[test]
    fn metadata_is_trimmed() {
        assert_eq!(normalize_metadata(Some("  judul \r\n")), "judul");
        assert_eq!(normalize_metadata(None), "");
    }
}
