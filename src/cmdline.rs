//! The `:` command line (spec: `KEYS.md`, "Command line"; `LOOK.md`).
//!
//! A tool keeps one [`CommandLine`] with its commands: [`SHARED`] and its own
//! specs, merged by [`with_shared`]. [`opens`] says when `:` opens it.
//! [`CommandLine::key`] edits the line, drives the completion popup and
//! returns [`Outcome::Run`] with the command to run. [`parse_shared`] handles
//! the commands every tool has. [`crate::frame::command_bar`] draws the line
//! on the status bar row, and [`crate::complete::Popup`] draws the popup above
//! it.
//!
//! ```
//! use bs_tui_common::cmdline::{self, CommandLine, Outcome, Shared, Spec};
//! use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
//!
//! const OWN: &[Spec] = &[Spec { name: "sort", args: &["name", "time"], help: "sort order" }];
//! let mut cmd = CommandLine::new(cmdline::with_shared(OWN));
//! let press = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
//!
//! // In the list (typing off), `:` opens the line.
//! assert!(cmdline::opens(&press(KeyCode::Char(':')), false, false));
//! cmd.open();
//! for c in "th".chars() {
//!     cmd.key(&press(KeyCode::Char(c)));
//! }
//! // The popup offers `theme`; Tab puts it in the line, then its arguments show.
//! assert_eq!(cmd.completion().unwrap().items[0].text, "theme");
//! cmd.key(&press(KeyCode::Tab));
//! cmd.key(&press(KeyCode::Char('l')));
//! // Enter accepts `light` and runs the line.
//! let Outcome::Run(line) = cmd.key(&press(KeyCode::Enter)) else { panic!() };
//! assert_eq!(line, "theme light");
//! match cmdline::parse_shared(&line) {
//!     Some(Ok(Shared::Theme(_bg))) => { /* theme::switch(bg) and redraw */ }
//!     Some(Ok(_)) => {}
//!     Some(Err(_e)) => { /* show an error notice */ }
//!     None => { /* the tool's own command: `sort ...` */ }
//! }
//! assert!(!cmd.is_open());
//! ```

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::complete::{self, Candidate, Completion};
use crate::input::{Edit, LineEditor};
use crate::theme::Background;

/// One command: its name, the fixed arguments the popup offers, and a short
/// help text the popup shows next to the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub name: &'static str,
    pub args: &'static [&'static str],
    pub help: &'static str,
}

/// The commands every tool has (`KEYS.md`).
pub const SHARED: &[Spec] = &[
    Spec {
        name: "theme",
        args: &["dark", "light"],
        help: "color theme",
    },
    Spec {
        name: "help",
        args: &[],
        help: "show the keys",
    },
    Spec {
        name: "quit",
        args: &[],
        help: "quit (also :q)",
    },
];

/// The tool's own commands, then [`SHARED`].
pub fn with_shared(own: &[Spec]) -> Vec<Spec> {
    own.iter().chain(SHARED).copied().collect()
}

/// A shared command, from [`parse_shared`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    Quit,
    Help,
    Theme(Background),
}

/// The shared command in `line`, or `None` when the line holds another
/// command. Under `NO_COLOR`, `:theme` is an error. Pass the line from [`Outcome::Run`]: its first word is a full
/// command name.
pub fn parse_shared(line: &str) -> Option<Result<Shared, String>> {
    let mut words = line.split_whitespace();
    let name = words.next()?;
    let spec = SHARED.iter().find(|s| s.name == name)?;
    let arg = words.next();
    Some(match spec.name {
        "quit" => Ok(Shared::Quit),
        "help" => Ok(Shared::Help),
        _ if crate::theme::no_color() => Err("colors are off (NO_COLOR)".to_string()),
        _ => match arg {
            Some("dark") => Ok(Shared::Theme(Background::Dark)),
            Some("light") => Ok(Shared::Theme(Background::Light)),
            _ => Err(usage(spec)),
        },
    })
}

/// `usage: :name a|b`, the error for a bad argument.
pub fn usage(spec: &Spec) -> String {
    format!("usage: :{} {}", spec.name, spec.args.join("|"))
}

