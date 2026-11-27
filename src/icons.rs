//! Status icons and the busy spinner (spec: `LOOK.md`, "Rows" and "Frame").
//! Icon colors: `OK` in `ok`, `ERROR` in `error`, `RUNNING` in `warn`,
//! `QUEUED` in `accent`, the rest in `dim`.

use std::time::{SystemTime, UNIX_EPOCH};

pub const OK: &str = "✓";
pub const ERROR: &str = "✗";
pub const RUNNING: &str = "●";
pub const QUEUED: &str = "○";
pub const SKIPPED: &str = "↷";
pub const CANCELLED: &str = "⊘";
pub const OTHER: &str = "•";

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// The spinner frame for now, in `warn`. It changes every 100 ms, from the
/// clock, so every spinner on screen shows the same frame. Redraw at least
/// every 100 ms while it shows.
pub fn spinner() -> &'static str {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    SPINNER[(ms / 100) as usize % SPINNER.len()]
}
