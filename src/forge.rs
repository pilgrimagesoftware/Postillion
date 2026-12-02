//! Filing an issue through the GitHub CLI. Each call blocks on a child process,
//! so callers run it off the UI thread.

use std::io::Write as _;
use std::process::{Command, Stdio};

/// What submission needs from the forge. A fake implements it in tests.
pub trait ForgeRunner {
    /// Whether the forge can file an issue right now.
    fn ready(&self) -> bool;
    /// Files an issue and returns its URL, or the forge's reason for failing.
    fn create_issue(
        &self, repo: &str, title: &str, body: &str, label: Option<&str>,
    ) -> Result<String, String>;
}

/// Files through `gh`, searching `path` for the binary.
pub struct GhRunner {
    path: String,
}

impl GhRunner {
    /// A runner that looks for `gh` on `path`, a `PATH`-style list.
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    fn command(&self) -> Command {
        let mut command = Command::new("gh");
        command.env("PATH", &self.path);
        command
    }
}

impl ForgeRunner for GhRunner {
    fn ready(&self) -> bool {
        self.command()
            .args(["auth", "status", "--hostname", "github.com"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn create_issue(
        &self, repo: &str, title: &str, body: &str, label: Option<&str>,
    ) -> Result<String, String> {
        let mut args = vec![
            "issue",
            "create",
            "--repo",
            repo,
            "--title",
            title,
            "--body-file",
            "-",
        ];
        if let Some(label) = label {
            args.extend(["--label", label]);
        }
        let mut child = self
            .command()
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("couldn't run gh: {error}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(body.as_bytes())
                .map_err(|error| format!("couldn't send the report to gh: {error}"))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| format!("gh didn't finish: {error}"))?;
        if !output.status.success() {
            return Err(failure_reason(&output.stderr, output.status));
        }
        url_from_stdout(&output.stdout)
    }
}

fn failure_reason(stderr: &[u8], status: std::process::ExitStatus) -> String {
    let reason = String::from_utf8_lossy(stderr);
    let reason = reason.trim();
    if reason.is_empty() {
        format!("gh exited with {status}")
    } else {
        reason.to_string()
    }
}

/// `gh issue create` ends its output with the new issue's URL.
fn url_from_stdout(stdout: &[u8]) -> Result<String, String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .map(str::trim)
        .rfind(|line| line.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| "gh didn't say where it filed the issue".to_string())
}
