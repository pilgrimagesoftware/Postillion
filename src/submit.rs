//! Turning a report into a filed issue, or into a compose page in the browser
//! when the forge cannot file it.

use crate::body::{compose_url, issue_body};
use crate::forge::ForgeRunner;
use crate::report::{Config, Report};

/// How a submission ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Filed through the forge, at this URL.
    Filed(String),
    /// The forge was ready but filing failed, with its reason.
    FileFailed(String),
    /// The forge was not ready and the compose page opened in the browser.
    BrowserReady,
    /// The forge was not ready and the browser could not be opened.
    BrowserFailed,
    /// The forge was not ready and the app disabled the browser fallback.
    Unavailable,
}

/// Files `report` through `runner` when it is ready, otherwise opens the
/// compose page with `open_url` unless the config disables the fallback.
pub fn submit(
    config: &Config, report: &Report, runner: &impl ForgeRunner, open_url: impl Fn(&str) -> bool,
    home: Option<&str>,
) -> Outcome {
    let mut report = report.clone();
    report.scrub_rules.extend_from_slice(&config.scrub_rules);
    let report = report.prepared(&config.features, home);
    if runner.ready() {
        return match runner.create_issue(
            &config.repo,
            &report.title,
            &issue_body(&report),
            report.label.as_deref(),
        ) {
            Ok(url) => Outcome::Filed(url),
            Err(reason) => Outcome::FileFailed(reason),
        };
    }
    if !config.features.browser_fallback {
        return Outcome::Unavailable;
    }
    if open_url(&compose_url(&config.repo, &report)) {
        Outcome::BrowserReady
    } else {
        Outcome::BrowserFailed
    }
}
