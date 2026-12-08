//! Literal phrase search returning code-point ranges.

fn same_char(a: char, b: char, case_sensitive: bool) -> bool {
    a == b || (!case_sensitive && a.to_lowercase().eq(b.to_lowercase()))
}

/// Finds non-overlapping matches of `query` in `text`.
///
/// Whitespace runs in the query match any whitespace run in the text, so a
/// phrase still matches across a line break. Returns at most `limit` ranges.
pub fn find_phrase(text: &str, query: &str, case_sensitive: bool, limit: usize) -> Vec<(usize, usize)> {
    let tokens: Vec<Vec<char>> = query.split_whitespace().map(|t| t.chars().collect()).collect();
    if tokens.is_empty() || limit == 0 {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let match_at = |from: usize| -> Option<usize> {
        let mut pos = from;
        for (n, token) in tokens.iter().enumerate() {
            if n > 0 {
                let gap = chars[pos..].iter().take_while(|c| c.is_whitespace()).count();
                if gap == 0 {
                    return None;
                }
                pos += gap;
            }
            for &want in token {
                if pos >= chars.len() || !same_char(chars[pos], want, case_sensitive) {
                    return None;
                }
                pos += 1;
            }
        }
        Some(pos)
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match match_at(i) {
            Some(end) => {
                found.push((i, end));
                if found.len() >= limit {
                    break;
                }
                i = end;
            }
            None => i += 1,
        }
    }
    found
}

/// Text around `[start, end)`, `margin` characters each side, whitespace collapsed.
pub fn context(text: &str, start: usize, end: usize, margin: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let from = start.saturating_sub(margin);
    let to = (end + margin).min(chars.len());
    let slice: String = chars[from..to].iter().collect();
    slice.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Literasi digital dan literasi informasi. DIGITAL 😀";

    fn slice(text: &str, (a, b): (usize, usize)) -> String {
        text.chars().skip(a).take(b - a).collect()
    }

    #[test]
    fn finds_all_case_insensitive_matches_in_code_points() {
        let found = find_phrase(TEXT, "digital", false, 100);
        assert_eq!(found.len(), 2);
        assert_eq!(slice(TEXT, found[0]).to_lowercase(), "digital");
        assert_eq!(slice(TEXT, found[1]), "DIGITAL");
        assert_eq!(found[0], (9, 16));
    }

    #[test]
    fn case_sensitive_finds_only_exact() {
        assert_eq!(find_phrase(TEXT, "DIGITAL", true, 100).len(), 1);
        assert_eq!(find_phrase(TEXT, "Digital", true, 100).len(), 0);
    }

    #[test]
    fn blank_query_and_zero_limit_find_nothing() {
        assert!(find_phrase(TEXT, "   ", false, 100).is_empty());
        assert!(find_phrase(TEXT, "", false, 100).is_empty());
        assert!(find_phrase(TEXT, "digital", false, 0).is_empty());
    }

    #[test]
    fn phrase_matches_across_line_breaks_and_extra_spaces() {
        let text = "saya merasa\n  cemas hari ini";
        let found = find_phrase(text, "merasa cemas", false, 10);
        assert_eq!(found, vec![(5, 19)]);
        assert_eq!(slice(text, found[0]), "merasa\n  cemas");
        assert!(find_phrase("merasacemas", "merasa cemas", false, 10).is_empty());
    }

    #[test]
    fn limit_stops_early_and_matches_do_not_overlap() {
        assert_eq!(find_phrase("aaaa", "aa", false, 100), vec![(0, 2), (2, 4)]);
        assert_eq!(find_phrase("a a a a", "a", false, 2).len(), 2);
    }

    #[test]
    fn context_trims_and_collapses() {
        let text = "satu  dua\ntiga empat lima";
        assert_eq!(context(text, 10, 14, 4), "dua tiga emp");
        assert_eq!(context(text, 0, 4, 100), "satu dua tiga empat lima");
    }
}
