//! The issue body and the pre-filled compose URL. Both carry the same report,
//! so what reaches GitHub does not depend on which path filed it.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::report::{Attachment, Report};
use crate::screenshots;
use crate::ui::{fill, keys, text};

/// The description, the diagnostics under a rule, then each attached log in
/// full. Logs are fenced with four backticks so a line holding three cannot
/// end the block early.
pub fn issue_body(report: &Report) -> String {
    let mut body = base_body(report);
    for attachment in &report.attachments {
        match &attachment.text {
            Some(text) => {
                let fence = fence_for(text);
                body.push_str(&format!(
                    "\n### {}\n\n{fence}\n{text}\n{fence}\n",
                    attachment.name
                ));
            }
            None => body.push_str(&format!("\n{}\n", unreadable(report, attachment))),
        }
    }
    body
}

/// [`issue_body`] with logs named rather than carried. A compose URL that long
/// is refused by the browser, so the reporter drags the named files in.
pub fn compose_body(report: &Report) -> String {
    let mut body = base_body(report);
    if !report.attachments.is_empty() {
        body.push_str(&format!(
            "\n### {}\n\n",
            text(report.lookup, keys::LOGS_HEADING)
        ));
        for attachment in &report.attachments {
            let line = match (&attachment.text, &attachment.path) {
                (Some(_), Some(path)) => fill(
                    &text(report.lookup, keys::LOGS_BY_HAND),
                    &[
                        ("log", &attachment.name),
                        ("path", &path.display().to_string()),
                    ],
                ),
                (Some(_), None) => attachment.name.clone(),
                (None, _) => unreadable(report, attachment),
            };
            body.push_str(&format!("- {line}\n"));
        }
    }
    body
}

/// The line for a log that could not be read. It names the log, never where
/// it lives: the body is public.
fn unreadable(report: &Report, attachment: &Attachment) -> String {
    fill(
        &text(report.lookup, keys::LOGS_UNREADABLE),
        &[("log", &attachment.name)],
    )
}

/// A code fence longer than any backtick run in `text`, and at least three
/// long, so no line of the log can end the block early.
fn fence_for(text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    "`".repeat((longest + 1).max(3))
}

/// The repository's new-issue page with the title, body and label pre-filled.
pub fn compose_url(repo: &str, report: &Report) -> String {
    let mut url = format!(
        "https://github.com/{repo}/issues/new?title={}&body={}",
        encode(&report.title),
        encode(&compose_body(report))
    );
    if let Some(label) = &report.label {
        url.push_str(&format!("&labels={}", encode(label)));
    }
    url
}

/// The description, then the app's diagnostics under a rule when it gave any.
fn base_body(report: &Report) -> String {
    let mut body = report.description.clone();
    if !report.diagnostics.is_empty() {
        body = format!("{body}\n\n---\n{}\n", report.diagnostics);
    }
    body.push_str(&screenshots::body_section(
        &report.screenshots,
        report.lookup,
    ));
    body
}

fn encode(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}
