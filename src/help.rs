//! The `?` help popup: a key table in a centered box (spec: `KEYS.md`).
//! The tool keeps `Option<u16>` (the scroll, `None` when closed) and passes
//! keys to [`key`] while the popup is open.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Widget};

use crate::keys::{Nav, nav};

/// One group of keys: a heading and `(keys, what they do)` rows.
pub struct Section<'a> {
    pub title: &'a str,
    pub keys: &'a [(&'a str, &'a str)],
}

/// The `:` command line rows for a `?` popup, the same in every tool
/// (`KEYS.md`, "Command line").
pub const COMMAND_LINE: Section<'static> = Section {
    title: "Command line",
    keys: &[
        (":", "open it (typing off, or the filter or search is empty)"),
        (":q :quit", "quit"),
        (":help", "this help"),
        (":theme dark|light", "color theme"),
        ("enter", "run (in an empty line: close)"),
        ("esc", "close, keep the text for the next :"),
    ],
};

/// The completion popup rows for a `?` popup, the same in every tool
/// (`KEYS.md`, "Completion").
pub const COMPLETION: Section<'static> = Section {
    title: "Completion popup",
    keys: &[
        ("field:  ctrl-space", "open it: the values of a field / every item"),
        ("↑ ↓  ctrl-j ctrl-k", "move (↑ is next: the popup is above)"),
        ("ctrl-n ctrl-p", "next / previous item"),
        ("tab enter", "accept the item"),
        ("esc", "close it, keep the text"),
    ],
};

/// The help popup. Render it over the whole frame.
pub struct Help<'a> {
    title: &'a str,
    body: Text<'a>,
    scroll: u16,
    border: Style,
}

impl<'a> Help<'a> {
    /// A popup with a key table built from `sections`.
    pub fn new(title: &'a str, sections: &'a [Section<'a>]) -> Self {
        Self::text(title, sections_text(sections))
    }

    /// A popup with free text, for a tool that keeps its help as text.
    pub fn text(title: &'a str, body: impl Into<Text<'a>>) -> Self {
        Self {
            title,
            body: body.into(),
            scroll: 0,
            border: crate::theme::palette().accent,
        }
    }

    pub fn scroll(mut self, scroll: u16) -> Self {
        self.scroll = scroll;
        self
    }

    pub fn border_style(mut self, style: Style) -> Self {
        self.border = style;
        self
    }
}

fn sections_text<'a>(sections: &'a [Section<'a>]) -> Text<'a> {
    let width = sections
        .iter()
        .flat_map(|s| s.keys)
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(0);
    let accent = crate::theme::palette().accent;
    let mut lines = Vec::new();
    for (i, s) in sections.iter().enumerate() {
        if i > 0 {
            lines.push(Line::default());
        }
        lines.push(Line::from(s.title).bold());
        for (keys, what) in s.keys {
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(format!("{keys:<width$}"), accent),
                Span::raw("  "),
                Span::raw(*what),
            ]));
        }
    }
    Text::from(lines)
}

impl Widget for Help<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let text = self.body;
        let w = (text.width() as u16 + 4)
            .max(self.title.chars().count() as u16 + 6)
            .min(area.width);
        let h = (text.height() as u16 + 2).min(area.height);
        let max = (text.height() as u16).saturating_sub(h.saturating_sub(2));
        let [row] = Layout::vertical([Constraint::Length(h)]).flex(Flex::Center).areas(area);
        let [rect] = Layout::horizontal([Constraint::Length(w)])
            .flex(Flex::Center)
            .areas(row);
        Clear.render(rect, buf);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(self.border)
            .title(format!(" {} · ? or esc to close ", self.title));
        Paragraph::new(text)
            .block(block)
            .scroll((self.scroll.min(max), 0))
            .render(rect, buf);
    }
}

/// Handles a key while help is open. Returns the new scroll, or `None` to close.
/// The widget clamps the scroll to the text.
pub fn key(scroll: u16, k: &KeyEvent) -> Option<u16> {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    match k.code {
        KeyCode::Esc | KeyCode::F(1) | KeyCode::Char('q' | '?') => return None,
        KeyCode::Char('c') if ctrl => return None,
        KeyCode::Char('n' | 'j' | 'e') if ctrl => return Some(scroll.saturating_add(1)),
        KeyCode::Char('p' | 'k' | 'y') if ctrl => return Some(scroll.saturating_sub(1)),
        _ => {}
    }
    Some(match nav(k) {
        Some(Nav::Down) => scroll.saturating_add(1),
        Some(Nav::Up) => scroll.saturating_sub(1),
        Some(Nav::HalfDown) => scroll.saturating_add(10),
        Some(Nav::HalfUp) => scroll.saturating_sub(10),
        Some(Nav::PageDown) => scroll.saturating_add(20),
        Some(Nav::PageUp) => scroll.saturating_sub(20),
        Some(Nav::Top) => 0,
        Some(Nav::Bottom) => u16::MAX,
        None => scroll,
    })
}
