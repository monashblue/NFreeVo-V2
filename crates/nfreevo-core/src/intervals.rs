//! Half-open `[start, end)` ranges over code-point offsets.

pub type Interval = (i64, i64);

/// Sorts, drops empty ranges, and joins ranges that overlap or touch.
pub fn merge_intervals(intervals: impl IntoIterator<Item = Interval>) -> Vec<Interval> {
    let mut ordered: Vec<Interval> = intervals.into_iter().filter(|&(a, b)| b > a).collect();
    ordered.sort_unstable();
    let mut merged: Vec<Interval> = Vec::with_capacity(ordered.len());
    for (start, end) in ordered {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// Removes `[cut_start, cut_end)` from every range, splitting where needed.
pub fn subtract_interval(intervals: &[Interval], cut_start: i64, cut_end: i64) -> Vec<Interval> {
    if cut_end <= cut_start {
        return intervals.to_vec();
    }
    let mut result = Vec::with_capacity(intervals.len() + 1);
    for &(start, end) in intervals {
        if end <= cut_start || start >= cut_end {
            result.push((start, end));
            continue;
        }
        if start < cut_start {
            result.push((start, cut_start));
        }
        if end > cut_end {
            result.push((cut_end, end));
        }
    }
    result
}

/// Share of the text covered by the union of the ranges, as a percentage.
pub fn interval_coverage(intervals: impl IntoIterator<Item = Interval>, text_length: i64) -> f64 {
    if text_length <= 0 {
        return 0.0;
    }
    let covered: i64 = merge_intervals(intervals).iter().map(|&(a, b)| b - a).sum();
    covered as f64 / text_length as f64 * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_touching_and_overlap() {
        assert_eq!(merge_intervals([(0, 2), (2, 4), (8, 9), (3, 7)]), vec![(0, 7), (8, 9)]);
    }

    #[test]
    fn merge_drops_empty_and_reversed() {
        assert_eq!(merge_intervals([(5, 5), (7, 3), (1, 2)]), vec![(1, 2)]);
    }

    #[test]
    fn subtract_middle_edges_and_miss() {
        assert_eq!(subtract_interval(&[(0, 10)], 3, 7), vec![(0, 3), (7, 10)]);
        assert_eq!(subtract_interval(&[(0, 10)], 0, 4), vec![(4, 10)]);
        assert_eq!(subtract_interval(&[(0, 10)], 8, 20), vec![(0, 8)]);
        assert_eq!(subtract_interval(&[(0, 3)], 5, 9), vec![(0, 3)]);
        assert_eq!(subtract_interval(&[(2, 4)], 0, 10), vec![]);
        assert_eq!(subtract_interval(&[(0, 10)], 5, 5), vec![(0, 10)]);
    }

    #[test]
    fn coverage_counts_union() {
        assert_eq!(interval_coverage([(0, 5), (3, 8)], 10), 80.0);
        assert_eq!(interval_coverage([(0, 5)], 0), 0.0);
    }
}
