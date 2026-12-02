use postillion::scrub::scrub;

#[test]
fn scrub_table() {
    let cases = [
        (
            "Authorization: Bearer abcdefghijklmnop",
            "Authorization: <redacted>",
        ),
        ("token=supersecretvalue", "token=<redacted>"),
        (
            "https://user:hunter2@example.com/x",
            "https://<redacted>@example.com/x",
        ),
        (
            "key ghp_abcdefghijklmnopqrstuvwxyz0123",
            "key <github-token>",
        ),
        ("mail ann@example.com", "mail <email>"),
        ("git@github.com:org/repo.git", "git@github.com:org/repo.git"),
        ("mcp-session-id: 1234abcd", "mcp-session-id: <redacted>"),
        (
            "[12345678-1234-1234-1234-123456789abc] -> ping",
            "[<session>] -> ping",
        ),
        (
            "tools/call read_file {\"path\":\"/secret\"}",
            "tools/call read_file <redacted>",
        ),
        ("opened /Users/ann/project", "opened ~/project"),
        ("plain line", "plain line"),
    ];
    for (input, expected) in cases {
        assert_eq!(scrub(input, Some("/Users/ann")), expected, "input: {input}");
    }
}

#[test]
fn home_matches_whole_path_component_only() {
    assert_eq!(scrub("/Users/anna/x", Some("/Users/ann")), "/Users/anna/x");
}

#[test]
fn empty_home_leaves_paths_alone() {
    assert_eq!(scrub("/Users/ann/x", Some("")), "/Users/ann/x");
}
