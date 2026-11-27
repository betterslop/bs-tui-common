//! The frame of every screen: title bar, status bar, panes and popups
//! (spec: `LOOK.md`, "Frame").

use ratatui::layout::{Constraint, Flex, Layout, Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};

use unicode_width::UnicodeWidthStr;

use crate::cmdline::CommandLine;
use crate::complete::Popup;
use crate::filter::FilterBox;
use crate::input::LineEditor;
use crate::notice::Notice;
use crate::theme::palette;

/// The title bar: the tool name in `badge`, then the context parts separated
/// by ` · `, all on `bar`.
pub fn title_bar<'a>(name: &str, parts: impl IntoIterator<Item = Span<'a>>) -> Line<'a> {
    let pal = palette();
    let mut spans = vec![Span::styled(format!(" {name} "), pal.badge)];
    for (i, part) in parts.into_iter().enumerate() {
        spans.push(Span::raw(if i == 0 { " " } else { " · " }));
        spans.push(part);
    }
    Line::from(spans).style(pal.bar)
}

/// The filter or search text box shown in the status bar.
pub struct Prompt<'a> {
    /// `'/'` for a filter, `'\\'` for a search.
    pub sigil: char,
    pub editor: &'a LineEditor,
    pub typing: bool,
    /// An invalid `/regex/`.
    pub error: Option<&'a str>,
}

/// The status bar: the notice, then the prompts (the filter first, then the
/// search), then the tool's own state parts (a spinner, counts, flags), then
/// the hints, separated by ` · `, on `bar`. Each state part is a group of
/// styled spans. Pass a prompt only while it is typing or while its text is
/// not empty.
pub fn status_bar_with<'a>(
    notice: Option<&Notice>,
    prompts: &[Prompt<'_>],
    state: Vec<Vec<Span<'a>>>,
    hints: &[&str],
) -> Line<'a> {
    let pal = palette();
    let mut parts: Vec<Vec<Span<'a>>> = Vec::new();
    if let Some(n) = notice {
        parts.push(vec![Span::styled(short_notice(&n.text), n.style())]);
    }
    for p in prompts {
        let mut s = vec![Span::styled(p.sigil.to_string(), pal.accent.bold())];
        if p.typing {
            s.extend(p.editor.spans_with_block());
        } else {
            s.push(Span::raw(p.editor.text()));
        }
        if let Some(e) = p.error {
            s.push(Span::raw("  "));
            s.push(Span::styled(e.to_string(), pal.error));
        }
        parts.push(s);
    }
    parts.extend(state.into_iter().filter(|p| !p.is_empty()));
    for h in hints {
        parts.push(vec![Span::styled(h.to_string(), pal.dim)]);
    }
    let mut spans = vec![Span::raw(" ")];
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", pal.dim));
        }
        spans.extend(part);
    }
    Line::from(spans).style(pal.bar)
}

/// [`status_bar_with`] for a bar `width` columns wide. The help hint (`? help`,
/// or `F1 help` while typing) always shows whole: hints that do not fit are
/// dropped from the front, then the tool's state parts from the end
/// (`LOOK.md`).
pub fn status_bar_fit<'a>(
    width: u16,
    notice: Option<&Notice>,
    prompts: &[Prompt<'_>],
    state: Vec<Vec<Span<'a>>>,
    hints: &[&str],
    help: &str,
) -> Line<'a> {
    for skip in 0..hints.len() {
        let all: Vec<&str> = hints[skip..].iter().copied().chain([help]).collect();
        let line = status_bar_with(notice, prompts, state.clone(), &all);
        if line.width() <= width as usize {
            return line;
        }
    }
    // Still too wide with the help hint only: drop state parts from the end.
    let mut state = state;
    loop {
        let line = status_bar_with(notice, prompts, state.clone(), &[help]);
        if line.width() <= width as usize || state.is_empty() {
            return line;
        }
        state.pop();
    }
}

