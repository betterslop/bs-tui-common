//! A small action menu in a centered popup. The tool keeps `Option<usize>` (the
//! selected item, `None` when closed) and passes keys to [`key`] while it is open.
//!
//! Item keys must not be `j`, `k` or `q`: those move and close.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Widget};

use crate::keys::{Nav, nav};
use crate::theme::{MARKER, palette};

/// One menu entry: the key that runs it and its label.
pub struct Item<'a> {
    pub key: char,
    pub label: &'a str,
}

/// The menu popup. Render it over the whole frame.
pub struct Menu<'a> {
    title: &'a str,
    items: &'a [Item<'a>],
    selected: usize,
}

impl<'a> Menu<'a> {
    pub fn new(title: &'a str, items: &'a [Item<'a>], selected: usize) -> Self {
        Self { title, items, selected }
    }
}

impl Widget for Menu<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let pal = palette();
        let title = format!(" {} · esc to close ", self.title);
        let label_width = self.items.iter().map(|i| i.label.chars().count()).max().unwrap_or(0);
        // marker, key, label, with a space on each side.
        let w = (label_width as u16 + 8)
            .max(title.chars().count() as u16 + 2)
            .min(area.width);
        let h = (self.items.len() as u16 + 2).min(area.height);
        let [row] = Layout::vertical([Constraint::Length(h)]).flex(Flex::Center).areas(area);
        let [rect] = Layout::horizontal([Constraint::Length(w)])
            .flex(Flex::Center)
            .areas(row);
        Clear.render(rect, buf);
        let lines: Vec<Line> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let selected = i == self.selected;
                let (mark, base) = if selected {
                    (Span::styled(MARKER, pal.marker), pal.selected)
                } else {
                    (Span::raw(" "), Style::new())
                };
                Line::from(vec![
                    mark,
                    Span::raw(" "),
                    Span::styled(item.key.to_string(), pal.accent),
                    Span::raw("  "),
                    Span::raw(item.label),
                ])
                .style(base)
            })
            .collect();
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(pal.accent)
            .title(title);
        Paragraph::new(lines).block(block).render(rect, buf);
    }
}

/// What a key did in an open menu.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Still open; `selected` may have moved.
    Open,
    /// Closed with no choice.
    Close,
    /// The index of the item chosen.
    Pick(usize),
}

/// Handles a key while the menu is open: `j k ↑ ↓ Ctrl-J Ctrl-K` move, `Enter` or an item's key
/// runs it, `Esc` or `q` closes.
pub fn key(selected: &mut usize, items: &[Item], k: &KeyEvent) -> Outcome {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    match k.code {
        KeyCode::Esc | KeyCode::Char('q') => return Outcome::Close,
        KeyCode::Char('c') if ctrl => return Outcome::Close,
        KeyCode::Enter => return Outcome::Pick((*selected).min(items.len().saturating_sub(1))),
        KeyCode::Char(c) if !ctrl => {
            if let Some(i) = items.iter().position(|item| item.key == c) {
                return Outcome::Pick(i);
            }
        }
        _ => {}
    }
    // The menu has no text field, so `Ctrl-J` `Ctrl-K` move, as in the lists.
    let step = match k.code {
        KeyCode::Char('j') if ctrl => Some(Nav::Down),
        KeyCode::Char('k') if ctrl => Some(Nav::Up),
        _ => nav(k),
    };
    match step {
        Some(Nav::Down) => *selected = (*selected + 1).min(items.len().saturating_sub(1)),
        Some(Nav::Up) => *selected = selected.saturating_sub(1),
        Some(Nav::Top) => *selected = 0,
        Some(Nav::Bottom) => *selected = items.len().saturating_sub(1),
        _ => {}
    }
    Outcome::Open
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: &[Item] = &[
        Item {
            key: 'd',
            label: "Devin",
        },
        Item {
            key: 'r',
            label: "Resume",
        },
        Item {
            key: 'i',
            label: "Copy ID",
        },
    ];

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn moves_and_clamps() {
        let mut sel = 0;
        assert_eq!(key(&mut sel, ITEMS, &press(KeyCode::Char('j'))), Outcome::Open);
        assert_eq!(sel, 1);
        key(&mut sel, ITEMS, &press(KeyCode::Down));
        key(&mut sel, ITEMS, &press(KeyCode::Down));
        assert_eq!(sel, 2);
        key(&mut sel, ITEMS, &press(KeyCode::Char('k')));
        assert_eq!(sel, 1);
        key(&mut sel, ITEMS, &press(KeyCode::Char('g')));
        assert_eq!(sel, 0);
    }

    #[test]
    fn ctrl_j_and_ctrl_k_move() {
        let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
        let mut sel = 0;
        assert_eq!(key(&mut sel, ITEMS, &ctrl('j')), Outcome::Open);
        assert_eq!(sel, 1);
        key(&mut sel, ITEMS, &ctrl('j'));
        key(&mut sel, ITEMS, &ctrl('j'));
        assert_eq!(sel, 2);
        key(&mut sel, ITEMS, &ctrl('k'));
        assert_eq!(sel, 1);
    }

    #[test]
    fn enter_and_item_keys_pick() {
        let mut sel = 1;
        assert_eq!(key(&mut sel, ITEMS, &press(KeyCode::Enter)), Outcome::Pick(1));
        assert_eq!(key(&mut sel, ITEMS, &press(KeyCode::Char('i'))), Outcome::Pick(2));
        assert_eq!(key(&mut sel, ITEMS, &press(KeyCode::Char('x'))), Outcome::Open);
    }

    #[test]
    fn esc_and_q_close() {
        let mut sel = 0;
        assert_eq!(key(&mut sel, ITEMS, &press(KeyCode::Esc)), Outcome::Close);
        assert_eq!(key(&mut sel, ITEMS, &press(KeyCode::Char('q'))), Outcome::Close);
    }
}
