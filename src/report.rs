//! What a report carries, and the per-app switches that decide what it keeps.

use std::path::PathBuf;

use crate::screenshots;
use crate::scrub::{ScrubRule, apply_rules, scrub_with};
use crate::text::Lookup;

/// A log the reporter chose to attach, already read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    /// The log's tail, or `None` when it could not be read: it may simply not
    /// have been written yet, and the report says so.
    pub text: Option<String>,
    /// The path of a scrubbed copy only; never the source log. `logs::read`
    /// leaves it `None` and `logs::write_copies` fills it in.
    pub path: Option<PathBuf>,
}

/// The features an app turns on. Every one is on by default and opt-out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Features {
    pub diagnostics: bool,
    pub logs: bool,
    pub browser_fallback: bool,
    pub screenshots: bool,
}

impl Default for Features {
    fn default() -> Self {
        Self {
            diagnostics: true,
            logs: true,
            browser_fallback: true,
            screenshots: true,
        }
    }
}

/// Where reports go and which features the app exposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub repo: String,
    pub features: Features,
    /// Secrets of the app's own, removed from the report and every log on top
    /// of the built-in [scrub](crate::scrub).
    pub scrub_rules: Vec<ScrubRule>,
}

/// Why a [`Config`] was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    InvalidRepo(String),
}

impl Config {
    /// A config for `repo`, written as `owner/name`, with every feature on.
    pub fn new(repo: &str) -> Result<Self, ConfigError> {
        if !is_repo_slug(repo) {
            return Err(ConfigError::InvalidRepo(repo.to_string()));
        }
        Ok(Self {
            repo: repo.to_string(),
            features: Features::default(),
            scrub_rules: Vec::new(),
        })
    }
}

fn is_repo_slug(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let valid = |part: Option<&str>| {
        part.is_some_and(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
    };
    valid(parts.next()) && valid(parts.next()) && parts.next().is_none()
}

/// A report as the user filled it in.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub title: String,
    pub description: String,
    pub label: Option<String>,
    pub diagnostics: String,
    pub attachments: Vec<Attachment>,
    /// Screenshots the reporter will add by hand; named in the body, never read.
    pub screenshots: Vec<PathBuf>,
    /// The app's text lookup, for the headings the body writes.
    pub lookup: Option<Lookup>,
    /// [`Config::scrub_rules`]; [`submit`](crate::submit()) and the window
    /// fill it in.
    pub scrub_rules: Vec<ScrubRule>,
}

impl Report {
    /// Drops what `features` disables and scrubs what remains, so nothing
    /// reaches the forge or the browser unscrubbed.
    pub fn prepared(&self, features: &Features, home: Option<&str>) -> Self {
        let rules = &self.scrub_rules;
        let diagnostics = if features.diagnostics {
            scrub_with(&self.diagnostics, home, rules)
        } else {
            String::new()
        };
        let attachments = if features.logs {
            self.attachments
                .iter()
                .map(|attachment| Attachment {
                    text: attachment
                        .text
                        .as_deref()
                        .map(|text| scrub_with(text, home, rules)),
                    path: attachment.path.as_ref().map(|path| {
                        PathBuf::from(scrub_with(&path.to_string_lossy(), home, rules))
                    }),
                    name: attachment.name.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            title: apply_rules(self.title.trim(), rules),
            description: apply_rules(self.description.trim(), rules),
            label: self.label.clone(),
            diagnostics,
            attachments,
            screenshots: if features.screenshots {
                screenshots::filter(&self.screenshots)
            } else {
                Vec::new()
            },
            lookup: self.lookup,
            scrub_rules: self.scrub_rules.clone(),
        }
    }
}
