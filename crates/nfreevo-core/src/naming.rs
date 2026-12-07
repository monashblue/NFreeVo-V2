//! Code names derived from selected text (in vivo coding).

pub const IN_VIVO_MAX_NAME: usize = 80;

/// Whitespace runs become one space, then the result is cut at `max` characters.
/// The caller normalizes and trims the result; an empty string means "nothing to name".
pub fn in_vivo_name(selected: &str, max: usize) -> String {
    let collapsed = selected.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_spaces_and_line_breaks() {
        assert_eq!(in_vivo_name("Saya  merasa\ncemas", 80), "Saya merasa cemas");
    }

    #[test]
    fn cuts_by_characters_not_bytes() {
        assert_eq!(in_vivo_name("ééééé", 3), "ééé");
        assert_eq!(in_vivo_name(&"a".repeat(200), IN_VIVO_MAX_NAME).chars().count(), 80);
    }

    #[test]
    fn whitespace_only_gives_empty() {
        assert_eq!(in_vivo_name(" \n\t ", 80), "");
    }
}
