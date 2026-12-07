//! Word frequency over plain text.

use std::collections::{HashMap, HashSet};

/// Words are runs of letters and digits, optionally joined by single hyphens
/// ("sosial-budaya"). One-letter words and stopwords are skipped. Sorted by
/// count (high first), then alphabetically.
pub fn word_frequency<S: AsRef<str>>(text: &str, stopwords: &[S], limit: usize) -> Vec<(String, usize)> {
    let blocked: HashSet<String> = stopwords.iter().map(|w| w.as_ref().to_lowercase()).collect();
    let lowered = text.to_lowercase();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut word = String::new();
    let mut chars = lowered.chars().peekable();
    let mut flush = |word: &mut String| {
        if word.chars().count() > 1 && !blocked.contains(word.as_str()) {
            *counts.entry(std::mem::take(word)).or_insert(0) += 1;
        } else {
            word.clear();
        }
    };
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() {
            word.push(c);
        } else if c == '-' && !word.is_empty() && chars.peek().is_some_and(|n| n.is_alphanumeric()) {
            word.push(c);
        } else {
            flush(&mut word);
        }
    }
    flush(&mut word);
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(limit);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [&str; 0] = [];

    #[test]
    fn counts_and_orders_by_frequency_then_word() {
        let got = word_frequency("Literasi digital, literasi informasi. DIGITAL!", &NONE, 10);
        assert_eq!(
            got,
            vec![
                ("digital".to_string(), 2),
                ("literasi".to_string(), 2),
                ("informasi".to_string(), 1)
            ]
        );
    }

    #[test]
    fn skips_stopwords_case_insensitively_and_one_letter_words() {
        let got = word_frequency("Dan a b Literasi dan DAN", &["dan"], 10);
        assert_eq!(got, vec![("literasi".to_string(), 1)]);
    }

    #[test]
    fn keeps_hyphenated_words_whole_and_ignores_loose_hyphens() {
        let got = word_frequency("sosial-budaya - sosial-budaya -x y-", &NONE, 10);
        assert_eq!(got, vec![("sosial-budaya".to_string(), 2)]);
    }

    #[test]
    fn handles_digits_underscores_and_unicode() {
        let got = word_frequency("covid19 covid19 a_b éé éé", &NONE, 10);
        assert_eq!(
            got,
            vec![("covid19".to_string(), 2), ("éé".to_string(), 2)]
        );
    }

    #[test]
    fn limit_truncates() {
        assert_eq!(word_frequency("aa bb cc aa bb aa", &NONE, 2).len(), 2);
        assert!(word_frequency("aa", &NONE, 0).is_empty());
    }
}
