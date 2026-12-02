//! The issue body and the pre-filled compose URL. Both carry the same report,
//! so what reaches GitHub does not depend on which path filed it.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::report::Report;

/// The description, the diagnostics fenced so GitHub keeps their lines, then
/// each attached log in full.
pub fn issue_body(report: &Report) -> String {
    let mut body = format!(
        "{}\n\n### Diagnostics\n\n```\n{}\n```\n",
        report.description, report.diagnostics
    );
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
    let mut body = format!(
        "{}\n\n### Diagnostics\n\n```\n{}\n```\n",
        report.description, report.diagnostics
    );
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

fn encode(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}
