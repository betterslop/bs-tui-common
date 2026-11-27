//! The `\` search of a log or pager: `n` / `N` jump between matching lines
//! without hiding the others (spec: `KEYS.md`). The text box is a
//! [`FilterBox::closed`](crate::filter::FilterBox::closed).

use crate::query::Filter;

/// The indexes of the lines that `filter` matches.
pub fn hits<'a>(lines: impl IntoIterator<Item = &'a str>, filter: &Filter) -> Vec<usize> {
    lines
        .into_iter()
        .enumerate()
        .filter(|(_, l)| filter.is_match(*l))
        .map(|(i, _)| i)
        .collect()
}

/// The next (`forward`) or previous match after `current`, with wrap-around.
/// Without a current match, the first match at or after `from` (for example the
/// top line on screen). Returns the position in `hits`.
pub fn jump(hits: &[usize], current: Option<usize>, from: usize, forward: bool) -> Option<usize> {
    if hits.is_empty() {
        return None;
    }
    let from = current.unwrap_or(from);
    Some(if forward {
        hits.iter()
            .position(|&h| if current.is_none() { h >= from } else { h > from })
            .unwrap_or(0)
    } else {
        hits.iter().rposition(|&h| h < from).unwrap_or(hits.len() - 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jumps_wrap() {
        let h = [2, 5, 9];
        assert_eq!(jump(&h, None, 3, true), Some(1));
        assert_eq!(jump(&h, Some(9), 0, true), Some(0));
        assert_eq!(jump(&h, Some(2), 0, false), Some(2));
        assert_eq!(jump(&[], None, 0, true), None);
        let f = Filter::new("err", &[], true).unwrap().unwrap();
        assert_eq!(hits(["ok", "error", "fine", "err"], &f), [1, 3]);
    }
}
