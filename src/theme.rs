//! One palette for every tool (spec: `LOOK.md`), and the terminal background check.
//!
//! Call [`init`] once before the TUI starts: it asks the terminal for its
//! background color, and the answer must not reach the TUI's key reader.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use ratatui::style::{Color, Modifier, Style};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Background {
    Dark,
    Light,
}

/// Every role a TUI draws with. Use these, not color names, so that light,
/// dark and `NO_COLOR` terminals all work.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Secondary text: paths, times, counts, key hints.
    pub dim: Style,
    /// Prompts, operators, active tabs, links.
    pub accent: Style,
    /// Info notices (`saved`, `copied`).
    pub info: Style,
    pub ok: Style,
    pub warn: Style,
    pub error: Style,
    /// The selected row.
    pub selected: Style,
    /// The `▌` mark at the left of the selected row.
    pub marker: Style,
    /// Matched text of a filter or search.
    pub matched: Style,
    /// The title bar and the status bar.
    pub bar: Style,
    /// The tool name at the left of the title bar.
    pub badge: Style,
    /// Pane borders.
    pub border: Style,
}

/// The selected-row mark. Tables and lists use it as their highlight symbol.
pub const MARKER: &str = "▌";

const fn fg(c: Color) -> Style {
    Style::new().fg(c)
}

const BOLD: Modifier = Modifier::BOLD;

pub const DARK: Palette = Palette {
    dim: fg(Color::DarkGray),
    accent: fg(Color::Cyan),
    info: fg(Color::Cyan),
    ok: fg(Color::Green),
    warn: fg(Color::Yellow),
    error: fg(Color::Red),
    selected: Style::new().bg(Color::Rgb(58, 58, 74)).add_modifier(BOLD),
    marker: fg(Color::Cyan),
    matched: Style::new().fg(Color::Black).bg(Color::Yellow).add_modifier(BOLD),
    bar: Style::new().fg(Color::Indexed(252)).bg(Color::Indexed(236)),
    badge: Style::new().fg(Color::Black).bg(Color::Cyan).add_modifier(BOLD),
    border: fg(Color::DarkGray),
};

pub const LIGHT: Palette = Palette {
    dim: fg(Color::Rgb(120, 120, 120)),
    accent: fg(Color::Rgb(20, 90, 170)),
    info: fg(Color::Rgb(20, 90, 170)),
    ok: fg(Color::Rgb(30, 120, 30)),
    warn: fg(Color::Rgb(160, 90, 0)),
    error: fg(Color::Rgb(190, 20, 20)),
    selected: Style::new().bg(Color::Rgb(215, 222, 238)).add_modifier(BOLD),
    marker: fg(Color::Rgb(20, 90, 170)),
    matched: Style::new()
        .fg(Color::Black)
        .bg(Color::Rgb(255, 213, 79))
        .add_modifier(BOLD),
    bar: Style::new().fg(Color::Indexed(236)).bg(Color::Indexed(254)),
    badge: Style::new()
        .fg(Color::Rgb(255, 255, 255))
        .bg(Color::Rgb(20, 90, 170))
        .add_modifier(BOLD),
    border: fg(Color::Rgb(175, 175, 175)),
};

/// How many tints [`tint`] has.
pub const TINTS: usize = 5;

/// Tints for the dark palette (256-color indexes), in `LOOK.md` order.
const DARK_TINTS: [Color; TINTS] = [
    Color::Indexed(69),
    Color::Indexed(141),
    Color::Indexed(213),
    Color::Indexed(209),
    Color::Indexed(180),
];

/// Tints for the light palette, in `LOOK.md` order.
const LIGHT_TINTS: [Color; TINTS] = [
    Color::Rgb(30, 80, 200),
    Color::Rgb(120, 40, 180),
    Color::Rgb(180, 30, 130),
    Color::Rgb(120, 90, 40),
    Color::Rgb(0, 120, 120),
];

/// Tint `n % TINTS` of the chosen palette: a color no role uses, to tell items
/// of one kind apart (`LOOK.md`, "Tints"). Bold under `NO_COLOR`.
pub fn tint(n: usize) -> Style {
    let accent = palette().accent;
    if accent == PLAIN.accent {
        Style::new().add_modifier(BOLD)
    } else if accent == LIGHT.accent {
        fg(LIGHT_TINTS[n % TINTS])
    } else {
        fg(DARK_TINTS[n % TINTS])
    }
}

