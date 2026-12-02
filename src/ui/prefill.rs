//! The subject and description a dialog opens with, so a failed action's
//! error reaches the report without copying it there.

/// How many characters of the message's first line the subject keeps.
const SUBJECT_LIMIT: usize = 80;

/// Fields the dialog opens with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prefill {
    pub subject: String,
    pub description: String,
}

impl Prefill {
    /// A report of `message` with its technical `detail`. The subject is the
    /// message's first line, cut to [`SUBJECT_LIMIT`] characters.
    pub fn of(message: &str, detail: Option<&str>) -> Self {
        let first_line = message.lines().next().unwrap_or_default().trim();
        let subject = match first_line.char_indices().nth(SUBJECT_LIMIT) {
            Some((cut, _)) => format!("{}\u{2026}", &first_line[..cut]),
            None => first_line.to_string(),
        };
        let description = match detail {
            Some(detail) => format!("{message}\n\n```\n{detail}\n```\n"),
            None => format!("{message}\n"),
        };
        Self {
            subject,
            description,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Prefill;

    #[test]
    fn subject_is_first_line_trimmed() {
        assert_eq!(Prefill::of("  Boom  \nmore", None).subject, "Boom");
    }

    #[test]
    fn long_subject_is_cut_with_ellipsis() {
        let subject = Prefill::of(&"a".repeat(200), None).subject;
        assert_eq!(subject.chars().count(), 81);
    }

    #[test]
    fn detail_is_fenced_in_description() {
        let description = Prefill::of("Failed", Some("code 7")).description;
        assert_eq!(description, "Failed\n\n```\ncode 7\n```\n");
    }

    #[test]
    fn no_detail_leaves_message_only() {
        assert_eq!(Prefill::of("Failed", None).description, "Failed\n");
    }
}
