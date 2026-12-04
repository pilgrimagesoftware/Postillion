//! The dialog's state beside its fields: how Report will file, and whether a
//! report is on its way through `gh`.

use std::path::PathBuf;

/// How Report files the issue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Route {
    /// `gh` readiness is still unknown; Report opens the browser until it is.
    #[default]
    Checking,
    /// `gh` is ready and files the issue.
    Gh,
    /// `gh` is not ready and the browser fallback is on.
    Browser,
    /// `gh` is not ready and the browser fallback is off.
    Unavailable,
}

#[derive(Default)]
pub struct ReportState {
    pub route: Route,
    pub sending: bool,
    /// Index into the context's kinds.
    pub kind: usize,
    /// The screenshots chosen, in the order picked.
    pub screenshots: Vec<PathBuf>,
    /// How many files the last pick left out.
    pub skipped: usize,
    /// Indexes into the context's logs that are checked, ascending.
    pub attached: Vec<usize>,
}

/// Report is available only once both fields carry more than whitespace.
pub fn fields_filled(subject: &str, description: &str) -> bool {
    !subject.trim().is_empty() && !description.trim().is_empty()
}
