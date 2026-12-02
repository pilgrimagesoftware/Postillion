# Postillion

Shared "report an issue" logic for the Pilgrimage Software GPUI apps. Fernrohr, Knot and Libri migrate onto it.

## What it does

- Scrubs attached logs and diagnostics: tokens, session ids, emails, tool arguments and the home directory.
- Composes the issue body and a pre-filled GitHub compose URL.
- Files through `gh issue create`, falling back to the browser when `gh` is missing or signed out.
- Turns features on and off per app.

## Usage

```rust
use postillion::{Attachment, Config, GhRunner, Report, submit};

let mut config = Config::new("pilgrimagesoftware/Fernrohr-App")?;
config.features.logs = false;

let report = Report {
    title: "Crash on start".into(),
    description: "It crashed.".into(),
    label: Some("bug".into()),
    diagnostics: "macOS 26.1, aarch64".into(),
    attachments: vec![Attachment { name: "app.log".into(), text: log_text }],
};
let runner = GhRunner::new(login_shell_path);
let outcome = submit(&config, &report, &runner, open_url, home_dir.as_deref());
```

`submit` returns an `Outcome`: `Filed`, `FileFailed`, `BrowserReady`, `BrowserFailed` or `Unavailable` (browser fallback disabled).

## Features

| Feature            | Default | Effect when off                          |
|--------------------|---------|------------------------------------------|
| `diagnostics`      | on      | Diagnostics section left out of the body |
| `logs`             | on      | Attached logs dropped                    |
| `browser_fallback` | on      | Returns `Unavailable` instead of opening the browser |

## Development

```sh
make lint   # rustfmt check and clippy with -D warnings
make test   # unit and integration tests
make build
```

Formatting uses the pinned nightly rustfmt (`RUSTFMT_NIGHTLY` in the Makefile) because `rustfmt.toml` relies on unstable options.

## Branches

Git-flow: `master` holds releases, `develop` takes feature branches, merged by PR with CI green.