/// The status bar while the `:` command line is open: ` :text█` on `bar`
/// (`LOOK.md`). Also returns the column, from the left of the bar, of the
/// word the popup completes: anchor the popup there, above the bar.
///
/// ```
/// use bs_tui_common::cmdline::{self, CommandLine};
/// use bs_tui_common::complete::Popup;
/// use bs_tui_common::frame::command_bar;
/// use ratatui::layout::{Position, Rect};
///
/// fn draw(f: &mut ratatui::Frame, footer: Rect, cmd: &CommandLine) {
///     let (line, col) = command_bar(cmd);
///     f.render_widget(line, footer);
///     if let Some(c) = cmd.completion() {
///         let anchor = Position::new(footer.x + col, footer.y);
///         f.render_widget(Popup::new(c, anchor, true), f.area());
///     }
/// }
/// ```
pub fn command_bar(cmd: &CommandLine) -> (Line<'static>, u16) {
    let pal = palette();
    let mut spans = vec![Span::raw(" "), Span::styled(":", pal.accent.bold())];
    let mut col = 2;
    if let Some(e) = cmd.editor() {
        spans.extend(e.spans_with_block());
        let start = cmd.completion().map_or(e.cursor(), |c| c.start);
        let before: String = e.text().chars().take(start).collect();
        col += before.width() as u16;
    }
    (Line::from(spans).style(pal.bar), col)
}

/// The completion popup of the `/` filter, over the word it completes in the
/// status bar `bar`. The filter is the first prompt of the bar, after the
/// notice (see [`status_bar_with`]); pass the same notice. `None` while the filter
/// has no popup open. Render it on the whole screen area.
///
/// ```
/// use bs_tui_common::filter::FilterBox;
/// use bs_tui_common::frame;
/// use ratatui::layout::Rect;
///
/// fn draw(f: &mut ratatui::Frame, bar: Rect, filter: &FilterBox) {
///     // ... draw the status bar in `bar` with the filter as its first prompt.
///     if let Some(p) = frame::filter_popup(bar, None, filter) {
///         f.render_widget(p, f.area());
///     }
/// }
/// ```
pub fn filter_popup<'a>(bar: Rect, notice: Option<&Notice>, filter: &'a FilterBox) -> Option<Popup<'a>> {
    let c = filter.completion()?;
    // ` notice · /text`: the lead space, the notice and its separator, the sigil.
    let lead = notice.map_or(0, |n| short_notice(&n.text).width() + 3);
    let before: String = filter.text().chars().take(c.start).collect();
    let col = 1 + lead + 1 + before.width();
    let x = bar.x.saturating_add(col.min(u16::MAX as usize) as u16);
    Some(Popup::new(c, Position::new(x, bar.y), true))
}

/// Notices longer than this end in `…`, so that the prompt and the hints
/// still show (`LOOK.md`: a notice never hides the filter).
pub(crate) const NOTICE_MAX: usize = 60;

fn short_notice(text: &str) -> String {
    let text = text.lines().next().unwrap_or("");
    if text.chars().count() <= NOTICE_MAX {
        return text.to_string();
    }
    let mut s: String = text.chars().take(NOTICE_MAX - 1).collect();
    s.push('…');
    s
}

/// A pane title, padded: ` Runs `, or ` Runs 3/12 ` while a filter hides rows.
pub fn pane_title(name: &str, shown: usize, total: usize, filtered: bool) -> String {
    if filtered {
        format!(" {name} {shown}/{total} ")
    } else {
        format!(" {name} ")
    }
}

/// A pane: plain borders in `border`, with a padded title.
pub fn pane<'a>(title: impl Into<Line<'a>>) -> Block<'a> {
    Block::bordered().border_style(palette().border).title(title)
}

/// A popup block: rounded borders in `accent`, with a padded title.
pub fn popup<'a>(title: impl Into<Line<'a>>) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(palette().accent)
        .title(title)
}

