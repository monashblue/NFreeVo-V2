//! Line-break and control-character cleanup (the part of normalization that needs no tables).

fn is_dropped(c: char) -> bool {
    matches!(c,
        '\u{00}'..='\u{08}' | '\u{0e}'..='\u{1f}' | '\u{7f}'..='\u{9f}'
        | '\u{fdd0}'..='\u{fdef}' | '\u{fffe}' | '\u{ffff}')
}

/// Every line break becomes `\n`; control characters and non-characters are removed.
/// Tab and `\n` are kept.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\u{0b}' | '\u{0c}' | '\u{2028}' | '\u{2029}' => out.push('\n'),
            c if is_dropped(c) => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn all_breaks_become_lf() {
        assert_eq!(clean("A\r\nB\u{2028}C\u{0b}D\rE\u{0c}F"), "A\nB\nC\nD\nE\nF");
    }

    #[test]
    fn keeps_tab_and_lf_drops_controls() {
        assert_eq!(clean("a\tb\nc\u{00}\u{08}\u{7f}\u{85}\u{fdd0}\u{ffff}d"), "a\tb\ncd");
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        assert_eq!(clean("Literasi 😀 é"), "Literasi 😀 é");
    }
}
