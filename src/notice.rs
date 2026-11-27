//! Status bar notices (spec: `LOOK.md`, "Frame").

use ratatui::style::Style;

use crate::theme::palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Info,
    Ok,
    Warn,
    Error,
}

/// A short message at the start of the status bar. The tool clears it on the
/// next key press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub kind: Kind,
    pub text: String,
}

impl Notice {
    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }

    pub fn info(text: impl Into<String>) -> Self {
        Self::new(Kind::Info, text)
    }

    pub fn ok(text: impl Into<String>) -> Self {
        Self::new(Kind::Ok, text)
    }

    pub fn warn(text: impl Into<String>) -> Self {
        Self::new(Kind::Warn, text)
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self::new(Kind::Error, text)
    }

    /// The role of this kind.
    pub fn style(&self) -> Style {
        let pal = palette();
        match self.kind {
            Kind::Info => pal.info,
            Kind::Ok => pal.ok,
            Kind::Warn => pal.warn,
            Kind::Error => pal.error,
        }
    }
}