/// A `width` × `height` rectangle in the center of `area`, clipped to it.
/// Render `Clear` on it before the popup.
pub fn center(area: Rect, width: u16, height: u16) -> Rect {
    let [row] = Layout::vertical([Constraint::Length(height.min(area.height))])
        .flex(Flex::Center)
        .areas(area);
    let [rect] = Layout::horizontal([Constraint::Length(width.min(area.width))])
        .flex(Flex::Center)
        .areas(row);
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(l: &Line) -> String {
        l.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn bars() {
        let t = title_bar("qf", [Span::raw("~/src"), Span::raw("main")]);
        assert_eq!(text(&t), " qf  ~/src · main");
        let e = LineEditor::new("err");
        let p = Prompt {
            sigil: '/',
            editor: &e,
            typing: true,
            error: None,
        };
        let s = status_bar_with(Some(&Notice::info("saved")), &[p], Vec::new(), &["? help"]);
        assert_eq!(text(&s), " saved · /err█ · ? help");
        assert_eq!(pane_title("Runs", 3, 12, true), " Runs 3/12 ");
        let s = status_bar_with(None, &[], vec![vec![Span::raw("12 hits")]], &["? help"]);
        assert_eq!(text(&s), " 12 hits · ? help");
        let s = status_bar_fit(30, None, &[], vec![], &["enter open", "/ filter", "q quit"], "? help");
        assert_eq!(text(&s), " / filter · q quit · ? help");
        let s = status_bar_fit(5, None, &[], vec![], &["enter open"], "? help");
        assert_eq!(text(&s), " ? help");
        let state = vec![vec![Span::raw("379 hits")], vec![Span::raw("30/53 files")]];
        let s = status_bar_fit(22, None, &[], state, &[], "F1 help");
        assert_eq!(text(&s), " 379 hits · F1 help");
        let long = Notice::error("x".repeat(100));
        let s = status_bar_with(Some(&long), &[], Vec::new(), &[]);
        assert_eq!(s.spans[1].content.chars().count(), NOTICE_MAX);
        assert_eq!(center(Rect::new(0, 0, 10, 10), 4, 2), Rect::new(3, 4, 4, 2));
    }

    #[test]
    fn command_bar_and_popup_anchor() {
        use crate::cmdline::{self, CommandLine};
        use crate::complete::Popup;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::layout::Position;

        let mut cmd = CommandLine::new(cmdline::with_shared(&[]));
        cmd.open();
        for c in "theme ".chars() {
            cmd.key(&KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        let (line, col) = command_bar(&cmd);
        assert_eq!(text(&line), " :theme █");
        assert_eq!(col, 8);

        let mut t = Terminal::new(TestBackend::new(20, 5)).unwrap();
        t.draw(|f| {
            let footer = Rect::new(0, 4, 20, 1);
            let (line, col) = command_bar(&cmd);
            f.render_widget(line, footer);
            let c = cmd.completion().unwrap();
            f.render_widget(Popup::new(c, Position::new(footer.x + col, footer.y), true), f.area());
        })
        .unwrap();
        let buf = t.backend().buffer();
        let row = |y: u16| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>();
        assert_eq!(row(0), "       ╭──────╮     ");
        assert_eq!(row(1), "       │ light│     ");
        assert_eq!(row(2), "       │▌dark │     ");
        assert_eq!(row(3), "       ╰──────╯     ");
        assert_eq!(row(4), " :theme █           ");
    }

    #[test]
    fn filter_popup_anchors_on_the_word() {
        use crate::filter::FilterBox;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let values = |_: &str| vec!["error".to_string()];
        let mut fb = FilterBox::new(&["level"]);
        for c in "a level:".chars() {
            fb.key_with(&KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), true, &values);
        }
        let notice = Notice::info("hi");
        let mut t = Terminal::new(TestBackend::new(30, 4)).unwrap();
        t.draw(|f| {
            let bar = Rect::new(0, 3, 30, 1);
            let p = Prompt {
                sigil: '/',
                editor: fb.editor(),
                typing: true,
                error: None,
            };
            f.render_widget(status_bar_with(Some(&notice), &[p], Vec::new(), &[]), bar);
            f.render_widget(filter_popup(bar, Some(&notice), &fb).unwrap(), f.area());
        })
        .unwrap();
        let buf = t.backend().buffer();
        let row = |y: u16| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>();
        // The popup starts one column left of the `l` of `level:`.
        assert_eq!(row(1), "        │▌error│              ");
        assert_eq!(row(3), " hi · /a level:█              ");
    }
}
