//! A one-line text box with the readline keys (spec: `KEYS.md`, "Text input").

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Span;
use unicode_width::UnicodeWidthChar;

/// What a key did to a [`LineEditor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// The text changed.
    Changed,
    /// Only the cursor moved.
    Moved,
    /// The key is not a text key. The caller handles it.
    Ignored,
}

/// Text and a cursor. The cursor is a char index, `0..=len`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineEditor {
    chars: Vec<char>,
    cursor: usize,
}

impl LineEditor {
    pub fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let cursor = chars.len();
        Self { chars, cursor }
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Replace the text and put the cursor at the end.
    pub fn set(&mut self, text: &str) {
        *self = Self::new(text);
    }

    pub fn clear(&mut self) {
        self.chars.clear();
        self.cursor = 0;
    }

    pub fn insert(&mut self, c: char) {
        self.chars.insert(self.cursor, c);
        self.cursor += 1;
    }

    /// Replace chars `a..b` with `text` and put the cursor after it.
    pub(crate) fn replace_range(&mut self, a: usize, b: usize, text: &str) {
        let b = b.min(self.chars.len());
        let a = a.min(b);
        let new: Vec<char> = text.chars().collect();
        self.cursor = a + new.len();
        self.chars.splice(a..b, new);
    }

    /// Handles a readline key. Keys with Alt and keys this box does not use
    /// return [`Edit::Ignored`].
    pub fn key(&mut self, k: &KeyEvent) -> Edit {
        if k.modifiers.contains(KeyModifiers::ALT) {
            return Edit::Ignored;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Char('b') if ctrl => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.chars.len()),
            KeyCode::Char('f') if ctrl => self.cursor = (self.cursor + 1).min(self.chars.len()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::Char('a') if ctrl => self.cursor = 0,
            KeyCode::End => self.cursor = self.chars.len(),
            KeyCode::Char('e') if ctrl => self.cursor = self.chars.len(),
            KeyCode::Backspace => return self.backspace(),
            KeyCode::Char('h') if ctrl => return self.backspace(),
            KeyCode::Delete => {
                if self.cursor >= self.chars.len() {
                    return Edit::Ignored;
                }
                self.chars.remove(self.cursor);
                return Edit::Changed;
            }
            KeyCode::Char('w') if ctrl => {
                let mut start = self.cursor;
                while start > 0 && self.chars[start - 1].is_whitespace() {
                    start -= 1;
                }
                while start > 0 && !self.chars[start - 1].is_whitespace() {
                    start -= 1;
                }
                return self.delete(start, self.cursor);
            }
            KeyCode::Char('u') if ctrl => return self.delete(0, self.cursor),
            KeyCode::Char(c) if !ctrl => {
                self.insert(c);
                return Edit::Changed;
            }
            _ => return Edit::Ignored,
        }
        Edit::Moved
    }

    fn backspace(&mut self) -> Edit {
        if self.cursor == 0 {
            return Edit::Moved;
        }
        self.delete(self.cursor - 1, self.cursor)
    }

    fn delete(&mut self, start: usize, end: usize) -> Edit {
        if start == end {
            return Edit::Moved;
        }
        self.chars.drain(start..end);
        self.cursor = start;
        Edit::Changed
    }

    /// The part of the text that fits in `width` columns, scrolled so the
    /// cursor shows, and the cursor's column in that part.
    pub fn view(&self, width: u16) -> (String, u16) {
        let width = width.max(1) as usize;
        let w = |c: &char| c.width().unwrap_or(0);
        // Start as far right as needed for the cursor (and one cell for it) to fit.
        let mut start = 0;
        let mut used: usize = self.chars[..self.cursor].iter().map(w).sum::<usize>() + 1;
        while used > width && start < self.cursor {
            used -= w(&self.chars[start]);
            start += 1;
        }
        let mut text = String::new();
        let mut cols = 0;
        for c in &self.chars[start..] {
            if cols + w(c) > width {
                break;
            }
            cols += w(c);
            text.push(*c);
        }
        let col = self.chars[start..self.cursor].iter().map(w).sum::<usize>() as u16;
        (text, col)
    }

    /// The text with a `█` block at the cursor, for a status bar that has no
    /// terminal cursor.
    pub fn spans_with_block(&self) -> Vec<Span<'static>> {
        let before: String = self.chars[..self.cursor].iter().collect();
        let after: String = self.chars[self.cursor..].iter().collect();
        vec![Span::raw(before), Span::raw("█"), Span::raw(after)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(e: &mut LineEditor, code: KeyCode, m: KeyModifiers) -> Edit {
        e.key(&KeyEvent::new(code, m))
    }

    #[test]
    fn readline_keys() {
        let none = KeyModifiers::NONE;
        let ctrl = KeyModifiers::CONTROL;
        let mut e = LineEditor::new("foo bar");
        assert_eq!(press(&mut e, KeyCode::Char('w'), ctrl), Edit::Changed);
        assert_eq!(e.text(), "foo ");
        press(&mut e, KeyCode::Char('a'), ctrl);
        press(&mut e, KeyCode::Char('x'), none);
        assert_eq!(e.text(), "xfoo ");
        press(&mut e, KeyCode::Right, none);
        press(&mut e, KeyCode::Delete, none);
        assert_eq!(e.text(), "xfo ");
        press(&mut e, KeyCode::Char('e'), ctrl);
        press(&mut e, KeyCode::Char('u'), ctrl);
        assert!(e.is_empty());
        assert_eq!(press(&mut e, KeyCode::Char('j'), ctrl), Edit::Ignored);
        assert_eq!(press(&mut e, KeyCode::Enter, none), Edit::Ignored);
    }

    #[test]
    fn view_scrolls_to_the_cursor() {
        let e = LineEditor::new("abcdefgh");
        assert_eq!(e.view(4), ("fgh".to_string(), 3));
        let mut e = LineEditor::new("abcdefgh");
        e.cursor = 0;
        assert_eq!(e.view(4), ("abcd".to_string(), 0));
    }
}
