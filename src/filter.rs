//! The `/` filter box of a list (spec: `KEYS.md`, `QUERY.md`).
//!
//! The box owns its completion popup. A list that completes field names and
//! values passes keys to [`FilterBox::key_with`] (or [`FilterBox::popup_key`]
//! first, when it takes some keys itself) and draws the popup with
//! [`crate::frame::filter_popup`].

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::complete::{self, Candidate, Completion, MAX_ITEMS, rank};
use crate::input::{Edit, LineEditor};
use crate::keys;
use crate::query::{Filter, Record};

/// What a key did to a [`FilterBox`] while typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The filter text changed. Select the first row again.
    Changed,
    /// The cursor moved, or typing stopped (`Esc`). The text stays.
    Kept,
    /// Not a text key. The caller handles it (`Enter`, `↑` `↓`).
    Ignored,
}

/// The filter text, its compiled form, and whether the user is typing it.
pub struct FilterBox {
    fields: &'static [&'static str],
    editor: LineEditor,
    typing: bool,
    filter: Option<Filter>,
    /// An invalid `/regex/`. The last valid filter stays active.
    error: Option<String>,
    /// The completion popup, while typing.
    completion: Option<Completion>,
}

impl FilterBox {
    /// A filter box with typing on, as every list opens (`KEYS.md`).
    pub fn new(fields: &'static [&'static str]) -> Self {
        Self {
            fields,
            editor: LineEditor::default(),
            typing: true,
            filter: None,
            error: None,
            completion: None,
        }
    }

    pub fn typing(&self) -> bool {
        self.typing
    }

    pub fn text(&self) -> String {
        self.editor.text()
    }

    pub fn editor(&self) -> &LineEditor {
        &self.editor
    }

    pub fn filter(&self) -> Option<&Filter> {
        self.filter.as_ref()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// True when a filter hides rows.
    pub fn active(&self) -> bool {
        self.filter.is_some()
    }

    pub fn is_match<R: Record + ?Sized>(&self, r: &R) -> bool {
        self.filter.as_ref().is_none_or(|f| f.is_match(r))
    }

    /// The byte ranges in `text` that the filter matches, for highlighting.
    /// Pass the same text (or cell) that the [`Record`] gave the filter.
    pub fn highlights(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        self.filter.as_ref().map(|f| f.highlights(text)).unwrap_or_default()
    }

    /// The byte ranges of `name:value` matches in `text`, the drawn data of
    /// field `name`.
    pub fn field_highlights(&self, name: &str, text: &str) -> Vec<std::ops::Range<usize>> {
        self.filter
            .as_ref()
            .map(|f| f.field_highlights(name, text))
            .unwrap_or_default()
    }

    /// A box that starts with typing off, for a `\` search that opens on a key.
    pub fn closed(fields: &'static [&'static str]) -> Self {
        Self {
            typing: false,
            ..Self::new(fields)
        }
    }

    /// `/`: start typing again.
    pub fn start(&mut self) {
        self.typing = true;
    }

    pub fn stop(&mut self) {
        self.typing = false;
        self.completion = None;
    }

    /// Replaces the text in one step (the cursor goes to the end) and compiles it. An invalid `/regex/` sets
    /// [`error`](Self::error) and leaves the last valid filter, as typing does.
    pub fn set_text(&mut self, text: &str) {
        self.editor.set(text);
        self.completion = None;
        self.compile();
    }

    /// `Esc` in a list: clear the text. Returns false when it was empty.
    pub fn clear(&mut self) -> bool {
        self.completion = None;
        if self.editor.is_empty() {
            return false;
        }
        self.editor.clear();
        self.compile();
        true
    }

    /// `Ctrl-L`: clear the text and start typing, from any mode.
    pub fn reset(&mut self) {
        self.clear();
        self.start();
    }

    /// Handles a key while typing. `Esc` stops typing and keeps the text;
    /// `Esc` again (in the list) clears it. `Enter` returns
    /// [`Outcome::Ignored`]: a list opens the selected row, a pager calls
    /// [`stop`](Self::stop) (`KEYS.md`).
    pub fn key(&mut self, k: &KeyEvent) -> Outcome {
        match k.code {
            KeyCode::Enter => Outcome::Ignored,
            KeyCode::Esc => {
                self.stop();
                Outcome::Kept
            }
            _ if keys::is_reset(k) => {
                self.reset();
                Outcome::Changed
            }
            _ => match self.editor.key(k) {
                Edit::Changed => {
                    self.compile();
                    Outcome::Changed
                }
                Edit::Moved => Outcome::Kept,
                Edit::Ignored => Outcome::Ignored,
            },
        }
    }

    /// Candidates for the word at the cursor: field names, the values of a
    /// typed `name:` (from `values`), and `AND` `OR` `NOT`. See
    /// [`field_candidates`].
    pub fn complete(&self, values: &dyn Fn(&str) -> Vec<String>) -> Option<Completion> {
        let chars: Vec<char> = self.editor.text().chars().collect();
        field_candidates(&chars, self.editor.cursor(), self.fields, values)
    }

    /// The open completion popup. It is open only while typing.
    pub fn completion(&self) -> Option<&Completion> {
        self.completion.as_ref().filter(|_| self.typing)
    }

    /// Close the popup and keep the text (a mouse click, a new screen).
    pub fn close_completion(&mut self) {
        self.completion = None;
    }

    /// The popup keys while it is open (`KEYS.md`, "Completion"), and
    /// `Ctrl-Space`, which opens it. `None` when the key is not a popup key:
    /// pass it on to [`key_with`](Self::key_with) or handle it.
    ///
    /// `Enter` on an item that equals the typed word closes the popup and
    /// returns `None`, so `Enter` opens the selected row. Accepting a field
    /// name shows its values; accepting a value or an operator adds a space
    /// and closes the popup. `up_is_next` is true when the popup is above the
    /// text (a status bar prompt).
    pub fn popup_key(
        &mut self,
        k: &KeyEvent,
        up_is_next: bool,
        values: &dyn Fn(&str) -> Vec<String>,
    ) -> Option<Outcome> {
        if !self.typing {
            return None;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if matches!(k.code, KeyCode::Char(' ') if ctrl) || k.code == KeyCode::Null {
            self.completion = self.complete(values);
            return Some(Outcome::Kept);
        }
        self.completion.as_ref()?;
        if k.code == KeyCode::Enter && self.accept_is_noop() {
            self.completion = None;
            return None;
        }
        match complete::key(self.completion.as_mut()?, k, up_is_next) {
            complete::Outcome::Moved => Some(Outcome::Kept),
            complete::Outcome::Close => {
                self.completion = None;
                Some(Outcome::Kept)
            }
            complete::Outcome::Accept => {
                self.accept_selected(values);
                Some(Outcome::Changed)
            }
            complete::Outcome::Ignored => None,
        }
    }

    /// [`key`](Self::key) with the completion popup: first the popup keys
    /// ([`popup_key`](Self::popup_key)), then the text keys. The popup opens
    /// after a typed `:` (the values of a field) or on `Ctrl-Space`. While it
    /// is open it follows the word; a space or a cursor move closes it.
    pub fn key_with(&mut self, k: &KeyEvent, up_is_next: bool, values: &dyn Fn(&str) -> Vec<String>) -> Outcome {
        if let Some(out) = self.popup_key(k, up_is_next, values) {
            return out;
        }
        let out = self.key(k);
        match out {
            Outcome::Changed => {
                let colon = k.code == KeyCode::Char(':') && !k.modifiers.intersects(KeyModifiers::CONTROL);
                if self.completion.is_some() || colon {
                    let cur = self.editor.cursor();
                    let word_ended =
                        cur == 0 || self.editor.text().chars().nth(cur - 1).is_some_and(char::is_whitespace);
                    self.completion = if word_ended { None } else { self.complete(values) };
                }
            }
            Outcome::Kept => self.completion = None,
            Outcome::Ignored => {}
        }
        out
    }

    /// The selected item would not change the text.
    fn accept_is_noop(&self) -> bool {
        let Some(c) = &self.completion else {
            return false;
        };
        let typed: String = self.editor.text().chars().skip(c.start).take(c.end - c.start).collect();
        c.items.get(c.selected).is_some_and(|item| item.text == typed)
    }

    /// Put the selected item in the text. A field name (`status:`) shows its
    /// values next; anything else gets a space for the next term.
    fn accept_selected(&mut self, values: &dyn Fn(&str) -> Vec<String>) {
        let Some(mut c) = self.completion.take() else {
            return;
        };
        let Some(item) = c.items.get_mut(c.selected) else {
            return;
        };
        let field = item.text.ends_with(':');
        if !field && self.editor.text().chars().nth(c.end).is_none_or(|n| !n.is_whitespace()) {
            item.text.push(' ');
        }
        complete::accept(&mut self.editor, &c);
        self.compile();
        if field {
            self.completion = self.complete(values);
        }
    }

    fn compile(&mut self) {
        match Filter::new(&self.editor.text(), self.fields, true) {
            Ok(f) => {
                self.filter = f;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
}

/// The operators the popup offers.
const OPERATORS: [&str; 3] = ["AND", "OR", "NOT"];

/// The word that ends at the cursor: back to a space or `(`. A leading `-` or
/// `!` is not part of it. Returns its start and the word.
fn token(chars: &[char], cursor: usize) -> (usize, String) {
    let cursor = cursor.min(chars.len());
    let mut start = cursor;
    while start > 0 && !chars[start - 1].is_whitespace() && chars[start - 1] != '(' {
        start -= 1;
    }
    if start < cursor && (chars[start] == '-' || chars[start] == '!') {
        start += 1;
    }
    (start, chars[start..cursor].iter().collect())
}

/// `value` as one query term: quoted when it is not a plain word, so that a
/// value with a space or a query character stays one literal value.
fn quote(value: &str) -> String {
    if value.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')) {
        value.to_string()
    } else {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Completion for the filter query word that ends at `cursor`
/// (`KEYS.md`, "Completion"):
///
/// - after `name:` (a name in `fields`): the values that `values(name)` gives,
///   ranked by [`rank`]. The popup shows the value; accepting puts `name:value`
///   (`name:"a b"` for a value that is not one plain word);
/// - else the field names that start with the word, as `name:`, then `AND`
///   `OR` `NOT` when the word is not empty.
///
/// `None` when there are no candidates, and for empty text. A tool can add its
/// own candidates to the result.
///
/// ```
/// use bs_tui_common::filter::field_candidates;
///
/// let chars: Vec<char> = "-st".chars().collect();
/// let c = field_candidates(&chars, 3, &["status", "state"], &|_| Vec::new()).unwrap();
/// assert_eq!((c.start, c.items[0].text.as_str()), (1, "status:"));
///
/// let chars: Vec<char> = "status:fa".chars().collect();
/// let values = |f: &str| if f == "status" { vec!["failure".into()] } else { vec![] };
/// let c = field_candidates(&chars, 9, &["status"], &values).unwrap();
/// assert_eq!((c.items[0].text.as_str(), c.items[0].label.as_str()), ("status:failure", "failure"));
/// ```
pub fn field_candidates(
    chars: &[char],
    cursor: usize,
    fields: &[&str],
    values: &dyn Fn(&str) -> Vec<String>,
) -> Option<Completion> {
    if chars.is_empty() {
        return None;
    }
    let (start, word) = token(chars, cursor);
    let items: Vec<Candidate> = match word.split_once(':') {
        Some((field, value)) if fields.contains(&field) => rank(value.trim_start_matches('"'), values(field))
            .into_iter()
            // The popup shows only the value. The field name is already typed.
            .map(|v| Candidate {
                text: format!("{field}:{}", quote(&v)),
                label: v,
                kind: "",
                hl: Vec::new(),
            })
            .collect(),
        Some(_) => Vec::new(),
        None => {
            // Field names: prefix matches only. An exact match stays, so Tab or
            // Enter can accept it.
            let lower = word.to_lowercase();
            let mut items: Vec<Candidate> = fields
                .iter()
                .filter(|f| f.starts_with(&lower))
                .map(|f| Candidate::new(format!("{f}:"), "field"))
                .collect();
            if !word.is_empty() {
                let upper = word.to_uppercase();
                let ops = OPERATORS.iter().filter(|op| op.starts_with(&upper));
                items.extend(ops.map(|op| Candidate::new(op.to_string(), "operator")));
            }
            items
        }
    };
    let items: Vec<Candidate> = items.into_iter().take(MAX_ITEMS).collect();
    (!items.is_empty()).then_some(Completion {
        start,
        end: cursor.min(chars.len()),
        items,
        selected: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    #[test]
    fn typing_then_esc_keeps_then_clears() {
        let mut f = FilterBox::new(&[]);
        assert!(f.typing());
        assert_eq!(f.key(&key(KeyCode::Char('a'))), Outcome::Changed);
        assert!(f.active() && f.is_match("cat") && !f.is_match("dog"));
        assert_eq!(f.key(&key(KeyCode::Esc)), Outcome::Kept);
        assert!(!f.typing() && f.active());
        assert!(f.clear());
        assert!(!f.active() && !f.clear());
        assert_eq!(f.key(&key(KeyCode::Down)), Outcome::Ignored);
        f.start();
        assert_eq!(f.key(&key(KeyCode::Enter)), Outcome::Ignored);
        assert!(f.typing());
    }

    #[test]
    fn set_text_replaces_the_text_and_compiles_it_at_once() {
        let mut f = FilterBox::new(&[]);
        f.set_text("/c.t/ -dog");
        assert_eq!(f.text(), "/c.t/ -dog");
        assert!(f.active() && f.is_match("cat") && !f.is_match("a dog cat"));
        f.set_text("/(/");
        assert!(f.error().is_some());
        f.set_text("bird");
        assert!(f.error().is_none() && f.is_match("a bird"));
    }

    #[test]
    fn ctrl_l_clears_and_keeps_typing() {
        let mut f = FilterBox::new(&[]);
        f.key(&key(KeyCode::Char('a')));
        f.stop();
        f.reset();
        assert!(f.typing() && !f.active() && f.text().is_empty());
        f.key(&key(KeyCode::Char('b')));
        let ctrl_l = KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL);
        assert_eq!(f.key(&ctrl_l), Outcome::Changed);
        assert!(f.typing() && !f.active() && f.text().is_empty());
        let mut s = FilterBox::closed(&[]);
        s.start();
        s.key(&key(KeyCode::Char('x')));
        assert_eq!(s.key_with(&ctrl_l, true, &|_| Vec::new()), Outcome::Changed);
        assert!(s.text().is_empty() && s.completion().is_none());
    }

    fn texts(input: &str) -> (usize, Vec<String>) {
        let chars: Vec<char> = input.chars().collect();
        let values = |f: &str| match f {
            "status" => vec!["success".into(), "failure".into(), "cancelled".into()],
            _ => Vec::new(),
        };
        field_candidates(&chars, chars.len(), &["status", "state", "branch"], &values)
            .map(|c| (c.start, c.items.into_iter().map(|i| i.text).collect()))
            .unwrap_or_default()
    }

    #[test]
    fn field_names_values_and_operators() {
        assert_eq!(texts("st"), (0, vec!["status:".into(), "state:".into()]));
        assert_eq!(texts("foo b").1, ["branch:"]);
        assert_eq!(texts("foo ").1, ["status:", "state:", "branch:"]);
        assert_eq!(texts("o").1, ["OR"]);
        assert_eq!(texts("n").1, ["NOT"]);
        assert_eq!(texts("status:c").1, ["status:cancelled", "status:success"]);
        assert_eq!(texts("status:").1.len(), 3);
        assert_eq!(texts("status:\"fa").1, ["status:failure"]);
        // A field name the tool does not have gets nothing.
        assert_eq!(texts("level:x"), (0, vec![]));
        assert_eq!(texts(""), (0, vec![]));
    }

    #[test]
    fn negation_and_parens_are_not_part_of_the_word() {
        assert_eq!(texts("-st").0, 1);
        assert_eq!(texts("!br"), (1, vec!["branch:".into()]));
        assert_eq!(texts("(st").0, 1);
        assert_eq!(texts("a OR (-status:f"), (7, vec!["status:failure".into()]));
    }

    fn values(f: &str) -> Vec<String> {
        match f {
            "status" => vec!["success".into(), "failure".into()],
            "title" => vec!["deploy alpha".into()],
            _ => Vec::new(),
        }
    }

    fn typed(f: &mut FilterBox, s: &str) {
        for c in s.chars() {
            f.key_with(&key(KeyCode::Char(c)), true, &values);
        }
    }

    #[test]
    fn box_complete_finds_the_word() {
        let mut f = FilterBox::new(&["status"]);
        typed(&mut f, "x st");
        let c = f.complete(&values).unwrap();
        assert_eq!((c.start, c.end), (2, 4));
    }

    #[test]
    fn popup_opens_on_colon_and_ctrl_space_only() {
        let mut f = FilterBox::new(&["status", "title"]);
        // Plain words do not open it, so Enter and the arrows stay with the list.
        typed(&mut f, "st");
        assert!(f.completion().is_none());
        // Ctrl-Space opens it; Tab accepts the field and shows its values.
        let ctrl_space = KeyEvent::new(KeyCode::Char(' '), KeyModifiers::CONTROL);
        assert_eq!(f.key_with(&ctrl_space, true, &values), Outcome::Kept);
        assert_eq!(f.completion().unwrap().items[0].text, "status:");
        assert_eq!(f.key_with(&key(KeyCode::Tab), true, &values), Outcome::Changed);
        assert_eq!(f.text(), "status:");
        assert_eq!(f.completion().unwrap().items.len(), 2);
        // The popup follows the word; Tab on a value adds a space and closes it.
        typed(&mut f, "f");
        assert_eq!(f.completion().unwrap().items[0].text, "status:failure");
        f.key_with(&key(KeyCode::Tab), true, &values);
        assert_eq!(f.text(), "status:failure ");
        assert!(f.completion().is_none());
        // A typed `:` after a field name opens the values; a quoted value for a space.
        typed(&mut f, "title:");
        assert_eq!(f.completion().unwrap().items[0].text, "title:\"deploy alpha\"");
        // A space closes it.
        typed(&mut f, " ");
        assert!(f.completion().is_none());
    }

    #[test]
    fn enter_on_the_typed_item_falls_through() {
        let mut f = FilterBox::new(&["status"]);
        typed(&mut f, "status:");
        typed(&mut f, "success");
        assert!(f.completion().is_some());
        // The item equals the word: Enter closes the popup and is not used.
        assert_eq!(f.popup_key(&key(KeyCode::Enter), true, &values), None);
        assert!(f.completion().is_none());
        assert_eq!(f.key_with(&key(KeyCode::Enter), true, &values), Outcome::Ignored);
        // Shift-Up is not a popup key; it does not close the popup.
        f.key_with(&KeyEvent::new(KeyCode::Char(' '), KeyModifiers::CONTROL), true, &values);
        let shift_up = KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT);
        assert_eq!(f.key_with(&shift_up, true, &values), Outcome::Ignored);
        assert!(f.completion().is_some());
        // Esc closes the popup first, then stops typing.
        assert_eq!(f.key_with(&key(KeyCode::Esc), true, &values), Outcome::Kept);
        assert!(f.typing() && f.completion().is_none());
    }
}
