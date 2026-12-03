//! The kinds of issue the dialog can file, such as a bug or a feature
//! request. A kind decides the GitHub label and the fields' hints.

/// One kind of issue an app offers. Text is the app's own, already localized.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kind {
    /// The choice's name in the dialog.
    pub name: String,
    /// The repository label the issue is filed under. `None` uses the
    /// context's `label`.
    pub label: Option<String>,
    /// The subject field's hint. `None` keeps the default.
    pub subject_placeholder: Option<String>,
    /// The description field's hint. `None` keeps the default.
    pub description_placeholder: Option<String>,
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
