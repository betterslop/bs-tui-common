//! The inline completion popup (spec: `KEYS.md`, "Completion"; `LOOK.md`).
//!
//! The tool finds the candidates for the word under the cursor and keeps a
//! [`Completion`]. [`key`] moves the selection, [`accept`] puts the selected
//! text in a [`LineEditor`], and [`Popup`] draws the list next to the word.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};
use unicode_width::UnicodeWidthStr;

use crate::frame::popup;
use crate::input::LineEditor;
use crate::theme::{MARKER, palette};

/// Collect at most this many candidates.
pub const MAX_ITEMS: usize = 50;
/// Show at most this many rows.
pub(crate) const MAX_ROWS: usize = 8;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Candidate {
    /// Replaces the word under the cursor.
    pub text: String,
    /// Shown in the popup, for example the text without a `field:` prefix.
    pub label: String,
    /// Shown dim next to the label: "field", "value" … Can be empty.
    pub kind: &'static str,
    /// Char positions in `label` to highlight as matched, sorted.
    pub hl: Vec<u32>,
}

impl Candidate {
    pub fn new(text: String, kind: &'static str) -> Self {
        Self {
            label: text.clone(),
            text,
            kind,
            hl: Vec::new(),
        }
    }
}

/// Candidates for one word, and the selected one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Completion {
    /// Char range of the word that a candidate replaces.
    pub start: usize,
    pub end: usize,
    /// Never empty: with no candidates there is no completion.
    pub items: Vec<Candidate>,
    pub selected: usize,
}

/// What a key did in an open popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The selection moved.
    Moved,
    /// `Tab` or `Enter`: accept the selected item. The tool calls [`accept`]
    /// and decides what else `Enter` does.
    Accept,
    /// `Esc`: close the popup and keep the text.
    Close,
    /// Not a popup key. The caller handles it.
    Ignored,
}

/// Handle a popup key. `up_is_next` is true when the popup is above the text,
/// so the arrows move the way they point on the screen.
/// `Shift-↓` `Shift-↑` are not popup keys: they scroll a preview (`KEYS.md`).
pub fn key(c: &mut Completion, k: &KeyEvent, up_is_next: bool) -> Outcome {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    let down = if up_is_next { -1 } else { 1 };
    let delta = match k.code {
        KeyCode::Down if !shift => down,
        KeyCode::Up if !shift => -down,
        KeyCode::Char('j') if ctrl => down,
        KeyCode::Char('k') if ctrl => -down,
        KeyCode::Char('n') if ctrl => 1,
        KeyCode::Char('p') if ctrl => -1,
        KeyCode::Tab | KeyCode::Enter => return Outcome::Accept,
        KeyCode::Esc => return Outcome::Close,
        _ => return Outcome::Ignored,
    };
    let n = c.items.len().max(1) as isize;
    c.selected = (c.selected as isize + delta).rem_euclid(n) as usize;
    Outcome::Moved
}

/// The values that match `needle`, case-insensitive: an exact match first,
/// then values that start with it, then values that contain it. At most
/// [`MAX_ITEMS`] of each group.
pub fn rank(needle: &str, values: impl IntoIterator<Item = String>) -> Vec<String> {
    let lower = needle.to_lowercase();
    let (mut prefix, mut inner) = (Vec::new(), Vec::new());
    for v in values {
        let l = v.to_lowercase();
        if l == lower {
            prefix.insert(0, v);
        } else if l.starts_with(&lower) {
            prefix.push(v);
        } else if l.contains(&lower) && inner.len() < MAX_ITEMS {
            inner.push(v);
        }
        if prefix.len() >= MAX_ITEMS {
            break;
        }
    }
    prefix.extend(inner);
    prefix
}

/// Replace the completed word in `e` with the selected item's text.
pub fn accept(e: &mut LineEditor, c: &Completion) {
    if let Some(item) = c.items.get(c.selected) {
        e.replace_range(c.start, c.end, &item.text);
    }
}

/// The popup next to the word it completes. Render it on the whole screen
/// area (`frame.area()`); it places itself and stays inside that area.
pub struct Popup<'a> {
    completion: &'a Completion,
    /// The screen cell of the first char of the word.
    anchor: Position,
    /// Draw above the anchor row (text at the bottom), else below it.
    above: bool,
    style: Style,
}

impl<'a> Popup<'a> {
    pub fn new(completion: &'a Completion, anchor: Position, above: bool) -> Self {
        Self {
            completion,
            anchor,
            above,
            style: Style::new(),
        }
    }

