//! Removes what must not be published from log text before a report attaches
//! it.
//!
//! An attached log goes into a public GitHub issue, and much of an application
//! log comes from child processes and libraries that write their own stderr.
//! The scrub runs on every attached line, whoever wrote it.
//!
//! It removes, line by line:
//!
//! - the argument values of a `tools/call` line, keeping the tool name;
//! - session ids, `Mcp-Session-Id` values included;
//! - credentials: auth headers, bearer tokens, `key=`/`token=`-style values,
//!   GitHub, Anthropic, OpenAI, Slack and AWS key formats, and passwords in
//!   URLs;
//! - email addresses, except `git@` remote hosts;
//! - the home directory, which becomes `~`.
//!
//! An app adds its own [`ScrubRule`]s for secrets only it knows the shape of.
//!
//! The scrub errs towards removing too much. A reader can ask for a detail;
//! nobody can take a published token back.

use std::sync::LazyLock;

use regex::{Captures, Regex};

const REDACTED: &str = "<redacted>";

struct Rule {
    pattern: Regex,
    replacement: &'static str,
}

impl Rule {
    fn new(pattern: &str, replacement: &'static str) -> Self {
        Self {
            pattern: Regex::new(pattern).expect("scrub patterns are fixed and valid"),
            replacement,
        }
    }
}

static TOOL_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<lead>.*?)\btools/call (?P<name>[\w.:-]+) (?P<args>[\[{].*)$")
        .expect("the tool-call pattern is fixed and valid")
});

static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?P<local>[A-Za-z0-9._%+-]+)@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b")
        .expect("the email pattern is fixed and valid")
});

// Ordered: credentials inside a larger value go first, so a broader later rule
// cannot leave half of one behind.
static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule::new(
            r"(?P<scheme>://)[^/\s:@]+:[^/\s@]+@",
            "${scheme}<redacted>@",
        ),
        Rule::new(
            r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})",
            "<github-token>",
        ),
        Rule::new(r"\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{20,}", "<api-key>"),
        Rule::new(r"\bxox[abprs]-[A-Za-z0-9-]{10,}", "<api-key>"),
        Rule::new(r"\bA(?:KIA|SIA)[0-9A-Z]{16}\b", "<api-key>"),
        Rule::new(
            r#"(?i)(?P<name>\b(?:proxy-)?authorization|\bx-api-key|\bapi[_-]?key|\baccess[_-]?token|\brefresh[_-]?token|\bauth[_-]?token|\bid[_-]?token|\bclient[_-]?secret|\bsecret|\bpassword|\bpasswd|\btoken)(?P<sep>"?\s*[:=]\s*"?)(?:(?:bearer|basic|token)\s+)?[^\s"',;}&]+"#,
            "${name}${sep}<redacted>",
        ),
        Rule::new(
            r"(?i)\bbearer\s+[A-Za-z0-9._~+/=-]{8,}",
            "Bearer <redacted>",
        ),
        Rule::new(
            r#"(?i)(?P<name>\bmcp-session-id|\bsession_?id)(?P<sep>"?\s*[:=]\s*"?)[^\s"',;}&]+"#,
            "${name}${sep}<redacted>",
        ),
        Rule::new(
            r"\[[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\]",
            "[<session>]",
        ),
    ]
});

/// A pattern of the app's own to remove, such as the format of a token it
/// issues. Applied line by line.
///
/// ```
/// use postillion::ScrubRule;
/// use postillion::scrub::scrub_with;
///
/// let rule = ScrubRule::new(r"acme_[A-Za-z0-9]{16,}", "<acme-token>")?;
/// let out = scrub_with("using acme_0123456789abcdef", None, &[rule]);
/// assert_eq!(out, "using <acme-token>");
/// # Ok::<(), regex::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct ScrubRule {
    pattern: Regex,
    replacement: String,
}

impl ScrubRule {
    /// Replaces each match of `pattern` with `replacement`, which may name
    /// capture groups as `${name}`.
    pub fn new(pattern: &str, replacement: impl Into<String>) -> Result<Self, regex::Error> {
        Ok(Self {
            pattern: Regex::new(pattern)?,
            replacement: replacement.into(),
        })
    }
}

impl PartialEq for ScrubRule {
    fn eq(&self, other: &Self) -> bool {
        self.pattern.as_str() == other.pattern.as_str() && self.replacement == other.replacement
    }
}

impl Eq for ScrubRule {}

/// `text` with only the app's `rules` applied, for what the reporter typed.
pub(crate) fn apply_rules(text: &str, rules: &[ScrubRule]) -> String {
    text.split('\n')
        .map(|line| {
            rules.iter().fold(line.to_string(), |line, rule| {
                rule.pattern
                    .replace_all(&line, rule.replacement.as_str())
                    .into_owned()
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// [`scrub`] with the app's `rules` applied first, so a built-in rule cannot
/// eat part of a secret and leave the rest unrecognizable.
pub fn scrub_with(log: &str, home: Option<&str>, rules: &[ScrubRule]) -> String {
    scrub(&apply_rules(log, rules), home)
}

/// Returns `log` with every rule in the module applied. `home` is written as
/// `~`.
pub fn scrub(log: &str, home: Option<&str>) -> String {
    let home = home.and_then(home_pattern);
    log.split('\n')
        .map(|line| scrub_line(line, home.as_ref()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn scrub_line(line: &str, home: Option<&Regex>) -> String {
    let mut line = without_tool_arguments(line);
    for rule in RULES.iter() {
        line = rule
            .pattern
            .replace_all(&line, rule.replacement)
            .into_owned();
    }
    line = EMAIL
        .replace_all(&line, |captures: &Captures<'_>| {
            if &captures["local"] == "git" {
                captures[0].to_owned()
            } else {
                "<email>".to_owned()
            }
        })
        .into_owned();
    match home {
        Some(home) => home.replace_all(&line, "~${end}").into_owned(),
        None => line,
    }
}

/// Drops the arguments of a `tools/call` line, keeping the tool name.
fn without_tool_arguments(line: &str) -> String {
    match TOOL_CALL.captures(line) {
        Some(captures) => format!(
            "{}tools/call {} {REDACTED}",
            &captures["lead"], &captures["name"]
        ),
        None => line.to_owned(),
    }
}

/// Matches `home` as a whole leading run of path components. `None` for an
/// empty home, which would match everywhere.
fn home_pattern(home: &str) -> Option<Regex> {
    let home = home.trim_end_matches('/');
    if home.is_empty() {
        return None;
    }
    Regex::new(&format!(r"{}(?P<end>/|\b|$)", regex::escape(home))).ok()
}
