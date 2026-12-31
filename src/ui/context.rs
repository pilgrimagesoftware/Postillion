//! What an app hands the Report Issue window.

use std::path::Path;

use super::kind::{Kind, label_for};
use super::text::Lookup;
use crate::logs::LogSource;
use crate::report::{Config, Report};

/// One diagnostics line, such as the app's version or platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub label: String,
    pub value: String,
}

/// Everything the window needs from the app. `gh_path` runs off the UI thread
/// and returns the `PATH` that holds `gh`.
#[derive(Clone)]
pub struct ReportContext {
    pub config: Config,
    pub diagnostics: Vec<Diagnostic>,
    /// The label every report files under, unless its kind has its own.
    pub label: Option<String>,
    /// The kinds of issue to offer. Fewer than two shows no chooser.
    pub kinds: Vec<Kind>,
    /// The logs the reporter may attach. Empty shows no log chooser.
    pub logs: Vec<LogSource>,
    pub gh_path: fn() -> String,
    /// The app's text for each key in [`keys`](super::keys); `None` keeps the
    /// English defaults.
    pub lookup: Option<Lookup>,
    /// Shows a file in the platform's file manager, returning whether it
    /// could. `None` when the app has no way to; screenshots are then named
    /// in the issue and the reporter attaches them by hand.
    pub reveal: Option<fn(&Path) -> bool>,
    /// Opens a URL in the browser, returning whether it could; the window
    /// stays open when it couldn't. `None` uses gpui's opener, which can't
    /// report failure.
    pub open_url: Option<fn(&str) -> bool>,
}

/// The diagnostics as the markdown appended to an issue body.
pub fn diagnostics_markdown(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| format!("**{}:** {}\n", diagnostic.label, diagnostic.value))
        .collect()
}

impl ReportContext {
    /// The hints for report kind `index`; the defaults when the context has
    /// no such kind.
    pub fn placeholders(&self, index: usize) -> (String, String) {
        match self.kinds.get(index) {
            Some(kind) => kind.placeholders(self.lookup),
            None => Kind::default().placeholders(self.lookup),
        }
    }

    /// Whether report kind `index` offers the log chooser.
    pub fn offers_logs(&self, index: usize) -> bool {
        self.config.features.logs
            && !self.logs.is_empty()
            && !self.kinds.get(index).is_some_and(|kind| kind.no_logs)
    }

    /// The report the window files for `subject` and `description` of kind
    /// `index`, before scrubbing.
    pub fn report(&self, subject: String, description: String, index: usize) -> Report {
        let prefix = self
            .kinds
            .get(index)
            .and_then(|kind| kind.title_prefix.as_deref());
        Report {
            title: match prefix {
                Some(prefix) => format!("{prefix} {}", subject.trim()),
                None => subject,
            },
            description,
            label: label_for(&self.kinds, index, self.label.as_deref()),
            diagnostics: diagnostics_markdown(&self.diagnostics),
            attachments: Vec::new(),
            screenshots: Vec::new(),
            lookup: self.lookup,
            scrub_rules: self.config.scrub_rules.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::compose_url;
    use crate::ui::Kind;

    fn context(kinds: Vec<Kind>, label: Option<&str>) -> ReportContext {
        ReportContext {
            config: Config::new("o/r").unwrap(),
            diagnostics: vec![],
            label: label.map(str::to_string),
            kinds,
            logs: vec![],
            gh_path: String::new,
            lookup: None,
            reveal: None,
            open_url: None,
        }
    }

    fn kinds() -> Vec<Kind> {
        ["bug", "enhancement"]
            .map(|label| Kind {
                name: label.into(),
                label: Some(label.into()),
                subject_placeholder: Some(format!("{label} subject")),
                ..Kind::default()
            })
            .to_vec()
    }

    #[test]
    fn chosen_kind_label_reaches_report_and_compose_url() {
        let context = context(kinds(), Some("fallback"));
        let report = context.report("t".into(), "d".into(), 1);
        assert_eq!(report.label.as_deref(), Some("enhancement"));
        assert!(compose_url("o/r", &report).ends_with("&labels=enhancement"));
    }

    #[test]
    fn logs_are_offered_unless_the_kind_hides_them_or_there_are_none() {
        let mut kinds = kinds();
        kinds[1].no_logs = true;
        let mut context = context(kinds, None);
        assert!(!context.offers_logs(0));
        context.logs = vec![LogSource {
            name: "App".into(),
            copy_name: "app.log".into(),
            path: None,
        }];
        assert!(context.offers_logs(0));
        assert!(!context.offers_logs(1));
    }

    #[test]
    fn no_kinds_files_under_context_label() {
        let report = context(vec![], Some("bug")).report("t".into(), "d".into(), 0);
        assert_eq!(report.label.as_deref(), Some("bug"));
    }

    #[test]
    fn kind_prefix_leads_the_title_and_compose_url() {
        let mut kinds = kinds();
        kinds[0].title_prefix = Some("[Bug]".into());
        let context = context(kinds, None);
        let report = context.report(" t ".into(), "d".into(), 0);
        assert_eq!(report.title, "[Bug] t");
        assert!(compose_url("o/r", &report).contains("title=%5BBug%5D%20t&"));
        assert_eq!(context.report("t".into(), "d".into(), 1).title, "t");
    }

    #[test]
    fn no_kind_leaves_the_title_alone() {
        let report = context(vec![], None).report("t".into(), "d".into(), 0);
        assert_eq!(report.title, "t");
    }

    #[test]
    fn first_kind_placeholders_apply_from_the_start() {
        assert_eq!(context(kinds(), None).placeholders(0).0, "bug subject");
    }

    #[test]
    fn no_kinds_use_default_placeholders() {
        assert_eq!(context(vec![], None).placeholders(0).0, "Subject");
    }
}