    /// The base style of the popup, for a tool with its own background.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl Widget for Popup<'_> {
    fn render(self, screen: Rect, buf: &mut Buffer) {
        let c = self.completion;
        if c.items.is_empty() || screen.is_empty() {
            return;
        }
        let pal = palette();
        // Above the anchor, the popup never covers the anchor row: on a short
        // screen it shows fewer rows.
        let room = if self.above {
            self.anchor.y.saturating_sub(screen.y)
        } else {
            screen.bottom().saturating_sub(self.anchor.y + 1)
        };
        let rows = c.items.len().min(MAX_ROWS).min(room.saturating_sub(2) as usize);
        if rows == 0 {
            return;
        }
        // At most half the screen wide. Long labels lose their middle.
        let max_label = (screen.width as usize / 2).max(20);
        let label_w = c
            .items
            .iter()
            .map(|i| i.label.width())
            .max()
            .unwrap_or(0)
            .min(max_label);
        // Show the kind column only when the items mix kinds.
        let show_kind = c.items.iter().any(|i| i.kind != c.items[0].kind);
        let kind_w = if show_kind {
            c.items.iter().map(|i| i.kind.width()).max().unwrap_or(0)
        } else {
            0
        };
        let gap = if kind_w > 0 { 1 } else { 0 };
        // Border, marker column, label, kind.
        let width = ((label_w + gap + kind_w + 3) as u16).min(screen.width);
        let height = rows as u16 + 2;
        let y = if self.above {
            self.anchor.y - height
        } else {
            self.anchor.y + 1
        };
        let x = self
            .anchor
            .x
            .saturating_sub(1)
            .clamp(screen.x, screen.right().saturating_sub(width));
        let area = Rect {
            x,
            y,
            width,
            height: height.min(screen.bottom().saturating_sub(y)),
        };
        if area.is_empty() {
            return;
        }

        // Keep the selected item in view.
        let selected = c.selected.min(c.items.len() - 1);
        let first = selected.saturating_sub(rows - 1);
        let mut lines: Vec<Line> = c.items[first..first + rows]
            .iter()
            .enumerate()
            .map(|(k, item)| {
                let label = shorten(&item.label, label_w);
                let pad = label_w.saturating_sub(label.width()) + gap;
                // A shortened label has other positions, so it gets no highlight.
                let mut spans: Vec<Span> = if label == item.label && !item.hl.is_empty() {
                    label
                        .chars()
                        .enumerate()
                        .map(|(i, ch)| {
                            let hit = item.hl.binary_search(&(i as u32)).is_ok();
                            Span::styled(ch.to_string(), if hit { pal.matched } else { Style::new() })
                        })
                        .collect()
                } else {
                    vec![Span::raw(label)]
                };
                spans.push(Span::raw(" ".repeat(pad)));
                spans.push(Span::styled(
                    format!("{:>kind_w$}", if show_kind { item.kind } else { "" }),
                    pal.dim,
                ));
                if first + k == selected {
                    spans.insert(0, Span::styled(MARKER, pal.marker));
                    Line::from(spans).style(pal.selected)
                } else {
                    spans.insert(0, Span::raw(" "));
                    Line::from(spans)
                }
            })
            .collect();
        // The first item sits next to the text.
        if self.above {
            lines.reverse();
        }
        let block = popup(Line::default());
        let block = if c.items.len() > rows {
            let count = Line::from(format!(" {}/{} ", selected + 1, c.items.len())).right_aligned();
            if self.above {
                block.title_top(count)
            } else {
                block.title_bottom(count)
            }
        } else {
            block
        };
        Clear.render(area, buf);
        Paragraph::new(lines).block(block).style(self.style).render(area, buf);
    }
}

