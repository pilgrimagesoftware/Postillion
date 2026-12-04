//! A host's own secrets must not reach any public part of a report.

use postillion::body::{compose_url, issue_body};
use postillion::logs::{self, LogSource};
use postillion::{Attachment, Config, Report, ScrubRule};

const SECRET: &str = "knt_0123456789abcdefABCDEF";

fn rules() -> Vec<ScrubRule> {
    vec![ScrubRule::new(r"knt_[A-Za-z0-9_-]{16,}", "<credential>").unwrap()]
}

#[test]
fn a_host_rule_reaches_every_part_of_the_body_and_compose_url() {
    let text = format!("env TOKEN_{SECRET} set\nvalue {SECRET}");
    let report = Report {
        title: text.clone(),
        description: text.clone(),
        diagnostics: text.clone(),
        attachments: vec![Attachment {
            name: "app.log".into(),
            text: Some(text),
            path: None,
        }],
        screenshots: vec![format!("/tmp/{SECRET}.png").into()],
        scrub_rules: rules(),
        ..Report::default()
    };
    let features = Config::new("o/r").unwrap().features;
    let report = report.prepared(&features, None);

    for public in [
        report.title.clone(),
        issue_body(&report),
        compose_url("o/r", &report),
    ] {
        assert!(!public.contains("0123456789abcdef"), "{public}");
    }
}

#[test]
fn a_host_rule_reaches_a_log_as_read_and_as_copied() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mcp.log");
    std::fs::write(&path, format!("Authorization: {SECRET}\nraw {SECRET}\n")).unwrap();
    let source = LogSource {
        name: "MCP".into(),
        copy_name: "mcp.log".into(),
        path: Some(path),
    };

    let attachments = logs::read_all(&[source], None, &rules());
    let copies = logs::write_copies(&attachments, &["mcp.log".into()]);
    let copy = std::fs::read_to_string(copies[0].path.as_ref().unwrap()).unwrap();

    assert!(copy.contains("raw <credential>"), "{copy}");
    assert!(!copy.contains(SECRET), "{copy}");
}

#[test]
fn a_bad_pattern_is_an_error() {
    assert!(ScrubRule::new("(", "x").is_err());
}
