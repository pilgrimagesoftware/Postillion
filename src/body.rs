//! The issue body and the pre-filled compose URL. Both carry the same report,
//! so what reaches GitHub does not depend on which path filed it.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::logs;
use crate::report::{Attachment, Report};
use crate::screenshots;
use crate::scrub::apply_rules;
use crate::ui::{fill, keys, text};

/// GitHub refuses an issue body past 65,536 characters; the body aims for this
/// much, leaving room for the headings and fences it estimates.
const ISSUE_BODY_BUDGET: usize = 60_000;

/// The most of the description and of the diagnostics an issue body keeps.
const MAX_DESCRIPTION_CHARS: usize = 20_000;
const MAX_DIAGNOSTICS_CHARS: usize = 10_000;

/// How long the compose URL's percent-encoded body may grow before the
/// description and diagnostics are cut further. Browsers and GitHub refuse
/// URLs far past this, and encoding triples most punctuation.
const COMPOSE_URL_BUDGET: usize = 7_500;

/// What the shortest compose body still keeps of the description.
const MIN_DESCRIPTION_CHARS: usize = 200;

/// The description, the diagnostics under a rule, then each attached log in
/// full, trimmed so the whole stays within [`ISSUE_BODY_BUDGET`]. Logs are
/// fenced longer than any backtick run in them, so no line can end the block
/// early.
pub fn issue_body(report: &Report) -> String {
    let mut body = base_body(report, MAX_DESCRIPTION_CHARS, MAX_DIAGNOSTICS_CHARS);
    for attachment in &fitted_logs(report, &body) {
        match attachment.text.as_ref().filter(|text| !text.is_empty()) {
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

/// The attachments with their texts trimmed to what is left of the body
/// budget after `base` and each log's heading and fences.
fn fitted_logs(report: &Report, base: &str) -> Vec<Attachment> {
    let overhead: usize = report
        .attachments
        .iter()
        .map(|attachment| attachment.name.chars().count() + 40)
        .sum();
    let budget = ISSUE_BODY_BUDGET.saturating_sub(base.chars().count() + overhead);
    let mut attachments = report.attachments.clone();
    logs::fit(&mut attachments, budget);
    attachments
}

/// [`issue_body`] with logs named rather than carried. A compose URL that long
/// is refused by the browser, so the reporter drags the named files in.
pub fn compose_body(report: &Report) -> String {
    compose_body_with(report, MAX_DESCRIPTION_CHARS)
}

fn compose_body_with(report: &Report, description_limit: usize) -> String {
    let mut body = base_body(report, description_limit, description_limit / 2);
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
/// The description and diagnostics are cut until the encoded body fits
/// [`COMPOSE_URL_BUDGET`].
pub fn compose_url(repo: &str, report: &Report) -> String {
    let (body, _) = fitted_compose_body(report);
    let mut url = format!(
        "https://github.com/{repo}/issues/new?title={}&body={body}",
        encode(&report.title)
    );
    if let Some(label) = &report.label {
        url.push_str(&format!("&labels={}", encode(label)));
    }
    url
}

/// The whole description and diagnostics when [`compose_url`] has to cut
/// either, so the caller can hand the reporter what the URL left out.
pub fn compose_overflow(report: &Report) -> Option<String> {
    let (_, limit) = fitted_compose_body(report);
    let cut = report.description.chars().count() > limit
        || report.diagnostics.chars().count() > limit / 2;
    cut.then(|| base_body(report, usize::MAX, usize::MAX))
}

/// The encoded compose body and the description limit it took to fit.
fn fitted_compose_body(report: &Report) -> (String, usize) {
    let mut limit = MAX_DESCRIPTION_CHARS;
    let mut body = encode(&compose_body_with(report, limit));
    while body.len() > COMPOSE_URL_BUDGET && limit > MIN_DESCRIPTION_CHARS {
        limit = (limit / 2).max(MIN_DESCRIPTION_CHARS);
        body = encode(&compose_body_with(report, limit));
    }
    (body, limit)
}

/// `text` cut to `max` characters, with a note saying so when it was cut.
fn clip(report: &Report, text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}\n\n{}", self::text(report.lookup, keys::TRUNCATED))
}

/// The description, then the app's diagnostics under a rule when it gave any,
/// each cut to its limit.
fn base_body(report: &Report, description_limit: usize, diagnostics_limit: usize) -> String {
    let mut body = clip(report, &report.description, description_limit);
    if !report.diagnostics.is_empty() {
        let diagnostics = clip(report, &report.diagnostics, diagnostics_limit);
        body = format!("{body}\n\n---\n{diagnostics}\n");
    }
    // File names come from the reporter's disk, so the app's rules apply too.
    body.push_str(&apply_rules(
        &screenshots::body_section(&report.screenshots, report.lookup),
        &report.scrub_rules,
    ));
    body
}

fn encode(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}
