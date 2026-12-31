# Postillion

Shared "report an issue" library for the Pilgrimage Software GPUI apps.

## What it does

- Scrubs attached logs and diagnostics: tokens, session ids, emails, tool arguments and the home directory.
- Composes the issue body and a pre-filled GitHub compose URL.
- Files through `gh issue create`, falling back to the browser when `gh` is missing or signed out.
- Provides the Report Issue GPUI window (`postillion::ui`).
- Turns features on and off per app.

## Usage

Window, from an app's action handler:

```rust
use postillion::{Config, ui};
use postillion::ui::{Diagnostic, Prefill, ReportContext};

let context = ReportContext {
    config: Config::new("pilgrimagesoftware/Fernrohr-App")?,
    diagnostics: vec![Diagnostic { label: "Version".into(), value: "0.15.0".into() }],
    label: Some("bug".into()),
    kinds: vec![], // or Kind values, below
    logs: vec![],  // or LogSource values, below
    gh_path: || login_shell_path().to_string(),
    open_url: None,
    reveal: None, // or Some(show_in_file_manager) for screenshots and log copies
    lookup: None, // or Some(app_text) to localize; see below
};
ui::open(cx, context, None);
// For a failed action: ui::open(cx, context, Some(Prefill::of(&message, Some(&detail))))
```

Kinds: put two or more `postillion::ui::Kind` values in `ReportContext::kinds` (for example a bug and a feature request) and the window shows a chooser. Each kind carries its own name, GitHub `label` (falling back to `ReportContext::label`), `title_prefix` (put before the subject in the issue title, such as `[Bug]`) and field placeholders. Switching kind keeps what was typed.

Logs: list `postillion::LogSource { name, copy_name, path }` values in `ReportContext::logs` and the window shows a checkbox for each, all unchecked. A `Kind` with `no_logs` hides them (a feature request has nothing for a log to explain). A checked log's last 200 lines (at most 24 KiB) are read off the UI thread, scrubbed and fenced in the issue body; one that can't be read is named as unreadable. The browser fallback can't carry that much in a URL, so on that path only it writes scrubbed copies to a new private folder in the temp directory (mode 0700, files 0600, unpredictable name; the next report removes the previous one), names the copies, and calls `ReportContext::reveal` on them. A filed report leaves nothing in the temp directory. The log file's own path never reaches the issue: `logs::read` returns attachments without it. Reads are limited to regular files, 24 KiB per log and 48 KiB across logs, and the issue body is kept under 60,000 characters by trimming the logs first and cutting a description over 20,000 characters (diagnostics 10,000) with a note; the browser compose URL is cut further to stay near 7,500 encoded characters. Turn the feature off with `Features::logs`.

Scrub rules: the built-in scrub can't know the shape of your app's own secrets. Add rules to `Config::scrub_rules` and they're removed from the title, description, diagnostics, screenshot names and every attached log:

```rust
use postillion::{Config, ScrubRule};

let mut config = Config::new("pilgrimagesoftware/Fernrohr-App")?;
config.scrub_rules.push(ScrubRule::new(r"acme_[A-Za-z0-9]{16,}", "<acme-token>")?);
```

Headless callers that read logs pass the same rules to `logs::read_all`.

Labels: only users with triage access may label an issue, so when `gh` exits 1 with an error naming the label, `GhRunner` tries once more without it. Other failures aren't retried, since the issue may exist. GitHub can also drop a label without an error.

Window behavior: `ui::open` opens a separate, non-modal window, with or without another window open; a second call raises it, and applies a prefill only while both fields are empty. Cancel, Escape and the title bar close it at once while nothing was typed or chosen; otherwise it asks before discarding. None of them close it while `gh` is filing. That guard covers only the report window's own close request: a host that quits, or removes the window itself, bypasses it, and the issue may or may not have been filed. The result toast appears on the window that was active when it opened. Report is disabled until `gh` readiness is known. Set `ReportContext::open_url` to an opener that returns whether it worked, and a failure keeps the window and its text; `None` uses gpui's opener, which can't report failure. When the browser link is too short for the report, the full text is copied to the clipboard.

Screenshots: GitHub has no upload API, so the window lets the reporter pick up to 5 images (png, jpg, jpeg, gif), the body names them by file name only, and after filing the window opens the issue's page and calls `ReportContext::reveal` on each file so it is one drag away. Without a `reveal`, the toast tells the reporter to attach them by hand. Files are never read. Headless callers set `Report::screenshots` and `Report::lookup`.

Text: every string in the window is looked up through `ReportContext::lookup`, a `fn(&str) -> Option<String>` called with one of the keys below. Return `None` for the English default. `{issue}` and `{reason}` are filled in by Postillion. Renaming a key is a breaking change. The diagnostics use the app's own labels: the window shows each as `label: value` and the issue body writes `**label:** value`, so neither separator is localizable.

