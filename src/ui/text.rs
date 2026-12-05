//! The window's user-facing text, looked up through the host.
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

/// The keys the window looks up. Renaming one is a breaking change: a host's
/// translations are filed under these names.
pub mod keys {
    /// The window's title, and the heading of its warning and error toasts.
    pub const TITLE: &str = "report_issue.title";
    /// The heading above the kind choices.
    pub const KIND_LABEL: &str = "report_issue.kind_label";
    /// The heading above the diagnostics.
    pub const DIAGNOSTICS_LABEL: &str = "report_issue.diagnostics.label";
    /// The line under that heading.
    pub const DIAGNOSTICS_HINT: &str = "report_issue.diagnostics.hint";
    /// The heading above the log checkboxes.
    pub const LOGS_LABEL: &str = "report_issue.logs.label";
    /// The heading above the screenshots.
    pub const SCREENSHOTS_LABEL: &str = "report_issue.screenshots.label";
    /// The caption above the subject field.
    pub const SUBJECT_LABEL: &str = "report_issue.subject_label";
    /// The hint inside the empty subject field.
    pub const SUBJECT_PLACEHOLDER: &str = "report_issue.subject_placeholder";
    /// The caption above the description field.
    pub const DESCRIPTION_LABEL: &str = "report_issue.description_label";
    /// The hint inside the empty description field.
    pub const DESCRIPTION_PLACEHOLDER: &str = "report_issue.description_placeholder";
    /// The button that closes the window without filing.
    pub const CANCEL: &str = "report_issue.cancel";
    /// The question asked before closing a report with something entered.
    pub const DISCARD_TITLE: &str = "report_issue.discard.title";
    /// The line under that question.
    pub const DISCARD_DETAIL: &str = "report_issue.discard.detail";
    /// Its button that returns to the report.
    pub const DISCARD_KEEP: &str = "report_issue.discard.keep";
    /// Its button that closes the window and drops the report.
    pub const DISCARD_CONFIRM: &str = "report_issue.discard.confirm";
    /// The button that files the report.
    pub const REPORT: &str = "report_issue.report";
    /// The Report button's label while the report is being filed.
    pub const REPORTING: &str = "report_issue.reporting";
    /// The route line while `gh` readiness is still being checked.
    pub const ROUTE_CHECKING: &str = "report_issue.route.checking";
    /// The route line when Report files the issue through `gh`.
    pub const ROUTE_GH: &str = "report_issue.route.gh";
    /// The route line when Report opens a prefilled issue in the browser.
    pub const ROUTE_BROWSER: &str = "report_issue.route.browser";
    /// The route line when `gh` is missing or signed out and the browser
    /// fallback is off.
    pub const ROUTE_UNAVAILABLE: &str = "report_issue.route.unavailable";
    /// The success toast's body. `{issue}` is the new issue's URL.
    pub const FILED: &str = "report_issue.filed";
    /// The success toast's heading.
    pub const FILED_TITLE: &str = "report_issue.filed_title";
    /// The warning toast's body when `gh` failed and the browser opened
    /// instead. `{reason}` is why `gh` failed.
    pub const FALLBACK: &str = "report_issue.fallback";
    /// The body's heading above the screenshots a report names.
    pub const SCREENSHOTS_HEADING: &str = "report_issue.screenshots.heading";
    /// The body's line saying the reporter adds the screenshots by hand.
    pub const SCREENSHOTS_BODY_NOTE: &str = "report_issue.screenshots.body_note";
    /// The button that opens the file picker for screenshots.
    pub const SCREENSHOTS_ADD: &str = "report_issue.screenshots.add";
    /// The button that takes a chosen screenshot off the list.
    pub const SCREENSHOTS_REMOVE: &str = "report_issue.screenshots.remove";
    /// The note under the list when files were left out. `{count}` is how
    /// many: not an image, or past the cap.
    pub const SCREENSHOTS_SKIPPED: &str = "report_issue.screenshots.skipped";
    /// The success toast's body when the report names screenshots and the app
    /// shows them in the file manager. `{issue}` is the new issue's URL.
    pub const FILED_SCREENSHOTS: &str = "report_issue.filed_screenshots";
    /// As [`FILED_SCREENSHOTS`], for an app that cannot show files.
    pub const FILED_SCREENSHOTS_BY_HAND: &str = "report_issue.filed_screenshots_by_hand";
    /// The issue body's heading above the log files the reporter drags in.
    pub const LOGS_HEADING: &str = "report_issue.logs.heading";
    /// A body line naming a scrubbed log copy to drag in. `{log}` is the
    /// log's name and `{path}` the copy's path.
    pub const LOGS_BY_HAND: &str = "report_issue.logs.by_hand";
    /// A body line for a log that could not be read. `{log}` is its name.
    pub const LOGS_UNREADABLE: &str = "report_issue.logs.unreadable";
    /// The note when the app cannot show the screenshots or log copies and the
    /// issue is being composed in the browser.
    pub const BROWSER_FILES_BY_HAND: &str = "report_issue.browser_files_by_hand";
    /// The note appended where a description or diagnostics block was cut
    /// because the issue body or the compose URL would be too long.
    pub const TRUNCATED: &str = "report_issue.truncated";
    /// The error toast's body when `gh` failed and there is no browser
    /// fallback. `{reason}` is why `gh` failed.
    pub const FAILED: &str = "report_issue.failed";
    /// The line saying what the report publishes.
    pub const PUBLIC_NOTE: &str = "report_issue.public_note";
    /// The error toast when `gh` failed and the browser could not be opened
    /// either. `{reason}` is why `gh` failed.
    pub const FAILED_AND_OPEN_FAILED: &str = "report_issue.failed_and_open_failed";
    /// The line when Report will use the browser and logs are checked.
    pub const ROUTE_BROWSER_LOGS: &str = "report_issue.route.browser_logs";
    /// The note under the log checkboxes.
    pub const LOGS_HINT: &str = "report_issue.logs.hint";
    /// The note under the screenshot list.
    pub const SCREENSHOTS_HINT: &str = "report_issue.screenshots.hint";
    /// The error toast when the browser couldn't be opened.
    pub const OPEN_FAILED: &str = "report_issue.open_failed";
    /// The warning when the full text went to the clipboard.
    pub const COPIED: &str = "report_issue.copied";
}