/// `NO_COLOR`: only bold, underline and reverse video.
pub const PLAIN: Palette = Palette {
    dim: Style::new(),
    accent: Style::new().add_modifier(BOLD),
    info: Style::new(),
    ok: Style::new(),
    warn: Style::new().add_modifier(BOLD),
    error: Style::new().add_modifier(BOLD),
    selected: Style::new().add_modifier(Modifier::REVERSED),
    marker: Style::new(),
    matched: Style::new().add_modifier(BOLD.union(Modifier::UNDERLINED)),
    bar: Style::new().add_modifier(Modifier::REVERSED),
    badge: Style::new().add_modifier(BOLD.union(Modifier::REVERSED)),
    border: Style::new(),
};

/// The chosen palette: 0 not chosen yet, else one of the constants below.
static CHOSEN: AtomicU8 = AtomicU8::new(0);
const CHOSEN_DARK: u8 = 1;
const CHOSEN_LIGHT: u8 = 2;
const CHOSEN_PLAIN: u8 = 3;

fn code(bg: Background) -> u8 {
    if no_color() {
        CHOSEN_PLAIN
    } else {
        match bg {
            Background::Dark => CHOSEN_DARK,
            Background::Light => CHOSEN_LIGHT,
        }
    }
}

/// Chooses the palette once: a later call does not change it (use [`switch`]).
fn choose(bg: Background) {
    let _ = CHOSEN.compare_exchange(0, code(bg), Ordering::Relaxed, Ordering::Relaxed);
}

/// Pick the palette. Call before the TUI starts. Order: `NO_COLOR`, then
/// `TUI_THEME=dark|light`, then the terminal background ([`detect`]).
pub fn init() -> &'static Palette {
    init_with(None);
    palette()
}

/// [`init`] for a tool with its own theme setting. Order: `NO_COLOR`, then
/// `TUI_THEME=dark|light`, then `setting`, then the terminal background.
/// Returns the background, for the tool's own colors (dark under `NO_COLOR`).
/// Call before the TUI starts: without a setting it asks the terminal.
pub fn init_with(setting: Option<Background>) -> Background {
    let bg = if no_color() {
        Background::Dark
    } else {
        env_background().or(setting).unwrap_or_else(detect)
    };
    choose(bg);
    bg
}

/// Pick the palette for a background the tool already knows (for example
/// from its own config). `NO_COLOR` still wins.
pub fn set(bg: Background) -> &'static Palette {
    choose(bg);
    palette()
}

/// Change the palette while the TUI runs (a theme command). `NO_COLOR` still
/// wins. It never asks the terminal.
pub fn switch(bg: Background) -> &'static Palette {
    CHOSEN.store(code(bg), Ordering::Relaxed);
    palette()
}

/// The palette from [`init`], [`set`] or [`switch`]. Without one of them, it
/// uses `NO_COLOR` and `TUI_THEME`, else dark. It never asks the terminal: an
/// answer that arrives while the TUI runs would be read as key presses.
pub fn palette() -> &'static Palette {
    match CHOSEN.load(Ordering::Relaxed) {
        CHOSEN_DARK => &DARK,
        CHOSEN_LIGHT => &LIGHT,
        CHOSEN_PLAIN => &PLAIN,
        _ if no_color() => &PLAIN,
        _ if std::env::var("TUI_THEME").as_deref() == Ok("light") => &LIGHT,
        _ => &DARK,
    }
}

/// True after [`init`], [`init_with`], [`set`] or [`switch`].
pub(crate) fn is_set() -> bool {
    CHOSEN.load(Ordering::Relaxed) != 0
}

/// True when `NO_COLOR` is set: the plain palette, and no theme switch.
pub fn no_color() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}

/// The background that `TUI_THEME` asks for, if any.
fn env_background() -> Option<Background> {
    match std::env::var("TUI_THEME").as_deref() {
        Ok("light") => Some(Background::Light),
        Ok("dark") => Some(Background::Dark),
        _ => None,
    }
}

/// Wait at most this long for the terminal to answer.
const QUERY_TIMEOUT: Duration = Duration::from_millis(2000);

