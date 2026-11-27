//! A popup that picks one value from a list (spec: `KEYS.md`, "Menus and
//! pickers"). It opens with typing on; the text filters the list.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};

use crate::filter::{FilterBox, Outcome};
use crate::frame::{center, popup};
use crate::theme::{MARKER, palette};

/// What a key did in an open picker.
#[derive(Debug, PartialEq, Eq)]
pub enum Pick {
    /// The picker stays open.
    Open,
    /// `Enter`: the index of the picked item in the full list, or `None` when
    /// no item matches the text (the caller may use [`Picker::text`]).
    Picked(Option<usize>),
    /// `Esc` or `q` outside typing: close without a pick.
    Closed,
}

pub struct Picker {
    title: String,
    items: Vec<String>,
    filter: FilterBox,
    /// The selected row among the visible items.
    selected: usize,
}

impl Picker {
    /// `selected` is an index in `items` to start on.
    pub fn new(title: impl Into<String>, items: Vec<String>, selected: usize) -> Self {
        Self {
            title: title.into(),
            selected: selected.min(items.len().saturating_sub(1)),
            items,
            filter: FilterBox::new(&[]),
        }
    }

    /// True while the picker's text box types. Then `?` and letters are text,
    /// and `F1` opens help (`KEYS.md`).
    pub fn typing(&self) -> bool {
        self.filter.typing()
    }

    /// The typed text.
    pub fn text(&self) -> String {
        self.filter.text()
    }

    /// An invalid `/regex/` in the text. Show it in the status bar in `error`
    /// (`LOOK.md`); the last valid filter stays active.
    pub fn error(&self) -> Option<&str> {
        self.filter.error()
    }

    /// The popup title: ` Title `, or ` Title shown/total ` while the text
    /// hides items (`LOOK.md`).
    pub fn title(&self) -> String {
        crate::frame::pane_title(
            &self.title,
            self.visible().len(),
            self.items.len(),
            self.filter.active(),
        )
    }

    /// Indexes in the full list of the items that match the text.
    pub fn visible(&self) -> Vec<usize> {
        (0..self.items.len())
            .filter(|&i| self.filter.is_match(self.items[i].as_str()))
            .collect()
    }

    pub fn key(&mut self, k: &KeyEvent) -> Pick {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let len = self.visible().len();
        let down = |s: &mut usize| *s = (*s + 1).min(len.saturating_sub(1));
        let up = |s: &mut usize| *s = s.saturating_sub(1);
        match k.code {
            KeyCode::Enter => return Pick::Picked(self.visible().get(self.selected).copied()),
            KeyCode::Down => down(&mut self.selected),
            KeyCode::Up => up(&mut self.selected),
            KeyCode::Char('j') if ctrl => down(&mut self.selected),
            KeyCode::Char('k') if ctrl => up(&mut self.selected),
            _ if self.filter.typing() => {
                if self.filter.key(k) == Outcome::Changed {
                    self.selected = 0;
                }
            }
            KeyCode::Esc | KeyCode::Char('q') => return Pick::Closed,
            KeyCode::Char('j') => down(&mut self.selected),
            KeyCode::Char('k') => up(&mut self.selected),
            KeyCode::Char('/') => self.filter.start(),
            _ => {}
        }
        Pick::Open
    }
}

impl Picker {
    /// The popup's rectangle in `area`, the area it renders in.
    pub fn rect(&self, area: Rect) -> Rect {
        let width = self
            .items
            .iter()
            .map(|s| s.chars().count())
            .chain([self.title().chars().count()])
            .max()
            .unwrap_or(0) as u16
            + 6;
        center(area, width.clamp(20, 60), self.visible().len() as u16 + 4)
    }

    /// The first visible row on screen, for `page` rows.
    fn first(&self, page: usize) -> usize {
        self.selected.saturating_sub(page.saturating_sub(1))
    }

