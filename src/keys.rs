//! Standard movement keys (spec: `KEYS.md`).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// A movement in a list or a pager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Top,
    Bottom,
    HalfUp,
    HalfDown,
    PageUp,
    PageDown,
}

/// The movement for `k`, if it is one: `j k ↑ ↓`, `g G Home End`,
/// `Ctrl-D Ctrl-U` (half page), `Ctrl-F Ctrl-B PgDn PgUp` (page).
pub fn nav(k: &KeyEvent) -> Option<Nav> {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    Some(match k.code {
        // Shift-↓/↑ scroll the other pane (`scroll_line`), not the list.
        KeyCode::Down | KeyCode::Up if shift => return None,
        KeyCode::Char('d') if ctrl => Nav::HalfDown,
        KeyCode::Char('u') if ctrl => Nav::HalfUp,
        KeyCode::Char('f') if ctrl => Nav::PageDown,
        KeyCode::Char('b') if ctrl => Nav::PageUp,
        _ if ctrl => return None,
        KeyCode::Char('j') | KeyCode::Down => Nav::Down,
        KeyCode::Char('k') | KeyCode::Up => Nav::Up,
        KeyCode::Char('g') | KeyCode::Home => Nav::Top,
        KeyCode::Char('G') | KeyCode::End => Nav::Bottom,
        KeyCode::PageDown => Nav::PageDown,
        KeyCode::PageUp => Nav::PageUp,
        _ => return None,
    })
}

/// `Ctrl-C`: quit, from every mode. Check it before any other key.
pub fn is_quit(k: &KeyEvent) -> bool {
    k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL)
}

/// `Ctrl-L`: clear the filter and the search, and type a new query, from every
/// mode (`KEYS.md`).
pub fn is_reset(k: &KeyEvent) -> bool {
    k.code == KeyCode::Char('l') && k.modifiers.contains(KeyModifiers::CONTROL)
}

/// Pager scroll keys for a preview or log next to a list: `Ctrl-E Ctrl-Y`
/// (one line), `Shift-↓ Shift-↑` (one line).
pub fn scroll_line(k: &KeyEvent) -> Option<isize> {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    match k.code {
        KeyCode::Char('e') if ctrl => Some(1),
        KeyCode::Char('y') if ctrl => Some(-1),
        KeyCode::Down if shift => Some(1),
        KeyCode::Up if shift => Some(-1),
        _ => None,
    }
}

impl Nav {
    /// The new position in a list of `len` rows with `page` visible rows.
    pub fn apply(self, pos: usize, len: usize, page: usize) -> usize {
        let last = len.saturating_sub(1);
        let page = page.max(1);
        let to = match self {
            Nav::Up => pos.saturating_sub(1),
            Nav::Down => pos + 1,
            Nav::Top => 0,
            Nav::Bottom => last,
            Nav::HalfUp => pos.saturating_sub((page / 2).max(1)),
            Nav::HalfDown => pos + (page / 2).max(1),
            Nav::PageUp => pos.saturating_sub(page),
            Nav::PageDown => pos + page,
        };
        to.min(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: KeyCode, m: KeyModifiers) -> KeyEvent {
        KeyEvent::new(c, m)
    }

    #[test]
    fn keys_and_moves() {
        let none = KeyModifiers::NONE;
        let ctrl = KeyModifiers::CONTROL;
        assert_eq!(nav(&key(KeyCode::Char('j'), none)), Some(Nav::Down));
        assert_eq!(nav(&key(KeyCode::Char('d'), ctrl)), Some(Nav::HalfDown));
        assert_eq!(nav(&key(KeyCode::Char('j'), ctrl)), None);
        assert_eq!(nav(&key(KeyCode::Char('x'), none)), None);
        assert_eq!(Nav::Down.apply(9, 10, 5), 9);
        assert_eq!(Nav::HalfDown.apply(0, 100, 20), 10);
        assert_eq!(Nav::PageUp.apply(5, 100, 20), 0);
        assert_eq!(Nav::Bottom.apply(0, 0, 20), 0);
        assert_eq!(scroll_line(&key(KeyCode::Char('e'), ctrl)), Some(1));
        assert!(is_reset(&key(KeyCode::Char('l'), ctrl)));
        assert!(!is_reset(&key(KeyCode::Char('l'), none)));
        let shift = KeyModifiers::SHIFT;
        assert_eq!(nav(&key(KeyCode::Down, shift)), None);
        assert_eq!(scroll_line(&key(KeyCode::Down, shift)), Some(1));
        assert_eq!(nav(&key(KeyCode::Char('G'), shift)), Some(Nav::Bottom));
    }
}