/// `text` cut to `max` columns, with `…` in place of the middle.
fn shorten(text: &str, max: usize) -> String {
    if text.width() <= max {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let keep = max.saturating_sub(1);
    let head = keep / 3;
    let tail = keep - head;
    let head: String = chars[..head.min(chars.len())].iter().collect();
    let tail: String = chars[chars.len().saturating_sub(tail)..].iter().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn completion(words: &[&str]) -> Completion {
        Completion {
            start: 0,
            end: 2,
            items: words.iter().map(|w| Candidate::new(w.to_string(), "field")).collect(),
            selected: 0,
        }
    }

    fn press(c: &mut Completion, code: KeyCode, m: KeyModifiers, up_is_next: bool) -> Outcome {
        key(c, &KeyEvent::new(code, m), up_is_next)
    }

    #[test]
    fn keys_move_in_screen_order() {
        let none = KeyModifiers::NONE;
        let ctrl = KeyModifiers::CONTROL;
        let mut c = completion(&["a", "b", "c"]);
        // Popup below the text: Down is the next item.
        assert_eq!(press(&mut c, KeyCode::Down, none, false), Outcome::Moved);
        assert_eq!(c.selected, 1);
        press(&mut c, KeyCode::Char('k'), ctrl, false);
        assert_eq!(c.selected, 0);
        // Popup above the text: Up is the next item, and it wraps.
        press(&mut c, KeyCode::Down, none, true);
        assert_eq!(c.selected, 2);
        press(&mut c, KeyCode::Up, none, true);
        assert_eq!(c.selected, 0);
        press(&mut c, KeyCode::Char('j'), ctrl, true);
        assert_eq!(c.selected, 2);
        // C-n / C-p do not depend on the side.
        press(&mut c, KeyCode::Char('n'), ctrl, true);
        assert_eq!(c.selected, 0);
        press(&mut c, KeyCode::Char('p'), ctrl, false);
        assert_eq!(c.selected, 2);

        assert_eq!(press(&mut c, KeyCode::Tab, none, false), Outcome::Accept);
        assert_eq!(press(&mut c, KeyCode::Enter, none, false), Outcome::Accept);
        assert_eq!(press(&mut c, KeyCode::Esc, none, false), Outcome::Close);
        assert_eq!(press(&mut c, KeyCode::Char('j'), none, false), Outcome::Ignored);
        // Shift-arrows scroll the preview, not the popup.
        assert_eq!(press(&mut c, KeyCode::Up, KeyModifiers::SHIFT, false), Outcome::Ignored);
        assert_eq!(
            press(&mut c, KeyCode::Down, KeyModifiers::SHIFT, true),
            Outcome::Ignored
        );
        assert_eq!(c.selected, 2);
    }

    #[test]
    fn accept_replaces_the_word() {
        let mut e = LineEditor::new("st foo");
        // Cursor after "st".
        e.key(&KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
        e.key(&KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        e.key(&KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        let mut c = completion(&["state:", "status:"]);
        c.selected = 1;
        accept(&mut e, &c);
        assert_eq!(e.text(), "status: foo");
        assert_eq!(e.cursor(), 7);
    }

    fn render(c: &Completion, anchor: Position, above: bool) -> Vec<String> {
        let mut t = Terminal::new(TestBackend::new(30, 6)).unwrap();
        t.draw(|f| f.render_widget(Popup::new(c, anchor, above), f.area()))
            .unwrap();
        let buf = t.backend().buffer();
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    #[test]
    fn popup_draws_above_with_first_item_next_to_the_text() {
        let c = completion(&["status:", "state:"]);
        let rows = render(&c, Position::new(3, 5), true);
        assert_eq!(
            rows,
            [
                "                              ",
                "  ╭────────╮                  ",
                "  │ state: │                  ",
                "  │▌status:│                  ",
                "  ╰────────╯                  ",
                "                              ",
            ]
        );
    }

    #[test]
    fn popup_draws_below_with_kinds_and_count() {
        let mut c = completion(&["a", "b", "c", "d", "e", "f", "g", "h", "i"]);
        c.items[0].kind = "op";
        c.selected = 8;
        let mut t = Terminal::new(TestBackend::new(30, 12)).unwrap();
        t.draw(|f| f.render_widget(Popup::new(&c, Position::new(0, 0), false), f.area()))
            .unwrap();
        let buf = t.backend().buffer();
        let row = |y: u16| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>();
        // The selected (last) item is in view; the count is on the bottom border.
        assert_eq!(row(2), "│ b field│                    ");
        assert_eq!(row(9), "│▌i field│                    ");
        assert_eq!(row(10), "╰─── 9/9 ╯                    ");
    }

    #[test]
    fn popup_never_covers_the_anchor_row() {
        // 8 items above an anchor on the last row of a 6-row screen: 3 rows fit.
        let c = completion(&["a", "b", "c", "d", "e", "f", "g", "h"]);
        let rows = render(&c, Position::new(1, 5), true);
        assert_eq!(rows[1], "│ c│                          ");
        assert_eq!(rows[3], "│▌a│                          ");
        assert_eq!(rows[4], "╰──╯                          ");
        assert_eq!(rows[5], "                              ");
        // No room for one row: no popup.
        assert!(
            render(&c, Position::new(1, 1), true)
                .iter()
                .all(|r| r.trim().is_empty())
        );
    }

    #[test]
    fn rank_puts_exact_then_prefix_then_inner() {
        let values = ["main", "dev", "domain", "Main"].map(String::from);
        assert_eq!(rank("main", values), ["Main", "main", "domain"]);
    }

    #[test]
    fn shorten_keeps_both_ends() {
        assert_eq!(shorten("abcdefghij", 6), "a…ghij");
        assert_eq!(shorten("abc", 6), "abc");
    }
}
