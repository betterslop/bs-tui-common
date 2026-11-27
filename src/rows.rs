//! Multi-line list rows: each row ends with a rule, and the marker of the
//! selected row covers the row's text lines.
//!
//! Give every `List` item the same height: the text lines, then [`rule`]. After
//! the list is rendered, call [`paint_selected`] to finish the selected row.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::theme::{MARKER, palette};

/// The rule that ends a row. The list clips it, so the list's width is enough.
pub fn rule(width: u16) -> Line<'static> {
    Line::from(Span::styled("─".repeat(width as usize), palette().border))
}

/// Finish the selected row after the list is rendered. The list draws the marker
/// on the first line only and fills the whole row with the `selected` background.
/// This extends the marker down the text lines and takes the background off the
/// rule.
///
/// `inner` is the list's area inside its borders, `offset` the list's scroll
/// offset (`ListState::offset`), and `row_height` the lines per row, rule
/// included.
pub fn paint_selected(buf: &mut Buffer, inner: Rect, selected: usize, offset: usize, row_height: u16) {
    // A row taller than the list is not drawn by `List`: paint no marker.
    if row_height < 2 || selected < offset || row_height > inner.height {
        return;
    }
    let top = inner.y.saturating_add((selected - offset) as u16 * row_height);
    for y in top..top.saturating_add(row_height - 1) {
        if y >= inner.bottom() {
            return;
        }
        buf.set_string(inner.x, y, MARKER, palette().marker);
    }
    let rule_y = top.saturating_add(row_height - 1);
    if rule_y < inner.bottom() {
        buf.set_style(
            Rect::new(inner.x, rule_y, inner.width, 1),
            Style::default()
                .bg(Color::Reset)
                .remove_modifier(Modifier::REVERSED | Modifier::BOLD),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_spans_text_lines_and_rule_loses_the_background() {
        let inner = Rect::new(1, 1, 6, 8);
        let mut buf = Buffer::empty(Rect::new(0, 0, 8, 10));
        buf.set_style(inner, Style::default().bg(Color::Blue));
        // Row height 4 (3 text lines and a rule); the second visible row is selected.
        paint_selected(&mut buf, inner, 3, 2, 4);

        for y in 5..8 {
            assert_eq!(buf[(1, y)].symbol(), MARKER, "line {y}");
        }
        assert_ne!(buf[(1, 4)].symbol(), MARKER);
        assert_ne!(buf[(1, 8)].symbol(), MARKER);
        assert_eq!(buf[(3, 8)].bg, Color::Reset);
        assert_eq!(buf[(3, 7)].bg, Color::Blue);
    }

    #[test]
    fn rows_cut_off_by_the_list_edge_do_not_panic() {
        let inner = Rect::new(0, 0, 4, 5);
        let mut buf = Buffer::empty(inner);
        paint_selected(&mut buf, inner, 1, 0, 4);
        paint_selected(&mut buf, inner, 0, 3, 4);
        paint_selected(&mut buf, inner, 0, 0, 1);
    }
}