/// The English text for `key`, or the key itself for one the window does not
/// define. In the order of [`keys`].
fn default(key: &str) -> &str {
    match key {
        keys::TITLE => "Report Issue",
        keys::KIND_LABEL => "Type",
        keys::DIAGNOSTICS_LABEL => "Diagnostics",
        keys::DIAGNOSTICS_HINT => "Attached to the report. Select the text to copy it.",
        keys::LOGS_LABEL => "Logs",
        keys::SCREENSHOTS_LABEL => "Screenshots",
        keys::SUBJECT_LABEL => "Subject",
        keys::SUBJECT_PLACEHOLDER => "Subject",
        keys::DESCRIPTION_LABEL => "Description",
        keys::DESCRIPTION_PLACEHOLDER => "Steps to reproduce, and what you expected instead.",
        keys::CANCEL => "Cancel",
        keys::DISCARD_TITLE => "Discard this report?",
        keys::DISCARD_DETAIL => "What you entered will be lost.",
        keys::DISCARD_KEEP => "Keep Editing",
        keys::DISCARD_CONFIRM => "Discard",
        keys::REPORT => "Report",
        keys::REPORTING => "Reporting\u{2026}",
        keys::ROUTE_CHECKING => "Checking for the GitHub CLI\u{2026}",
        keys::ROUTE_GH => "Report files the issue with the GitHub CLI (gh).",
        keys::ROUTE_BROWSER => "Report opens a prefilled issue in your browser.",
        keys::ROUTE_UNAVAILABLE => {
            "Report needs the GitHub CLI (gh), which is missing or signed out."
        }
        keys::FILED => "Filed {issue}",
        keys::FILED_TITLE => "Issue reported",
        keys::FALLBACK => {
            "The GitHub CLI couldn't file it ({reason}), so it opened in your browser instead."
        }
        keys::SCREENSHOTS_HEADING => "Screenshots",
        keys::SCREENSHOTS_BODY_NOTE => "The reporter is adding these screenshots to the issue:",
        keys::SCREENSHOTS_ADD => "Add screenshots\u{2026}",
        keys::SCREENSHOTS_REMOVE => "Remove",
        keys::SCREENSHOTS_SKIPPED => "{count} file(s) skipped: not an image, or too many.",
        keys::FILED_SCREENSHOTS => {
            "Filed {issue}. Drag your screenshots from the file manager onto the issue page."
        }
        keys::FILED_SCREENSHOTS_BY_HAND => {
            "Filed {issue}. Attach your screenshots to it on the issue page."
        }
        keys::LOGS_HEADING => "Attached logs",
        keys::LOGS_BY_HAND => "{log}: attach {path}",
        keys::LOGS_UNREADABLE => "{log} could not be read.",
        keys::BROWSER_FILES_BY_HAND => {
            "Attach your screenshots and logs to the issue in your browser."
        }
        keys::TRUNCATED => "[Truncated: too long for an issue.]",
        keys::FAILED => "The GitHub CLI couldn't file it ({reason}).",
        keys::ROUTE_BROWSER_LOGS => "Attach the revealed log copies to the issue yourself.",
        keys::LOGS_HINT => {
            "Attaches the end of each chosen log. Logs can include file paths and agent names."
        }
        keys::SCREENSHOTS_HINT => {
            "PNG, JPEG or GIF, up to {max}. Drag them onto the issue in GitHub; they aren't uploaded for you."
        }
        keys::OPEN_FAILED => "The browser couldn't be opened. Your report is still here.",
        keys::COPIED => {
            "The report was too long for the link. The full text is on your clipboard: paste it into the issue."
        }
        keys::FAILED_AND_OPEN_FAILED => {
            "The GitHub CLI couldn't file it ({reason}) and the browser couldn't be opened. Check the repository for the issue before trying again."
        }
        keys::PUBLIC_NOTE => "The issue and its diagnostics are public.",
        other => other,
    }
}

