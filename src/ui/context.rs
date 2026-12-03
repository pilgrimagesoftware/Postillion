//! What an app hands the Report Issue dialog.

use super::kind::Kind;
use super::text::Lookup;
use crate::report::Config;

/// One diagnostics line, such as the app's version or platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub label: String,
    pub value: String,
}

/// Everything the dialog needs from the app. `gh_path` runs off the UI thread
/// and returns the `PATH` that holds `gh`.
#[derive(Clone)]
pub struct ReportContext {
    pub config: Config,
    pub diagnostics: Vec<Diagnostic>,
    /// The label every report files under, unless its kind has its own.
    pub label: Option<String>,
    /// The kinds of issue to offer. Fewer than two shows no chooser.
    pub kinds: Vec<Kind>,
    pub gh_path: fn() -> String,
    /// The app's text for each key in [`keys`](super::keys); `None` keeps the
    /// English defaults.
    pub lookup: Option<Lookup>,
}

/// The diagnostics as the markdown appended to an issue body.
pub fn diagnostics_markdown(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| format!("**{}:** {}\n", diagnostic.label, diagnostic.value))
        .collect()
}