/// The command with this name, or the only command that starts with it.
/// `q` is `quit`.
pub fn find<'a>(specs: &'a [Spec], name: &str) -> Result<&'a Spec, String> {
    let name = if name == "q" { "quit" } else { name };
    if let Some(spec) = specs.iter().find(|c| c.name == name) {
        return Ok(spec);
    }
    let matches: Vec<_> = specs.iter().filter(|c| c.name.starts_with(name)).collect();
    match matches.as_slice() {
        [spec] => Ok(spec),
        [] => Err(format!("unknown command :{name}")),
        _ => Err(format!(
            ":{name} is ambiguous: {}",
            matches.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// Candidates for the word that ends at `cursor`: command names for the first
/// word, then the arguments of that command. `args(name)` can give a
/// command's own list (for arguments that are not fixed); with `None` the
/// spec's `args` are used. An exact match stays in the list, so `Tab` or
/// `Enter` can accept it.
pub fn complete(
    chars: &[char],
    cursor: usize,
    specs: &[Spec],
    args: &dyn Fn(&str) -> Option<Vec<Candidate>>,
) -> Option<Completion> {
    let cursor = cursor.min(chars.len());
    let before: String = chars[..cursor].iter().collect();
    // Char positions, not bytes: a space can be more than one byte (U+00A0).
    let start = chars[..cursor]
        .iter()
        .rposition(|c| c.is_whitespace())
        .map_or(0, |i| i + 1);
    let word: String = chars[start..cursor].iter().collect();
    let items: Vec<Candidate> = if start == 0 {
        specs
            .iter()
            .filter(|c| c.name.starts_with(&word))
            .map(|c| Candidate::new(c.name.to_string(), c.help))
            .collect()
    } else {
        let name = before.split_whitespace().next().unwrap_or_default();
        let spec = find(specs, name).ok()?;
        match args(spec.name) {
            Some(list) => list.into_iter().filter(|c| c.text.starts_with(&word)).collect(),
            None => spec
                .args
                .iter()
                .filter(|a| a.starts_with(&word))
                .map(|a| Candidate::new(a.to_string(), ""))
                .collect(),
        }
    };
    let items: Vec<Candidate> = items.into_iter().take(complete::MAX_ITEMS).collect();
    (!items.is_empty()).then_some(Completion {
        start,
        end: cursor,
        items,
        selected: 0,
    })
}

/// `:` opens the command line when typing is off, or when the filter text is
/// empty (`KEYS.md`).
pub fn opens(k: &KeyEvent, typing: bool, filter_empty: bool) -> bool {
    k.code == KeyCode::Char(':')
        && !k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        && (!typing || filter_empty)
}

/// What a key did in an open [`CommandLine`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// `Enter`: run this command. The line is closed. Its first word is a full
    /// command name from the specs (`so` became `sort`).
    Run(String),
    /// `Enter` on an unknown or ambiguous command. The line is closed. Show
    /// the text as an error notice.
    Error(String),
    /// The line closed (`Esc`, `Backspace` in an empty line, `Enter` in an
    /// empty line).
    Closed,
    /// The text changed.
    Changed,
    /// The cursor or the popup selection moved, or the popup closed.
    Moved,
    /// Not a command line key (`F1`, `Ctrl-C`). The caller handles it.
    Ignored,
}

/// The `:` line, its completion popup and the text `Esc` keeps.
#[derive(Clone, Debug, Default)]
pub struct CommandLine {
    specs: Vec<Spec>,
    /// Lists for arguments that are not fixed, by command name.
    args: Vec<(String, Vec<Candidate>)>,
    editor: Option<LineEditor>,
    completion: Option<Completion>,
    kept: String,
}

impl CommandLine {
    /// A closed command line with these commands (see [`with_shared`]).
    pub fn new(specs: Vec<Spec>) -> Self {
        Self {
            specs,
            ..Self::default()
        }
    }

    pub fn specs(&self) -> &[Spec] {
        &self.specs
    }

    /// The popup list for the arguments of command `name`, in place of its
    /// spec's `args`. `text` goes in the line; `label` shows in the popup.
    pub fn set_args(&mut self, name: &str, items: Vec<Candidate>) {
        self.args.retain(|(n, _)| n != name);
        self.args.push((name.to_string(), items));
    }

    pub fn is_open(&self) -> bool {
        self.editor.is_some()
    }

    /// The line while it is open.
    pub fn editor(&self) -> Option<&LineEditor> {
        self.editor.as_ref()
    }

    /// The open popup. Draw it above the status bar (`above = true`).
    pub fn completion(&self) -> Option<&Completion> {
        self.completion.as_ref()
    }

    /// `:`: open the line with the text `Esc` kept, and the popup for it.
    pub fn open(&mut self) {
        self.editor = Some(LineEditor::new(&std::mem::take(&mut self.kept)));
        self.refresh();
    }

    /// Close the line and forget its text.
    pub fn close(&mut self) {
        self.editor = None;
        self.completion = None;
        self.kept.clear();
    }

    /// Handle a key while the line is open. The popup is above the text, so
    /// `↑` is its next item.
    pub fn key(&mut self, k: &KeyEvent) -> Outcome {
        let Some(editor) = self.editor.as_ref() else {
            return Outcome::Ignored;
        };
        // Enter in an empty line closes it, also with the popup open.
        if k.code == KeyCode::Enter && editor.text().trim().is_empty() {
            self.close();
            return Outcome::Closed;
        }
        if let Some(c) = self.completion.as_mut() {
            match complete::key(c, k, true) {
                complete::Outcome::Moved => return Outcome::Moved,
                complete::Outcome::Close => {
                    self.completion = None;
                    return Outcome::Moved;
                }
                complete::Outcome::Accept => return self.accept(k.code == KeyCode::Enter),
                complete::Outcome::Ignored => {}
            }
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Esc => {
                self.kept = editor.text();
                self.editor = None;
                self.completion = None;
                Outcome::Closed
            }
            KeyCode::Enter => self.run(),
            KeyCode::Backspace if editor.is_empty() => {
                self.close();
                Outcome::Closed
            }
            // Ctrl-Space opens the popup again.
            KeyCode::Char(' ') | KeyCode::Null if ctrl || k.code == KeyCode::Null => {
                self.refresh();
                Outcome::Moved
            }
            _ => {
                let edit = self.editor.as_mut().map_or(Edit::Ignored, |e| e.key(k));
                match edit {
                    Edit::Changed => {
                        self.refresh();
                        Outcome::Changed
                    }
                    Edit::Moved => {
                        self.refresh();
                        Outcome::Moved
                    }
                    Edit::Ignored => Outcome::Ignored,
                }
            }
        }
    }

    /// `Tab` or `Enter` in the popup. A command name gets a space and its
    /// arguments show. `Enter` on an argument accepts it and runs the line;
    /// `Enter` on a typed name of a command with no fixed arguments runs it.
    fn accept(&mut self, enter: bool) -> Outcome {
        let (Some(editor), Some(c)) = (self.editor.as_mut(), self.completion.take()) else {
            return Outcome::Ignored;
        };
        let item = &c.items[c.selected.min(c.items.len() - 1)];
        let is_name = c.start == 0;
        if enter {
            if !is_name {
                complete::accept(editor, &c);
                return self.run();
            }
            let typed: String = editor.text().chars().skip(c.start).take(c.end - c.start).collect();
            if find(&self.specs, &typed).is_ok_and(|s| s.args.is_empty()) {
                return self.run();
            }
        }
        let text = if is_name {
            format!("{} ", item.text)
        } else {
            item.text.clone()
        };
        editor.replace_range(c.start, c.end, &text);
        self.refresh();
        Outcome::Changed
    }

    fn run(&mut self) -> Outcome {
        let line = self.editor.as_ref().map(LineEditor::text).unwrap_or_default();
        self.close();
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else {
            return Outcome::Closed;
        };
        match find(&self.specs, name) {
            Ok(spec) => Outcome::Run(std::iter::once(spec.name).chain(words).collect::<Vec<_>>().join(" ")),
            Err(e) => Outcome::Error(e),
        }
    }

    /// Find the popup items for the word at the cursor.
    fn refresh(&mut self) {
        self.completion = self.editor.as_ref().and_then(|e| {
            let chars: Vec<char> = e.text().chars().collect();
            let args = |name: &str| self.args.iter().find(|(n, _)| n == name).map(|(_, l)| l.clone());
            complete(&chars, e.cursor(), &self.specs, &args)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &[Spec] = &[
        Spec {
            name: "sort",
            args: &["relevance", "path", "modified"],
            help: "sort order",
        },
        Spec {
            name: "set",
            args: &["wrap", "nowrap"],
            help: "options",
        },
        Spec {
            name: "open",
            args: &[],
            help: "open",
        },
    ];

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn typed(cmd: &mut CommandLine, s: &str) {
        for c in s.chars() {
            cmd.key(&press(KeyCode::Char(c)));
        }
    }

    fn texts(input: &str) -> Vec<String> {
        let specs = with_shared(OWN);
        let chars: Vec<char> = input.chars().collect();
        let open = |name: &str| (name == "open").then(|| vec![Candidate::new("code".into(), "")]);
        complete(&chars, chars.len(), &specs, &open)
            .map(|c| c.items.into_iter().map(|i| i.text).collect())
            .unwrap_or_default()
    }

    #[test]
    fn find_prefixes_and_errors() {
        let specs = with_shared(OWN);
        assert_eq!(find(&specs, "q").unwrap().name, "quit");
        assert_eq!(find(&specs, "so").unwrap().name, "sort");
        assert_eq!(find(&specs, "set").unwrap().name, "set");
        assert_eq!(find(&specs, "s").unwrap_err(), ":s is ambiguous: sort, set");
        assert_eq!(find(&specs, "xyz").unwrap_err(), "unknown command :xyz");
    }

    #[test]
    fn completion() {
        assert_eq!(texts("so"), ["sort"]);
        assert_eq!(texts("s"), ["sort", "set"]);
        assert_eq!(texts("set"), ["set"]);
        assert_eq!(texts("so m"), ["modified"]);
        assert_eq!(texts("theme "), ["dark", "light"]);
        assert_eq!(texts("open "), ["code"]);
        assert_eq!(texts("").len(), OWN.len() + SHARED.len());
        assert!(texts("xyz ").is_empty());
    }

    #[test]
    fn shared_commands() {
        assert_eq!(parse_shared("quit"), Some(Ok(Shared::Quit)));
        assert_eq!(parse_shared("help"), Some(Ok(Shared::Help)));
        assert_eq!(parse_shared("theme light"), Some(Ok(Shared::Theme(Background::Light))));
        assert_eq!(parse_shared("theme"), Some(Err("usage: :theme dark|light".to_string())));
        assert_eq!(parse_shared("sort path"), None);
        assert_eq!(parse_shared(""), None);
    }

    #[test]
    fn opens_rule() {
        let colon = press(KeyCode::Char(':'));
        assert!(opens(&colon, false, false));
        assert!(opens(&colon, true, true));
        assert!(!opens(&colon, true, false));
        assert!(!opens(&press(KeyCode::Char('/')), false, true));
    }

    #[test]
    fn enter_runs_with_full_name() {
        let mut cmd = CommandLine::new(with_shared(OWN));
        cmd.open();
        typed(&mut cmd, "q");
        assert_eq!(cmd.key(&press(KeyCode::Enter)), Outcome::Run("quit".into()));
        assert!(!cmd.is_open());

        cmd.open();
        typed(&mut cmd, "xyz");
        assert_eq!(
            cmd.key(&press(KeyCode::Enter)),
            Outcome::Error("unknown command :xyz".into())
        );

        // Enter on a command name with arguments completes it.
        cmd.open();
        typed(&mut cmd, "th");
        assert_eq!(cmd.key(&press(KeyCode::Enter)), Outcome::Changed);
        assert_eq!(cmd.editor().unwrap().text(), "theme ");
        assert_eq!(cmd.completion().unwrap().items.len(), 2);
        // Up is the next item: the popup is above the line.
        cmd.key(&press(KeyCode::Up));
        assert_eq!(cmd.key(&press(KeyCode::Enter)), Outcome::Run("theme light".into()));

        // A typed argument with no popup runs as is; a prefix name is expanded.
        cmd.open();
        typed(&mut cmd, "so foo");
        assert!(cmd.completion().is_none());
        assert_eq!(cmd.key(&press(KeyCode::Enter)), Outcome::Run("sort foo".into()));

        // Enter in an empty line closes it, also with the popup open.
        cmd.open();
        assert!(cmd.completion().is_some());
        assert_eq!(cmd.key(&press(KeyCode::Enter)), Outcome::Closed);
        assert!(!cmd.is_open());
    }

    #[test]
    fn multi_byte_space_does_not_panic() {
        // U+00A0 (Option-Space on macOS) is whitespace of two bytes.
        assert_eq!(texts("theme\u{a0}"), ["dark", "light"]);
        assert_eq!(texts("theme\u{a0}l"), ["light"]);
        let mut cmd = CommandLine::new(with_shared(OWN));
        cmd.open();
        typed(&mut cmd, "theme\u{a0}");
        assert!(cmd.completion().is_some());
    }

    #[test]
    fn esc_keeps_text_and_backspace_closes() {
        let mut cmd = CommandLine::new(with_shared(OWN));
        cmd.open();
        typed(&mut cmd, "sort pa");
        // The first Esc closes the popup, the second the line.
        assert_eq!(cmd.key(&press(KeyCode::Esc)), Outcome::Moved);
        assert_eq!(cmd.key(&press(KeyCode::Esc)), Outcome::Closed);
        assert!(!cmd.is_open());
        cmd.open();
        assert_eq!(cmd.editor().unwrap().text(), "sort pa");
        assert_eq!(cmd.completion().unwrap().items[0].text, "path");

        cmd.close();
        cmd.open();
        assert_eq!(cmd.key(&press(KeyCode::Backspace)), Outcome::Closed);
        assert!(!cmd.is_open());
        assert_eq!(cmd.key(&press(KeyCode::F(1))), Outcome::Ignored);
    }

    #[test]
    fn tool_argument_lists() {
        let mut cmd = CommandLine::new(with_shared(OWN));
        let mut item = Candidate::new("copy".into(), "");
        item.label = "Copy hit".into();
        cmd.set_args("open", vec![item]);
        cmd.open();
        typed(&mut cmd, "op c");
        assert_eq!(cmd.completion().unwrap().items[0].label, "Copy hit");
        assert_eq!(cmd.key(&press(KeyCode::Enter)), Outcome::Run("open copy".into()));
    }
}
