//! The issue body and the pre-filled compose URL. Both carry the same report,
//! so what reaches GitHub does not depend on which path filed it.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::report::Report;
use crate::screenshots;

/// The description, the diagnostics under a rule, then each attached log in full.
pub fn issue_body(report: &Report) -> String {
    let mut body = base_body(report);
    for attachment in &report.attachments {
        body.push_str(&format!(
            "\n### {}\n\n```\n{}\n```\n",
            attachment.name, attachment.text
        ));
    }
    body
}

/// [`issue_body`] with logs named rather than carried. A compose URL that long
/// is refused by the browser.
pub fn compose_body(report: &Report) -> String {
    let mut body = base_body(report);
    if !report.attachments.is_empty() {
        body.push_str("\n### Attached logs\n\n");
        for attachment in &report.attachments {
            body.push_str(&format!("- {}\n", attachment.name));
        }
    }
    body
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
