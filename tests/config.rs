use postillion::{Config, ConfigError, Features};

#[test]
fn accepts_owner_and_name() {
    assert!(Config::new("pilgrimagesoftware/Fernrohr-App").is_ok());
}

#[test]
fn rejects_malformed_repo() {
    let cases = [
        "",
        "owner",
        "a/b/c",
        "owner/",
        "/name",
        "own er/name",
        "owner/na$me",
    ];
    for repo in cases {
        assert_eq!(
            Config::new(repo),
            Err(ConfigError::InvalidRepo(repo.to_string())),
            "repo: {repo:?}"
        );
    }
}

#[test]
fn every_feature_defaults_on() {
    let features = Features::default();
    assert!(features.diagnostics && features.logs && features.browser_fallback);
}
