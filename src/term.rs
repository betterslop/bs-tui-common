//! Terminal setup and teardown, and the `main` wrapper every tool uses.

use std::fmt::Display;
use std::io::stdout;
use std::thread;

use ratatui::DefaultTerminal;
use ratatui::crossterm::cursor::SetCursorStyle;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

/// Starts the TUI: picks the palette if the tool has not ([`crate::theme::init`]),
/// enters raw mode and the alternate screen, and turns on the mouse.
///
/// A panic on the main thread restores the terminal and prints. A panic on
/// another thread does not touch the terminal: catch it there and show it.
pub fn init(mouse: bool) -> DefaultTerminal {
    if !crate::theme::is_set() {
        crate::theme::init();
    }
    let terminal = ratatui::init();
    if mouse {
        let _ = execute!(stdout(), EnableMouseCapture);
    }
    // `ratatui::init` installed a hook that restores the terminal. Run it only
    // for the main thread.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if thread::current().name() == Some("main") {
            let _ = execute!(stdout(), DisableMouseCapture, SetCursorStyle::DefaultUserShape);
            hook(info);
        }
    }));
    terminal
}

/// Turns mouse capture on or off while the TUI runs. Off lets the terminal
/// select text with a drag.
pub fn set_mouse(on: bool) {
    let _ = if on {
        execute!(stdout(), EnableMouseCapture)
    } else {
        execute!(stdout(), DisableMouseCapture)
    };
}

/// Leaves the TUI: mouse off, the default cursor, the normal screen.
pub fn restore() {
    let _ = execute!(stdout(), DisableMouseCapture, SetCursorStyle::DefaultUserShape);
    ratatui::restore();
}

/// Runs the tool. On an error it prints `error: <message>` to stderr and exits
/// with status 1. It also restores the default SIGPIPE, so that `tool | head`
/// exits quietly.
pub fn main<E: Display>(run: impl FnOnce() -> Result<(), E>) {
    #[cfg(unix)]
    // SAFETY: runs first, before the tool starts any thread.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