| Key                                  | English default                                              | Placeholders |
|--------------------------------------|--------------------------------------------------------------|--------------|
| `report_issue.title`                 | Report Issue                                                 |              |
| `report_issue.kind_label` | Type | |
| `report_issue.diagnostics.label` | Diagnostics | |
| `report_issue.diagnostics.hint` | Attached to the report. Select the text to copy it. | |
| `report_issue.logs.label` | Logs | |
| `report_issue.screenshots.label` | Screenshots | |
| `report_issue.subject_label`         | Subject                                                      |              |
| `report_issue.subject_placeholder`   | Subject                                                      |              |
| `report_issue.description_label`     | Description                                                  |              |
| `report_issue.description_placeholder` | Steps to reproduce, and what you expected instead.         |              |
| `report_issue.cancel`                | Cancel                                                       |              |
| `report_issue.discard.title` | Discard this report? | |
| `report_issue.discard.detail` | What you entered will be lost. | |
| `report_issue.discard.keep` | Keep Editing | |
| `report_issue.discard.confirm` | Discard | |
| `report_issue.report`                | Report                                                       |              |
| `report_issue.reporting`             | Reporting…                                                  |              |
| `report_issue.route.checking`        | Checking for the GitHub CLI…                                |              |
| `report_issue.route.gh`              | Report files the issue with the GitHub CLI (gh).             |              |
| `report_issue.route.browser`         | Report opens a prefilled issue in your browser.              |              |
| `report_issue.route.unavailable`     | Report needs the GitHub CLI (gh), which is missing or signed out. |         |
| `report_issue.filed`                 | Filed {issue}                                                | `{issue}`    |
| `report_issue.filed_title`           | Issue reported                                               |              |
| `report_issue.fallback`              | The GitHub CLI couldn't file it ({reason}), so it opened in your browser instead. | `{reason}` |
| `report_issue.screenshots.heading`   | Screenshots                                                  |              |
| `report_issue.screenshots.body_note` | The reporter is adding these screenshots to the issue:       |              |
| `report_issue.screenshots.add`       | Add screenshots…                                             |              |
| `report_issue.screenshots.remove`    | Remove                                                       |              |
| `report_issue.screenshots.skipped`   | {count} file(s) skipped: not an image, or too many.          | `{count}`    |
| `report_issue.filed_screenshots`     | Filed {issue}. Drag your screenshots from the file manager onto the issue page. | `{issue}` |
| `report_issue.filed_screenshots_by_hand` | Filed {issue}. Attach your screenshots to it on the issue page. | `{issue}` |
| `report_issue.logs.heading`          | Attached logs                                                |              |
| `report_issue.logs.by_hand`          | {log}: attach {path}                                         | `{log}`, `{path}` |
| `report_issue.logs.unreadable`       | {log} could not be read.                                     | `{log}`      |
| `report_issue.browser_files_by_hand` | Attach your screenshots and logs to the issue in your browser.   |              |
| `report_issue.truncated`            | [Truncated: too long for an issue.]                          |              |
| `report_issue.failed`                | The GitHub CLI couldn't file it ({reason}).                  | `{reason}`   |
| `report_issue.route.browser_logs` | Attach the revealed log copies to the issue yourself. | |
| `report_issue.logs.hint` | Attaches the end of each chosen log. Logs can include file paths and agent names. | |
| `report_issue.screenshots.hint` | PNG, JPEG or GIF, up to {max}. Drag them onto the issue in GitHub; they aren't uploaded for you. | `{max}` |
| `report_issue.open_failed` | The browser couldn't be opened. Your report is still here. | |
| `report_issue.copied` | The report was too long for the link. The full text is on your clipboard: paste it into the issue. | |
| `report_issue.failed_and_open_failed` | The GitHub CLI couldn't file it ({reason}) and the browser couldn't be opened. Check the repository for the issue before trying again. | `{reason}` |
| `report_issue.public_note` | The issue and its diagnostics are public. | |

Headless submission, without the window (or `gpui-kit` dependency via
`postillion = { ..., default-features = false }` for non-GPUI apps such as
Tauri):

```rust
use postillion::{Config, GhRunner, Report, submit};

let config = Config::new("pilgrimagesoftware/Fernrohr-App")?;
let runner = GhRunner::new(login_shell_path);
let outcome = submit(&config, &report, &runner, open_url, home_dir.as_deref());
```

`submit` returns an `Outcome`: `Filed`, `FileFailed`, `BrowserReady`, `BrowserFailed` or `Unavailable` (browser fallback disabled).

## Features

| Feature            | Default | Effect when off                          |
|--------------------|---------|------------------------------------------|
| `diagnostics`      | on      | Diagnostics left out of the body and window |
| `logs`             | on      | Attached logs dropped (the window attaches none) |
| `browser_fallback` | on      | Returns `Unavailable` instead of opening the browser |
| `screenshots`      | on      | The window offers no screenshot picker and the report names none |

## License

MIT. See `LICENSE`.

## Development

```sh
make lint   # rustfmt check and clippy with -D warnings
make test   # unit and integration tests
make build
```

Formatting uses the pinned nightly rustfmt (`RUSTFMT_NIGHTLY` in the Makefile) because `rustfmt.toml` relies on unstable options.

## Branches

Git-flow: `master` holds releases, `develop` takes feature branches, merged by PR with CI green.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately per [SECURITY.md](SECURITY.md). Participation follows the [Code of Conduct](CODE_OF_CONDUCT.md).