    /// A left click at (`x`, `y`) in `area`: a click on a row picks it, a
    /// click outside the popup closes it.
    pub fn click(&mut self, area: Rect, x: u16, y: u16) -> Pick {
        let rect = self.rect(area);
        if !rect.contains((x, y).into()) {
            return Pick::Closed;
        }
        let page = rect.height.saturating_sub(4) as usize;
        let top = rect.y + 3;
        if y < top || y >= top + page as u16 {
            return Pick::Open;
        }
        let row = self.first(page) + (y - top) as usize;
        match self.visible().get(row) {
            Some(&i) => Pick::Picked(Some(i)),
            None => Pick::Open,
        }
    }

    /// The mouse wheel: move the selection by `delta` rows.
    pub fn scroll(&mut self, delta: isize) {
        let len = self.visible().len();
        self.selected = self.selected.saturating_add_signed(delta).min(len.saturating_sub(1));
    }
}

impl Widget for &Picker {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let pal = palette();
        let visible = self.visible();
        let rect = self.rect(area);
        Clear.render(rect, buf);
        let mut lines = vec![Line::from(
            [
                vec![Span::styled("/", pal.accent)],
                self.filter.editor().spans_with_block(),
            ]
            .concat(),
        )];
        if !self.filter.typing() {
            lines[0].spans.retain(|s| s.content != "█");
        }
        lines.push(Line::default());
        let page = rect.height.saturating_sub(4) as usize;
        for (row, &i) in visible.iter().enumerate().skip(self.first(page)).take(page) {
            let item = self.items[i].as_str();
            let selected = row == self.selected;
            let (mark, style) = if selected {
                (Span::styled(MARKER, pal.marker), pal.selected)
            } else {
                (Span::raw(" "), Style::new())
            };
            let mut spans = vec![mark, Span::raw(" ")];
            spans.extend(crate::highlight::spans(
                item,
                Style::new(),
                self.filter.highlights(item),
            ));
            lines.push(Line::from(spans).style(style));
        }
        Paragraph::new(lines).block(popup(self.title())).render(rect, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    #[test]
    fn filter_then_pick() {
        let items = vec!["main".to_string(), "dev".to_string(), "release".to_string()];
        let mut p = Picker::new("Branch", items, 0);
        p.key(&key(KeyCode::Char('e')));
        assert_eq!(p.visible(), [1, 2]);
        assert_eq!(p.title(), " Branch 2/3 ");
        for c in " /[/".chars() {
            p.key(&key(KeyCode::Char(c)));
        }
        assert!(p.error().is_some());
        for _ in 0..4 {
            p.key(&key(KeyCode::Backspace));
        }
        assert!(p.error().is_none());
        p.key(&key(KeyCode::Down));
        assert_eq!(p.key(&key(KeyCode::Enter)), Pick::Picked(Some(2)));
        p.key(&key(KeyCode::Char('x')));
        p.key(&key(KeyCode::Char('x')));
        assert_eq!(p.key(&key(KeyCode::Enter)), Pick::Picked(None));
        assert_eq!(p.text(), "exx");
        assert!(p.typing());
        assert_eq!(p.key(&key(KeyCode::Esc)), Pick::Open);
        assert!(!p.typing());
        assert_eq!(p.key(&key(KeyCode::Char('q'))), Pick::Closed);
    }

    #[test]
    fn click_picks_the_row() {
        let items = vec!["main".to_string(), "dev".to_string(), "release".to_string()];
        let mut p = Picker::new("Branch", items, 0);
        let area = Rect::new(0, 0, 80, 20);
        let r = p.rect(area);
        // Border, the text line and a blank line come before the rows.
        assert_eq!(p.click(area, r.x + 2, r.y + 4), Pick::Picked(Some(1)));
        assert_eq!(p.click(area, r.x + 2, r.y + 1), Pick::Open);
        assert_eq!(p.click(area, 0, 0), Pick::Closed);
    }
}
