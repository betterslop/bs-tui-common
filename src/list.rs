//! Selection and mouse helpers for lists and tables (spec: `KEYS.md`, "Lists").
//! They work on `ListState::selected_mut()` and `TableState::selected_mut()`.

use std::collections::BTreeSet;

use ratatui::layout::Rect;

use crate::keys::Nav;

/// Rows the mouse wheel moves the selection or scrolls a pane.
pub const WHEEL_STEP: usize = 3;

/// Applies a movement key to a selection over `len` visible rows, with `page`
/// rows on screen.
pub fn apply(selected: &mut Option<usize>, nav: Nav, len: usize, page: usize) {
    *selected = (len > 0).then(|| nav.apply(selected.unwrap_or(0), len, page));
}

/// Moves a selection over `len` visible rows by `delta` rows (the wheel).
pub fn step(selected: &mut Option<usize>, len: usize, delta: isize) {
    *selected = (len > 0).then(|| selected.unwrap_or(0).saturating_add_signed(delta).min(len - 1));
}

/// Keeps a selection inside `len` visible rows, for example after the filter
/// hid rows.
pub fn clamp(selected: &mut Option<usize>, len: usize) {
    *selected = (len > 0).then(|| selected.unwrap_or(0).min(len - 1));
}

/// The visible row under screen row `y` in a list drawn in `inner` (inside its
/// borders), scrolled by `offset`, with `row_height` lines per row and `len`
/// visible rows.
pub fn row_at(inner: Rect, y: u16, offset: usize, row_height: u16, len: usize) -> Option<usize> {
    if y < inner.y || y >= inner.bottom() || row_height == 0 {
        return None;
    }
    let i = offset + ((y - inner.y) / row_height) as usize;
    (i < len).then_some(i)
}

/// Marked rows for multi-select (`Tab`). It holds indexes in the full list,
/// not in the visible rows, so marks stay on their items while a filter hides
/// rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks(BTreeSet<usize>);

impl Marks {
    /// Marks `item`, or unmarks it when it is marked.
    pub fn toggle(&mut self, item: usize) {
        if !self.0.remove(&item) {
            self.0.insert(item);
        }
    }

    pub fn contains(&self, item: usize) -> bool {
        self.0.contains(&item)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The marked items, in list order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().copied()
    }

    /// What `Enter` acts on: the marked items, or `selected` when none is marked.
    pub fn or_selected(&self, selected: Option<usize>) -> Vec<usize> {
        if self.0.is_empty() {
            selected.into_iter().collect()
        } else {
            self.iter().collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_stay_in_the_visible_rows() {
        let mut s = Some(8);
        step(&mut s, 5, 3);
        assert_eq!(s, Some(4));
        apply(&mut s, Nav::Top, 5, 10);
        assert_eq!(s, Some(0));
        step(&mut s, 0, 1);
        assert_eq!(s, None);
        let inner = Rect::new(1, 1, 10, 6);
        assert_eq!(row_at(inner, 3, 2, 1, 10), Some(4));
        assert_eq!(row_at(inner, 3, 2, 1, 4), None);
        assert_eq!(row_at(inner, 0, 0, 1, 4), None);
    }

    #[test]
    fn marks() {
        let mut m = Marks::default();
        assert_eq!(m.or_selected(Some(3)), [3]);
        m.toggle(5);
        m.toggle(1);
        m.toggle(5);
        assert_eq!(m.or_selected(Some(3)), [1]);
        assert!(m.contains(1) && m.len() == 1);
    }
}
