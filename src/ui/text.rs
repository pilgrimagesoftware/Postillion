//! The dialog's user-facing text, looked up through the host.
//!
//! An app that localizes passes a [`Lookup`] in its [`ReportContext`]; each
//! string asks it for one of the [`keys`] and falls back to the English
//! default when the lookup is absent or has no entry. `{name}` markers in a
//! string are replaced by [`fill`].
//!
//! [`ReportContext`]: super::ReportContext

/// Answers a key from [`keys`] with the app's text for it, or `None` to use
/// the English default.
pub type Lookup = fn(&str) -> Option<String>;

/// The keys the dialog looks up.
pub mod keys {
    pub const TITLE: &str = "report_issue.title";
    pub const SUBJECT_LABEL: &str = "report_issue.subject_label";
    pub const SUBJECT_PLACEHOLDER: &str = "report_issue.subject_placeholder";
    pub const DESCRIPTION_LABEL: &str = "report_issue.description_label";
    pub const DESCRIPTION_PLACEHOLDER: &str = "report_issue.description_placeholder";
    pub const CANCEL: &str = "report_issue.cancel";
    pub const REPORT: &str = "report_issue.report";
    pub const REPORTING: &str = "report_issue.reporting";
    pub const ROUTE_CHECKING: &str = "report_issue.route.checking";
    pub const ROUTE_GH: &str = "report_issue.route.gh";
    pub const ROUTE_BROWSER: &str = "report_issue.route.browser";
    pub const ROUTE_UNAVAILABLE: &str = "report_issue.route.unavailable";
    /// Success toast body; `{issue}` is the new issue's URL.
    pub const FILED: &str = "report_issue.filed";
    pub const FILED_TITLE: &str = "report_issue.filed_title";
    /// Warning toast body; `{reason}` is why `gh` failed.
    pub const FALLBACK: &str = "report_issue.fallback";
    /// Error toast body; `{reason}` is why `gh` failed.
    pub const FAILED: &str = "report_issue.failed";
}

/// The English text for `key`, or the key itself for one the dialog does not
/// define.
fn default(key: &str) -> &str {
    match key {
        keys::TITLE => "Report Issue",
        keys::FILED_TITLE => "Issue reported",
        keys::SUBJECT_LABEL => "Subject",
        keys::SUBJECT_PLACEHOLDER => "Subject",
        keys::DESCRIPTION_LABEL => "Description",
        keys::DESCRIPTION_PLACEHOLDER => "Steps to reproduce, and what you expected instead.",
        keys::CANCEL => "Cancel",
        keys::REPORT => "Report",
        keys::REPORTING => "Reporting\u{2026}",
        keys::ROUTE_CHECKING => "Checking for the GitHub CLI\u{2026}",
        keys::ROUTE_GH => "Report files the issue with the GitHub CLI (gh).",
        keys::ROUTE_BROWSER => "Report opens a prefilled issue in your browser.",
        keys::ROUTE_UNAVAILABLE => {
            "Report needs the GitHub CLI (gh), which is missing or signed out."
        }
        keys::FILED => "Filed {issue}",
        keys::FALLBACK => {
            "The GitHub CLI couldn't file it ({reason}), so it opened in your browser instead."
        }
        keys::FAILED => "The GitHub CLI couldn't file it ({reason}).",
        other => other,
    }
}

/// The text for `key`: the host's, when `lookup` has one, else English.
pub fn text(lookup: Option<Lookup>, key: &str) -> String {
    lookup
        .and_then(|lookup| lookup(key))
        .unwrap_or_else(|| default(key).to_string())
}

/// `template` with each `{name}` replaced by its value in `values`.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_string(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(key: &str) -> Option<String> {
        (key == keys::CANCEL).then(|| "Abbrechen".to_string())
    }

    #[test]
    fn host_text_wins() {
        assert_eq!(text(Some(host), keys::CANCEL), "Abbrechen");
    }

    #[test]
    fn missing_entry_falls_back_to_english() {
        assert_eq!(text(Some(host), keys::REPORT), "Report");
    }

    #[test]
    fn no_lookup_is_english() {
        assert_eq!(text(None, keys::TITLE), "Report Issue");
    }

    #[test]
    fn unknown_key_is_returned_as_is() {
        assert_eq!(text(None, "nope"), "nope");
    }

    #[test]
    fn fill_replaces_every_marker() {
        let filled = fill("{a} and {a} and {b}", &[("a", "1"), ("b", "2")]);
        assert_eq!(filled, "1 and 1 and 2");
    }

    #[test]
    fn every_key_has_an_english_default() {
        for key in [
            keys::TITLE,
            keys::SUBJECT_LABEL,
            keys::SUBJECT_PLACEHOLDER,
            keys::DESCRIPTION_LABEL,
            keys::DESCRIPTION_PLACEHOLDER,
            keys::CANCEL,
            keys::REPORT,
            keys::REPORTING,
            keys::ROUTE_CHECKING,
            keys::ROUTE_GH,
            keys::ROUTE_BROWSER,
            keys::ROUTE_UNAVAILABLE,
            keys::FILED,
            keys::FILED_TITLE,
            keys::FALLBACK,
            keys::FAILED,
        ] {
            assert_ne!(default(key), key, "{key} has no default");
        }
    }
}
