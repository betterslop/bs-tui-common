//! XDG folders for a tool, on macOS and Linux (`~/Library` is not used).

use std::env;
use std::path::{Path, PathBuf};

fn home() -> Option<PathBuf> {
    env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

fn xdg(var: &str, default: &str, tool: &str) -> Option<PathBuf> {
    let base = env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home().map(|h| h.join(default)))?;
    Some(base.join(tool))
}

/// `$XDG_CONFIG_HOME/<tool>`, else `~/.config/<tool>`.
pub fn config_dir(tool: &str) -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", ".config", tool)
}

/// `$XDG_STATE_HOME/<tool>`, else `~/.local/state/<tool>` (history, recent items).
pub fn state_dir(tool: &str) -> Option<PathBuf> {
    xdg("XDG_STATE_HOME", ".local/state", tool)
}

/// `$XDG_DATA_HOME/<tool>`, else `~/.local/share/<tool>` (indexes).
pub fn data_dir(tool: &str) -> Option<PathBuf> {
    xdg("XDG_DATA_HOME", ".local/share", tool)
}

/// `path` with the home folder written as `~`.
pub fn short_home(path: &Path) -> String {
    match home().and_then(|h| path.strip_prefix(h).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
