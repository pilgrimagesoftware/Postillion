//! The kinds of issue the window can file, such as a bug or a feature
//! request. A kind decides the GitHub label and the fields' hints.

use super::text::{Lookup, keys, text};

/// One kind of issue an app offers. Text is the app's own, already localized.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kind {
    /// The choice's name in the window.
    pub name: String,
    /// The repository label the issue is filed under. `None` uses the
    /// context's `label`.
    pub label: Option<String>,
    /// Put before the subject in the issue title, such as `[Bug]`, so kinds
    /// stay apart where the reporter may not set labels.
    pub title_prefix: Option<String>,
    /// The subject field's hint. `None` keeps the default.
    pub subject_placeholder: Option<String>,
    /// The description field's hint. `None` keeps the default.
    pub description_placeholder: Option<String>,
    /// Whether this kind hides the log chooser: a feature request has
    /// nothing for a log to explain. Diagnostics still go with it.
    pub no_logs: bool,
}

impl Kind {
    /// The subject and description hints: the kind's own, else the app's
    /// text for the default keys.
    pub fn placeholders(&self, lookup: Option<Lookup>) -> (String, String) {
        let pick = |own: &Option<String>, key| own.clone().unwrap_or_else(|| text(lookup, key));
        (
            pick(&self.subject_placeholder, keys::SUBJECT_PLACEHOLDER),
            pick(&self.description_placeholder, keys::DESCRIPTION_PLACEHOLDER),
        )
    }
}

/// The label a report of kind `index` files under: the kind's own, else
/// `fallback`. An index past the end of `kinds` has no kind, so `fallback`.
pub fn label_for(kinds: &[Kind], index: usize, fallback: Option<&str>) -> Option<String> {
    kinds
        .get(index)
        .and_then(|kind| kind.label.as_deref())
        .or(fallback)
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds() -> Vec<Kind> {
        vec![
            Kind {
                name: "Bug".into(),
                label: Some("bug".into()),
                ..Kind::default()
            },
            Kind {
                name: "Other".into(),
                ..Kind::default()
            },
        ]
    }

    fn german(key: &str) -> Option<String> {
        (key == keys::SUBJECT_PLACEHOLDER).then(|| "Betreff".to_string())
    }

    #[test]
    fn own_placeholder_wins() {
        let kind = Kind {
            subject_placeholder: Some("What failed?".into()),
            ..Kind::default()
        };
        assert_eq!(kind.placeholders(Some(german)).0, "What failed?");
    }

    #[test]
    fn missing_placeholder_uses_host_text_then_english() {
        let (subject, description) = Kind::default().placeholders(Some(german));
        assert_eq!(subject, "Betreff");
        assert_eq!(description, text(None, keys::DESCRIPTION_PLACEHOLDER));
    }

    #[test]
    fn kind_label_wins() {
        assert_eq!(label_for(&kinds(), 0, Some("x")).as_deref(), Some("bug"));
    }

    #[test]
    fn kind_without_label_uses_fallback() {
        assert_eq!(label_for(&kinds(), 1, Some("x")).as_deref(), Some("x"));
    }

    #[test]
    fn no_kinds_uses_fallback() {
        assert_eq!(label_for(&[], 0, Some("x")).as_deref(), Some("x"));
    }

    #[test]
    fn no_label_anywhere_is_none() {
        assert_eq!(label_for(&kinds(), 1, None), None);
    }
}
