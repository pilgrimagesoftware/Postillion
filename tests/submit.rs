use std::cell::RefCell;

use postillion::{Attachment, Config, Features, ForgeRunner, Outcome, Report, submit};

struct FakeForge {
    ready: bool,
    result: Result<String, String>,
    filed: RefCell<Vec<(String, String)>>,
}

impl FakeForge {
    fn new(ready: bool, result: Result<String, String>) -> Self {
        Self {
            ready,
            result,
            filed: RefCell::new(Vec::new()),
        }
    }
}

impl ForgeRunner for FakeForge {
    fn ready(&self) -> bool {
        self.ready
    }

    fn create_issue(
        &self, repo: &str, _title: &str, body: &str, _label: Option<&str>,
    ) -> Result<String, String> {
        self.filed
            .borrow_mut()
            .push((repo.to_string(), body.to_string()));
        self.result.clone()
    }
}

fn report() -> Report {
    Report {
        title: " Crash on start ".to_string(),
        description: "It crashed.".to_string(),
        label: Some("bug".to_string()),
        diagnostics: "os: macOS".to_string(),
        attachments: vec![Attachment {
            name: "app.log".to_string(),
            text: Some("token=supersecretvalue".to_string()),
            path: None,
        }],
        ..Report::default()
    }
}

fn config(features: Features) -> Config {
    Config {
        repo: "pilgrimagesoftware/Fernrohr-App".to_string(),
        features,
        scrub_rules: Vec::new(),
    }
}

#[test]
fn files_through_forge_when_ready() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let outcome = submit(
        &config(Features::default()),
        &report(),
        &forge,
        |_| false,
        None,
    );
    assert_eq!(
        outcome,
        Outcome::Filed("https://github.com/o/r/issues/1".to_string())
    );
}

#[test]
fn reports_forge_failure_without_browser_fallback() {
    let forge = FakeForge::new(true, Err("rate limited".to_string()));
    let outcome = submit(
        &config(Features::default()),
        &report(),
        &forge,
        |_| true,
        None,
    );
    assert_eq!(outcome, Outcome::FileFailed("rate limited".to_string()));
}

#[test]
fn opens_browser_when_forge_not_ready() {
    let forge = FakeForge::new(false, Ok(String::new()));
    let outcome = submit(
        &config(Features::default()),
        &report(),
        &forge,
        |_| true,
        None,
    );
    assert_eq!(outcome, Outcome::BrowserReady);
}

#[test]
fn reports_browser_failure() {
    let forge = FakeForge::new(false, Ok(String::new()));
    let outcome = submit(
        &config(Features::default()),
        &report(),
        &forge,
        |_| false,
        None,
    );
    assert_eq!(outcome, Outcome::BrowserFailed);
}

#[test]
fn unavailable_when_browser_fallback_disabled() {
    let forge = FakeForge::new(false, Ok(String::new()));
    let features = Features {
        browser_fallback: false,
        ..Features::default()
    };
    let outcome = submit(&config(features), &report(), &forge, |_| true, None);
    assert_eq!(outcome, Outcome::Unavailable);
}

#[test]
fn filed_body_scrubs_logs() {
    let forge = FakeForge::new(true, Ok("url".to_string()));
    submit(
        &config(Features::default()),
        &report(),
        &forge,
        |_| false,
        None,
    );
    let filed = forge.filed.borrow();
    assert!(filed[0].1.contains("token=<redacted>"));
    assert!(!filed[0].1.contains("supersecretvalue"));
}

#[test]
fn disabled_logs_are_not_filed() {
    let forge = FakeForge::new(true, Ok("url".to_string()));
    let features = Features {
        logs: false,
        ..Features::default()
    };
    submit(&config(features), &report(), &forge, |_| false, None);
    assert!(!forge.filed.borrow()[0].1.contains("app.log"));
}

#[test]
fn disabled_diagnostics_are_not_filed() {
    let forge = FakeForge::new(true, Ok("url".to_string()));
    let features = Features {
        diagnostics: false,
        ..Features::default()
    };
    submit(&config(features), &report(), &forge, |_| false, None);
    assert!(!forge.filed.borrow()[0].1.contains("os: macOS"));
}

#[test]
fn browser_url_carries_title_and_label() {
    let forge = FakeForge::new(false, Ok(String::new()));
    let urls = RefCell::new(Vec::new());
    submit(
        &config(Features::default()),
        &report(),
        &forge,
        |url| {
            urls.borrow_mut().push(url.to_string());
            true
        },
        None,
    );
    let url = &urls.borrow()[0];
    assert!(url.starts_with(
        "https://github.com/pilgrimagesoftware/Fernrohr-App/issues/new?title=Crash%20on%20start"
    ));
    assert!(url.ends_with("&labels=bug"));
}

#[test]
fn screenshots_are_named_in_the_body_without_their_directory() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let report = Report {
        screenshots: vec!["/Users/ann/Desktop/shot.png".into()],
        ..report()
    };
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |_| false,
        None,
    );
    let body = forge.filed.borrow()[0].1.clone();
    assert!(body.contains("- `shot.png`"));
    assert!(!body.contains("/Users/ann"));
}