/// The text for `key`: the host's, when `lookup` has one, else English.
pub fn text(lookup: Option<Lookup>, key: &str) -> String {
    lookup
        .and_then(|lookup| lookup(key))
        .unwrap_or_else(|| default(key).to_string())
}

/// `template` with each `{name}` replaced by its value in `values`, in one
/// pass: a value that itself holds `{name}` is left as it is.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        let found = values.iter().find(|(name, _)| {
            tail.strip_prefix(name)
                .is_some_and(|after| after.starts_with('}'))
        });
        match found {
            Some((name, value)) => {
                out.push_str(value);
                rest = &tail[name.len() + 1..];
            }
            None => {
                out.push('{');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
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
    fn fill_does_not_resubstitute_values() {
        let filled = fill(
            "{reason} / {issue}",
            &[("reason", "{issue}"), ("issue", "URL")],
        );
        assert_eq!(filled, "{issue} / URL");
    }

    #[test]
    fn host_template_is_filled() {
        fn german(key: &str) -> Option<String> {
            (key == keys::FILED).then(|| "Gemeldet: {issue}".to_string())
        }
        let filled = fill(
            &text(Some(german), keys::FILED),
            &[("issue", "https://x/1")],
        );
        assert_eq!(filled, "Gemeldet: https://x/1");
    }

    #[test]
    fn unmatched_brace_is_kept() {
        assert_eq!(fill("a { b {issue}", &[("issue", "1")]), "a { b 1");
    }

    #[test]
    fn every_key_has_an_english_default() {
        for key in [
            keys::TITLE,
            keys::KIND_LABEL,
            keys::DIAGNOSTICS_LABEL,
            keys::DIAGNOSTICS_HINT,
            keys::LOGS_LABEL,
            keys::SCREENSHOTS_LABEL,
            keys::SUBJECT_LABEL,
            keys::SUBJECT_PLACEHOLDER,
            keys::DESCRIPTION_LABEL,
            keys::DESCRIPTION_PLACEHOLDER,
            keys::BROWSER_FILES_BY_HAND,
            keys::TRUNCATED,
            keys::SCREENSHOTS_HEADING,
            keys::SCREENSHOTS_BODY_NOTE,
            keys::SCREENSHOTS_ADD,
            keys::SCREENSHOTS_REMOVE,
            keys::SCREENSHOTS_SKIPPED,
            keys::FILED_SCREENSHOTS,
            keys::FILED_SCREENSHOTS_BY_HAND,
            keys::CANCEL,
            keys::DISCARD_TITLE,
            keys::DISCARD_DETAIL,
            keys::DISCARD_KEEP,
            keys::DISCARD_CONFIRM,
            keys::REPORT,
            keys::LOGS_HEADING,
            keys::LOGS_BY_HAND,
            keys::LOGS_UNREADABLE,
            keys::REPORTING,
            keys::ROUTE_CHECKING,
            keys::ROUTE_GH,
            keys::ROUTE_BROWSER,
            keys::ROUTE_UNAVAILABLE,
            keys::FILED,
            keys::FILED_TITLE,
            keys::FALLBACK,
            keys::FAILED,
            keys::PUBLIC_NOTE,
            keys::FAILED_AND_OPEN_FAILED,
            keys::ROUTE_BROWSER_LOGS,
            keys::LOGS_HINT,
            keys::SCREENSHOTS_HINT,
            keys::OPEN_FAILED,
            keys::COPIED,
        ] {
            assert_ne!(default(key), key, "{key} has no default");
        }
    }
}
