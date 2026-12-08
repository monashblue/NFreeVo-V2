//! Compound coding queries over half-open code-point ranges of one document.

use crate::intervals::{merge_intervals, Interval};

fn overlaps(a: Interval, b: Interval) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Characters between two ranges. Zero when they overlap or touch.
fn gap(a: Interval, b: Interval) -> i64 {
    if a.1 <= b.0 {
        b.0 - a.1
    } else if b.1 <= a.0 {
        a.0 - b.1
    } else {
        0
    }
}

fn sorted_unique(mut found: Vec<Interval>) -> Vec<Interval> {
    found.sort_unstable();
    found.dedup();
    found
}

/// A and B: the stretches that carry both codes.
pub fn both(a: &[Interval], b: &[Interval]) -> Vec<Interval> {
    let mut shared = Vec::new();
    for &x in a {
        for &y in b {
            if overlaps(x, y) {
                shared.push((x.0.max(y.0), x.1.min(y.1)));
            }
        }
    }
    merge_intervals(shared)
}

/// A or B: every stretch carried by either code, joined where ranges overlap or touch.
pub fn either(a: &[Interval], b: &[Interval]) -> Vec<Interval> {
    merge_intervals(a.iter().chain(b.iter()).copied())
}

/// A near B: whole A ranges that lie within `distance` characters of some B range.
pub fn near(a: &[Interval], b: &[Interval], distance: i64) -> Vec<Interval> {
    sorted_unique(a.iter().copied().filter(|&x| b.iter().any(|&y| gap(x, y) <= distance)).collect())
}

/// A without B: whole A ranges that share no character with any B range.
pub fn without(a: &[Interval], b: &[Interval]) -> Vec<Interval> {
    sorted_unique(a.iter().copied().filter(|&x| !b.iter().any(|&y| overlaps(x, y))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_returns_the_shared_stretch_and_ignores_touching_ranges() {
        assert_eq!(both(&[(0, 10), (20, 30)], &[(5, 25)]), vec![(5, 10), (20, 25)]);
        assert_eq!(both(&[(0, 5)], &[(5, 9)]), Vec::<Interval>::new());
        assert_eq!(both(&[(0, 5)], &[]), Vec::<Interval>::new());
    }

    #[test]
    fn near_keeps_whole_a_ranges_within_the_distance() {
        let a = [(0, 5), (20, 25), (100, 110)];
        let b = [(8, 10)];
        assert_eq!(near(&a, &b, 3), vec![(0, 5)]);
        assert_eq!(near(&a, &b, 10), vec![(0, 5), (20, 25)]);
        assert_eq!(near(&a, &b, 0), Vec::<Interval>::new());
        assert_eq!(near(&[(0, 5)], &[(5, 9)], 0), vec![(0, 5)]);
        assert_eq!(near(&[(0, 5), (0, 5)], &[(2, 3)], 0), vec![(0, 5)]);
    }

    #[test]
    fn without_drops_any_a_range_that_overlaps_b() {
        let a = [(0, 5), (10, 15), (20, 25)];
        assert_eq!(without(&a, &[(4, 11)]), vec![(20, 25)]);
        assert_eq!(without(&a, &[(5, 10)]), vec![(0, 5), (10, 15), (20, 25)]);
        assert_eq!(without(&a, &[]), a.to_vec());
    }

    #[test]
    fn either_joins_overlapping_and_touching_ranges() {
        assert_eq!(either(&[(0, 5), (20, 25)], &[(5, 8), (22, 30)]), vec![(0, 8), (20, 30)]);
        assert_eq!(either(&[], &[]), Vec::<Interval>::new());
        assert_eq!(either(&[(3, 4)], &[]), vec![(3, 4)]);
    }
}