/// Dark or light, from the terminal background color. Order:
/// 1. ask the terminal (OSC 11), 2. `$COLORFGBG`, 3. the macOS appearance, 4. dark.
pub fn detect() -> Background {
    let light = query_background()
        .map(|(r, g, b)| 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5)
        .or_else(colorfgbg_is_light)
        .or_else(macos_is_light)
        .unwrap_or(false);
    if light { Background::Light } else { Background::Dark }
}

/// Send OSC 11 (background color query) and DA1 (device attributes) to the terminal.
/// Every terminal answers DA1, so reading stops at the DA1 answer and does not
/// wait the full timeout on terminals that do not answer OSC 11.
/// Returns the background as red, green, blue in `0.0..=1.0`.
fn query_background() -> Option<(f32, f32, f32)> {
    // Non-blocking: another reader of the terminal can take the bytes after `poll`, and a blocking read would then
    // wait for the next key press
    let mut tty = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("/dev/tty")
        .ok()?;
    ratatui::crossterm::terminal::enable_raw_mode().ok()?;
    let answer = (|| {
        tty.write_all(b"\x1b]11;?\x07\x1b[c").ok()?;
        tty.flush().ok()?;
        let deadline = Instant::now() + QUERY_TIMEOUT;
        let mut buf = Vec::new();
        while !has_da1(&buf) {
            let left = deadline.checked_duration_since(Instant::now())?;
            let mut fd = libc::pollfd {
                fd: tty.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: `fd` is one valid pollfd and lives for the call.
            let ready = unsafe { libc::poll(&mut fd, 1, left.as_millis() as libc::c_int) };
            if ready <= 0 {
                break;
            }
            let mut chunk = [0u8; 256];
            let n = match tty.read(&mut chunk) {
                Ok(n) => n,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => continue,
                Err(_) => return None,
            };
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        parse_osc11(&buf)
    })();
    let _ = ratatui::crossterm::terminal::disable_raw_mode();
    answer
}

/// DA1 answers look like `ESC [ ? … c`.
fn has_da1(buf: &[u8]) -> bool {
    buf.windows(3)
        .position(|w| w == b"\x1b[?")
        .is_some_and(|i| buf[i..].contains(&b'c'))
}

/// Parse `ESC ] 11 ; rgb:RRRR/GGGG/BBBB` (each part 1 to 4 hex digits).
fn parse_osc11(buf: &[u8]) -> Option<(f32, f32, f32)> {
    let text = String::from_utf8_lossy(buf);
    let rest = &text[text.find("]11;rgb:")? + 8..];
    let end = rest.find(['\x07', '\x1b']).unwrap_or(rest.len());
    let mut parts = rest[..end].split('/').map(|h| {
        let max = (1u32 << (4 * h.len().min(4))) - 1;
        u32::from_str_radix(h, 16).ok().map(|v| v as f32 / max as f32)
    });
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// `COLORFGBG="15;0"`: the last number is the background color index.
/// Indexes 7 and 9 to 15 are light colors.
fn colorfgbg_is_light() -> Option<bool> {
    let value = std::env::var("COLORFGBG").ok()?;
    let bg: u8 = value.rsplit(';').next()?.parse().ok()?;
    Some(bg == 7 || bg >= 9)
}

/// macOS sets `AppleInterfaceStyle = Dark` in dark mode only.
fn macos_is_light() -> Option<bool> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .ok()?;
    Some(!String::from_utf8_lossy(&out.stdout).trim().eq_ignore_ascii_case("dark"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tints_differ_and_wrap() {
        for set in [DARK_TINTS, LIGHT_TINTS] {
            for (i, a) in set.iter().enumerate() {
                assert!(set[i + 1..].iter().all(|b| b != a));
            }
        }
        assert_eq!(tint(1), tint(1 + TINTS));
    }

    #[test]
    fn osc11() {
        let (r, g, b) = parse_osc11(b"\x1b]11;rgb:fafa/fafa/fafa\x07\x1b[?62;c").unwrap();
        assert!(r > 0.97 && g > 0.97 && b > 0.97);
        let (r, _, _) = parse_osc11(b"\x1b]11;rgb:27/28/22\x1b\\").unwrap();
        assert!(r < 0.2);
        assert!(parse_osc11(b"\x1b[?62;c").is_none());
        assert!(has_da1(b"\x1b[?62;22c") && !has_da1(b"\x1b]11;rgb:0/0/0"));
    }
}
