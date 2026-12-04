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

    /// When `gh` exits 1 blaming the label, the issue is filed once more
    /// without it. Any other failure may have created the issue, so it is
    /// not retried. GitHub can also drop a label silently, which succeeds.
    fn create_issue(
        &self, repo: &str, title: &str, body: &str, label: Option<&str>,
    ) -> Result<String, String> {
        match self.file(repo, title, body, label) {
            Ok(url) => Ok(url),
            Err(Failure::Label(first)) if label.is_some() => self
                .file(repo, title, body, None)
                .map_err(|(Failure::Label(next) | Failure::Other(next))| {
                    format!("{first}; without the label: {next}")
                }),
            Err(Failure::Label(reason) | Failure::Other(reason)) => Err(reason),
        }
    }
}

/// Why filing failed. Only a label refusal is safe to retry: after anything
/// else the issue may already exist.
enum Failure {
    Label(String),
    Other(String),
}

impl GhRunner {
    fn file(
        &self, repo: &str, title: &str, body: &str, label: Option<&str>,
    ) -> Result<String, Failure> {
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
            .map_err(|error| Failure::Other(format!("couldn't run gh: {error}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(body.as_bytes()).map_err(|error| {
                Failure::Other(format!("couldn't send the report to gh: {error}"))
            })?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| Failure::Other(format!("gh didn't finish: {error}")))?;
        if !output.status.success() {
            let reason = failure_reason(&output.stderr, output.status);
            let blames_label = output.status.code() == Some(1)
                && String::from_utf8_lossy(&output.stderr)
                    .to_ascii_lowercase()
                    .contains("label");
            return Err(if blames_label {
                Failure::Label(reason)
            } else {
                Failure::Other(reason)
            });
        }
        url_from_stdout(&output.stdout).map_err(Failure::Other)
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

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::{ForgeRunner as _, GhRunner};

    /// Files through a fake `gh` whose script is `script`, returning the
    /// result and how many times it ran.
    fn file(script: &str, label: Option<&str>) -> (Result<String, String>, usize) {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let calls = dir.path().join("calls");
        let script = format!(
            "#!/bin/sh\n/bin/cat >/dev/null\necho x >>'{}'\n{script}\n",
            calls.display()
        );
        std::fs::write(&gh, script).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let runner = GhRunner::new(dir.path().to_string_lossy());
        let result = runner.create_issue("o/r", "t", "b", label);
        let ran = std::fs::read_to_string(calls).unwrap().lines().count();
        (result, ran)
    }

    const REFUSES_LABEL: &str = r#"case "$*" in *--label*) echo "could not add label: 'bug' not found" >&2; exit 1;; esac
echo https://github.com/o/r/issues/1"#;

    #[test]
    fn a_refused_label_is_retried_without_it() {
        let (result, ran) = file(REFUSES_LABEL, Some("bug"));
        assert_eq!(result.as_deref(), Ok("https://github.com/o/r/issues/1"));
        assert_eq!(ran, 2);
    }

    #[test]
    fn an_unrelated_failure_runs_once() {
        for script in [
            "echo 'HTTP 502' >&2; exit 1",
            "echo 'label sync timed out' >&2; exit 4",
        ] {
            let (result, ran) = file(script, Some("bug"));
            assert!(result.is_err());
            assert_eq!(ran, 1, "{script}");
        }
    }

    #[test]
    fn a_failed_retry_keeps_the_first_error() {
        let script = r#"case "$*" in *--label*) echo "could not add label" >&2;; *) echo offline >&2;; esac
exit 1"#;
        let (result, ran) = file(script, Some("bug"));
        assert_eq!(
            result,
            Err("could not add label; without the label: offline".to_string())
        );
        assert_eq!(ran, 2);
    }

    #[test]
    fn an_unlabeled_refusal_is_not_retried() {
        let (result, ran) = file("echo nope >&2; exit 1", None);
        assert_eq!(result, Err("nope".to_string()));
        assert_eq!(ran, 1);
    }

    #[test]
    fn success_without_a_url_is_not_retried() {
        let (result, ran) = file("true", Some("bug"));
        assert!(result.is_err());
        assert_eq!(ran, 1);
    }
}
