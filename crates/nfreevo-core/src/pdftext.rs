//! Cleanup of text pulled out of a PDF, and the check for a missing text layer.

/// Fewer letters and digits than this in the whole file means a scan or an image-only PDF.
const MIN_TEXT_CHARS: usize = 20;

pub fn has_text_layer(text: &str) -> bool {
    text.chars().filter(|c| c.is_alphanumeric()).count() >= MIN_TEXT_CHARS
}

/// Page breaks become one blank line, trailing spaces go, runs of blank lines shrink to one.
pub fn tidy_pdf_text(raw: &str) -> String {
    let unified = raw.replace("\r\n", "\n").replace('\r', "\n").replace('\u{c}', "\n\n");
    let mut out = String::with_capacity(unified.len());
    let mut blank_run = 0;
    for line in unified.split('\n') {
        let line = line.trim_end();
        if line.is_empty() {
            blank_run += 1;
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
            if blank_run > 0 {
                out.push('\n');
            }
        }
        blank_run = 0;
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_breaks_and_blank_runs_become_one_blank_line() {
        assert_eq!(tidy_pdf_text("a  \r\nb\n\n\n\n\u{c}c\n\u{c}"), "a\nb\n\nc");
    }

    #[test]
    fn empty_and_whitespace_only_input_give_empty_text() {
        assert_eq!(tidy_pdf_text(""), "");
        assert_eq!(tidy_pdf_text(" \n\u{c}\n \t"), "");
    }

    #[test]
    fn text_layer_needs_enough_letters_or_digits() {
        assert!(!has_text_layer(" \n\u{c} . , \n"));
        assert!(!has_text_layer("hal 1"));
        assert!(has_text_layer("Saya suka membaca di perpustakaan kampus."));
    }
}
