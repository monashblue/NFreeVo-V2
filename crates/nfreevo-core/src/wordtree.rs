//! Word tree: what comes before and after every occurrence of one word.

use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub struct Node {
    pub word: String,
    pub count: usize,
    pub children: Vec<Node>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WordTree {
    pub total: usize,
    /// Words that come before, nearest word first.
    pub before: Vec<Node>,
    pub after: Vec<Node>,
}

/// Lower-cased words: letters and digits, joined by single hyphens ("sosial-budaya").
pub fn tokens(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = text.to_lowercase().chars().collect::<Vec<_>>().into_iter().peekable();
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() || (c == '-' && !word.is_empty() && chars.peek().is_some_and(|n| n.is_alphanumeric())) {
            word.push(c);
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

#[derive(Default)]
struct Trie {
    count: usize,
    next: BTreeMap<String, Trie>,
}

fn add(root: &mut Trie, path: impl Iterator<Item = String>) {
    let mut node = root;
    for word in path {
        node = node.next.entry(word).or_default();
        node.count += 1;
    }
}

/// Busiest branches first, ties alphabetical, at most `width` per level.
fn nodes(trie: &Trie, width: usize) -> Vec<Node> {
    let mut branches: Vec<(&String, &Trie)> = trie.next.iter().collect();
    branches.sort_by(|a, b| b.1.count.cmp(&a.1.count).then_with(|| a.0.cmp(b.0)));
    branches
        .into_iter()
        .take(width)
        .map(|(word, child)| Node { word: word.clone(), count: child.count, children: nodes(child, width) })
        .collect()
}

/// `word` must be a single word; anything else gives an empty tree.
pub fn word_tree(texts: &[&str], word: &str, depth: usize, width: usize) -> WordTree {
    let mut target = tokens(word);
    let mut tree = WordTree { total: 0, before: Vec::new(), after: Vec::new() };
    let (Some(target), true) = (target.pop(), target.is_empty()) else { return tree };
    let (mut before, mut after) = (Trie::default(), Trie::default());
    for text in texts {
        let words = tokens(text);
        for (i, w) in words.iter().enumerate() {
            if *w != target {
                continue;
            }
            tree.total += 1;
            add(&mut after, words.iter().skip(i + 1).take(depth).cloned());
            add(&mut before, words[..i].iter().rev().take(depth).cloned());
        }
    }
    tree.before = nodes(&before, width);
    tree.after = nodes(&after, width);
    tree
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(word: &str, count: usize) -> Node {
        Node { word: word.to_string(), count, children: Vec::new() }
    }

    #[test]
    fn tokens_keep_hyphenated_words_and_digits() {
        assert_eq!(tokens("Sosial-budaya, 2026! - ya"), vec!["sosial-budaya", "2026", "ya"]);
        assert!(tokens(" .. ").is_empty());
    }

    #[test]
    fn counts_what_follows_and_precedes_each_occurrence() {
        let tree = word_tree(&["Saya minum kopi pahit. Dia minum kopi manis. Kopi dingin."], "kopi", 2, 5);
        assert_eq!(tree.total, 3);
        assert_eq!(tree.after.len(), 3);
        assert_eq!(tree.after.iter().map(|n| (n.word.as_str(), n.count)).collect::<Vec<_>>(), vec![("dingin", 1), ("manis", 1), ("pahit", 1)]);
        assert_eq!(tree.before[0].word, "minum");
        assert_eq!(tree.before[0].count, 2);
        assert_eq!(tree.before[0].children, vec![leaf("dia", 1), leaf("saya", 1)]);
    }

    #[test]
    fn depth_width_and_ordering_are_respected() {
        let text = "a kopi b c kopi b d kopi x";
        let tree = word_tree(&[text], "KOPI", 1, 1);
        assert_eq!(tree.after, vec![leaf("b", 2)]);
        assert_eq!(tree.before, vec![leaf("a", 1)]);
    }

    #[test]
    fn works_across_documents_and_rejects_non_single_words() {
        let tree = word_tree(&["kopi hitam", "kopi hitam", "teh"], "kopi", 1, 5);
        assert_eq!((tree.total, tree.after), (2, vec![leaf("hitam", 2)]));
        assert_eq!(word_tree(&["kopi hitam"], "kopi hitam", 1, 5).total, 0);
        assert_eq!(word_tree(&["kopi hitam"], "  ", 1, 5).total, 0);
        assert_eq!(word_tree(&["kopi hitam"], "tidak ada", 1, 5).total, 0);
    }
}