#[test]
fn screenshots_feature_off_drops_them() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let report = Report {
        screenshots: vec!["/a/shot.png".into()],
        ..report()
    };
    let features = Features {
        screenshots: false,
        ..Features::default()
    };
    submit(&config(features), &report, &forge, |_| false, None);
    let body = forge.filed.borrow()[0].1.clone();
    assert!(!body.contains("shot.png"));
    assert!(!body.contains("### Screenshots"));
}

#[test]
fn a_headless_screenshot_list_is_filtered_and_capped() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let mut shots: Vec<std::path::PathBuf> = vec!["/a/run.exe".into(), "/a/noext".into()];
    shots.extend((0..9).map(|n| std::path::PathBuf::from(format!("/b/{n}.png"))));
    let report = Report {
        screenshots: shots,
        ..report()
    };
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |_| false,
        None,
    );
    let body = forge.filed.borrow()[0].1.clone();
    assert!(!body.contains("run.exe") && !body.contains("noext"));
    assert_eq!(body.matches("- `").count(), 5);
}

#[test]
fn an_unreadable_log_is_said_so_without_its_path() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let report = Report {
        attachments: vec![Attachment {
            name: "App".into(),
            text: None,
            path: Some("/Users/ann/Library/app.log".into()),
        }],
        ..report()
    };
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |_| false,
        Some("/Users/ann"),
    );
    let body = forge.filed.borrow()[0].1.clone();
    assert!(body.contains("App could not be read."));
    assert!(!body.contains("Library") && !body.contains("/Users/ann"));
}

#[test]
fn the_browser_fallback_names_copies_not_log_text() {
    let forge = FakeForge::new(false, Err(String::new()));
    let opened = RefCell::new(String::new());
    let report = Report {
        attachments: vec![Attachment {
            name: "App".into(),
            text: Some("secretline".into()),
            path: Some("/tmp/copies/app.log".into()),
        }],
        ..report()
    };
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |url| {
            *opened.borrow_mut() = url.to_string();
            true
        },
        None,
    );
    let url = opened.borrow().clone();
    assert!(url.contains("attach%20%2Ftmp%2Fcopies%2Fapp%2Elog"));
    assert!(!url.contains("secretline"));
}

#[test]
fn a_log_holding_three_backticks_cannot_end_its_block() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let report = Report {
        attachments: vec![Attachment {
            name: "App".into(),
            text: Some("```\nboom".into()),
            path: None,
        }],
        ..report()
    };
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |_| false,
        None,
    );
    assert!(forge.filed.borrow()[0].1.contains("````\n```\nboom\n````"));
}

#[test]
fn a_log_with_a_long_backtick_run_cannot_end_its_block() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let report = Report {
        attachments: vec![Attachment {
            name: "App".into(),
            text: Some("`````\nboom".into()),
            path: None,
        }],
        ..report()
    };
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |_| false,
        None,
    );
    let body = forge.filed.borrow()[0].1.clone();
    assert!(body.contains("``````\n`````\nboom\n``````"));
}

fn long_report(description: usize, log_bytes: usize, logs: usize) -> Report {
    let log = |n: usize| Attachment {
        name: format!("log {n}"),
        text: Some(format!("{}\n", "line of log text".repeat(1000)).repeat(log_bytes / 17_000)),
        path: None,
    };
    Report {
        description: "d".repeat(description),
        attachments: (0..logs).map(log).collect(),
        ..report()
    }
}

#[test]
fn a_long_description_is_cut_with_a_note_and_the_body_stays_in_budget() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let report = long_report(100_000, 24_000, 3);
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |_| false,
        None,
    );
    let body = forge.filed.borrow()[0].1.clone();
    assert!(body.contains("[Truncated: too long for an issue.]"));
    assert!(body.chars().count() <= 65_536);
}

#[test]
fn the_compose_url_stays_short_however_long_the_report() {
    let forge = FakeForge::new(false, Err(String::new()));
    let opened = RefCell::new(String::new());
    let report = long_report(100_000, 0, 0);
    submit(
        &config(Features::default()),
        &report,
        &forge,
        |url| {
            *opened.borrow_mut() = url.to_string();
            true
        },
        None,
    );
    assert!(opened.borrow().len() < 8_500, "{}", opened.borrow().len());
}

#[test]
fn a_short_report_is_not_cut() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    submit(
        &config(Features::default()),
        &report(),
        &forge,
        |_| false,
        None,
    );
    assert!(!forge.filed.borrow()[0].1.contains("Truncated"));
}

#[test]
fn filed_body_applies_the_configs_scrub_rules() {
    let forge = FakeForge::new(true, Ok("https://github.com/o/r/issues/1".to_string()));
    let mut config = config(Features::default());
    config.scrub_rules = vec![postillion::ScrubRule::new("crashed", "<gone>").unwrap()];

    submit(&config, &report(), &forge, |_| true, None);

    assert!(forge.filed.borrow()[0].1.contains("It <gone>."));
}

#[test]
fn a_cut_compose_url_hands_back_the_full_text() {
    let mut long = report();
    long.description = "word ".repeat(5_000);
    let full = postillion::body::compose_overflow(&long).expect("too long for a URL");
    assert!(full.contains(&long.description));
    assert_eq!(postillion::body::compose_overflow(&report()), None);
}
