//! Start programs without a terminal: a browser, a desktop app.

use std::io;
use std::process::{Command, Stdio};
use std::thread;

/// Opens `url` in the default browser: `open` on macOS, `xdg-open` elsewhere.
pub fn url(url: &str) -> io::Result<()> {
    let program = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    quiet(Command::new(program).arg(url))
}

/// Starts `cmd` with no stdin, stdout or stderr (they would draw over the TUI),
/// and waits for it on a thread so that it leaves no zombie process.
pub fn quiet(cmd: &mut Command) -> io::Result<()> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    thread::spawn(move || child.wait());
    Ok(())
}
