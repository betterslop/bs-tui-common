//! Matched text in the `matched` role, in every pane (spec: `LOOK.md`).

use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::theme::palette;

/// Sorts `ranges` and merges the ones that overlap or touch.
pub fn merge(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|r| r.start);
    let mut out: Vec<Range<usize>> = Vec::new();
    for r in ranges.into_iter().filter(|r| r.start < r.end) {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// `text` in `base`, with the byte ranges in `ranges` in `matched`. The
/// ranges may overlap and come in any order. Ranges outside `text` or not on
/// a char boundary are skipped.
pub fn spans<'a>(text: &'a str, base: Style, ranges: Vec<Range<usize>>) -> Vec<Span<'a>> {
    let matched = palette().matched;
    let mut spans = Vec::new();
    let mut at = 0;
    for r in merge(ranges) {
        if r.end > text.len() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) || r.start < at {
            continue;
        }
        if r.start > at {
            spans.push(Span::styled(&text[at..r.start], base));
        }
        spans.push(Span::styled(&text[r.clone()], matched));
        at = r.end;
    }
    if at < text.len() || spans.is_empty() {
        spans.push(Span::styled(&text[at..], base));
    }
    spans
}

/// [`spans`] as a line.
pub fn line<'a>(text: &'a str, base: Style, ranges: Vec<Range<usize>>) -> Line<'a> {
    Line::from(spans(text, base, ranges))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_and_splits() {
        assert_eq!(merge(vec![5..7, 0..2, 1..3, 7..8]), vec![0..3, 5..8]);
        let s = spans("abcdef", Style::new(), vec![1..2, 4..6]);
        let parts: Vec<&str> = s.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(parts, ["a", "b", "cd", "ef"]);
        assert_eq!(spans("é", Style::new(), vec![0..1, 0..1]).len(), 1);
    }
}
