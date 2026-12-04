//! What happens after Report is pressed: reading the logs, filing through
//! `gh` or the browser, and telling the reporter how it went.

use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use super::context::ReportContext;
use super::form::Form;
use super::state::{Route, fields_filled};
use super::text::{fill, keys, text};
use crate::body::{compose_overflow, compose_url, issue_body};
use crate::forge::{ForgeRunner, GhRunner};
use crate::logs::{self, LogSource};
use crate::report::{Attachment, Report};
use crate::screenshots;

impl Form {
    /// Files through `gh` when it is ready, otherwise opens the browser. A
    /// `gh` failure opens the browser too, with a notification saying why.
    pub(super) fn report(&self, window: &mut Window, cx: &mut App) {
        let subject = self.subject.read(cx).value().to_string();
        let description = self.description.read(cx).value().to_string();
        let state = self.state.read(cx);
        let route = state.route;
        let ready = matches!(route, Route::Gh | Route::Browser);
        if !fields_filled(&subject, &description) || state.sending || !ready {
            return;
        }
        let kind = state.kind;
        let draft = Draft {
            subject,
            description,
            kind,
            screenshots: state.screenshots.clone(),
        };
        let sources: Vec<LogSource> = if self.context.offers_logs(kind) {
            let attached = state.attached.clone();
            attached
                .into_iter()
                .filter_map(|index| self.context.logs.get(index).cloned())
                .collect()
        } else {
            Vec::new()
        };
        self.state.update(cx, |state, cx| {
            state.sending = true;
            cx.notify();
        });
        window.refresh();
        let home = home_dir();
        let names: Vec<String> = sources
            .iter()
            .map(|source| source.copy_name.clone())
            .collect();
        let rules = self.context.config.scrub_rules.clone();
        let read =
            cx.background_spawn(async move { logs::read_all(&sources, home.as_deref(), &rules) });
        let form = self.clone();
        let handle = window.window_handle();
        cx.spawn(async move |cx| {
            let attachments = read.await.into_iter().zip(names).collect();
            let _ = handle.update(cx, |_, window, cx| {
                form.deliver(draft, attachments, window, cx)
            });
        })
        .detach();
    }

    /// Files through `gh` when it is ready, otherwise opens the browser. The
    /// compose page names scrubbed copies of the logs, never the logs
    /// themselves, so a `gh` failure that falls back to it publishes nothing
    /// unscrubbed.
    fn deliver(
        &self, draft: Draft, logs: Vec<(Attachment, String)>, window: &mut Window, cx: &mut App,
    ) {
        let route = self.state.read(cx).route;
        let (attachments, names): (Vec<_>, Vec<_>) = logs.into_iter().unzip();
        match route {
            Route::Checking | Route::Unavailable => self.stop_sending(window, cx),
            Route::Gh => self.file_with_gh(draft, (attachments, names), window, cx),
            Route::Browser => self.open_in_browser(draft, (attachments, names), window, cx),
        }
    }

    /// Closes the report window and shows `notes` on the window it was opened
    /// from, since a toast in a closing window vanishes with it. With none
    /// left, only the toasts are lost.
    fn close_and_notify(&self, notes: Vec<Notification>, window: &mut Window, cx: &mut App) {
        window.remove_window();
        let Some(origin) = self.origin else {
            return;
        };
        // Deferred: the other window needs an update of its own.
        cx.defer(move |cx| {
            let _ = origin.update(cx, |_, window, cx| {
                for note in notes {
                    window.push_notification(note, cx);
                }
            });
        });
    }

    /// Gives the reporter the window back, fields and all.
    fn stop_sending(&self, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.sending = false;
            cx.notify();
        });
        window.refresh();
    }

    /// Writes scrubbed log copies off the UI thread, then opens the compose
    /// page naming them and shows them in the file manager.
    fn open_in_browser(
        &self, draft: Draft, (attachments, names): (Vec<Attachment>, Vec<String>),
        window: &mut Window, cx: &mut App,
    ) {
        let copies = cx.background_spawn(async move { copies_of(&attachments, &names) });
        let form = self.clone();
        let handle = window.window_handle();
        cx.spawn(async move |cx| {
            let copies = copies.await;
            let _ = handle.update(cx, |_, window, cx| {
                let handoff = Handoff::new(&draft, &copies);
                let report = form.prepared_report(&draft, copies);
                let title = text(form.context.lookup, keys::TITLE);
                if !open_url(
                    &form.context,
                    &compose_url(&form.context.config.repo, &report),
                    cx,
                ) {
                    form.stop_sending(window, cx);
                    let note = text(form.context.lookup, keys::OPEN_FAILED);
                    window.push_notification(Notification::error(note).title(title), cx);
                    return;
                }
                let mut notes: Vec<Notification> = copy_overflow(&form.context, &report, cx)
                    .into_iter()
                    .collect();
                let shown = reveal_all(&form.context, &handoff.files(true));
                if !shown {
                    let note = text(form.context.lookup, keys::BROWSER_FILES_BY_HAND);
                    notes.push(Notification::info(note).title(title));
                }
                form.close_and_notify(notes, window, cx);
            });
        })
        .detach();
    }

    /// The draft as a report, scrubbed and filtered by the app's features, so
    /// nothing reaches GitHub unscrubbed.
    fn prepared_report(&self, draft: &Draft, attachments: Vec<Attachment>) -> Report {
        let mut report =
            self.context
                .report(draft.subject.clone(), draft.description.clone(), draft.kind);
        report.screenshots = draft.screenshots.clone();
        report.attachments = attachments;
        report.prepared(&self.context.config.features, home_dir().as_deref())
    }

    /// Files through `gh` off the UI thread. When that fails and the browser
    /// fallback is on, the same task writes the log copies the compose page
    /// will name; a filed report leaves no copies behind.
    fn file_with_gh(
        &self, draft: Draft, (attachments, names): (Vec<Attachment>, Vec<String>),
        window: &mut Window, cx: &mut App,
    ) {
        let report = self.prepared_report(&draft, attachments.clone());
        let path = (self.context.gh_path)();
        let repo = self.context.config.repo.clone();
        let (title, body, label) = (
            report.title.clone(),
            issue_body(&report),
            report.label.clone(),
        );
        let fallback = self.context.config.features.browser_fallback;
        let filed = cx.background_spawn(async move {
            let filed = GhRunner::new(path).create_issue(&repo, &title, &body, label.as_deref());
            let copies = if filed.is_err() && fallback {
                copies_of(&attachments, &names)
            } else {
                Vec::new()
            };
            (filed, copies)
        });
        let form = self.clone();
        let handle = window.window_handle();
        cx.spawn(async move |cx| {
            let (filed, copies) = filed.await;
            let _ = handle.update(cx, |_, window, cx| {
                let handoff = Handoff::new(&draft, &copies);
                let report = form.prepared_report(&draft, copies);
                let url = compose_url(&form.context.config.repo, &report);
                let fallback = filed.is_err() && form.context.config.features.browser_fallback;
                let kept =
                    kept_after_failure(&filed, &form.context, || open_url(&form.context, &url, cx));
                if let Some(note) = kept {
                    form.stop_sending(window, cx);
                    let title = text(form.context.lookup, keys::TITLE);
                    window.push_notification(Notification::error(note).title(title), cx);
                    return;
                }
                let mut notes: Vec<Notification> = fallback
                    .then(|| copy_overflow(&form.context, &report, cx))
                    .flatten()
                    .into_iter()
                    .collect();
                notes.push(filed_notification(filed, (&form.context, &handoff), cx));
                form.close_and_notify(notes, window, cx);
            });
        })
        .detach();
    }
}

/// Why the report must stay open after filing: `gh` failed and nothing else
/// took the text. `open` opens the browser, only when the fallback is on.
fn kept_after_failure(
    filed: &Result<String, String>, context: &ReportContext, open: impl FnOnce() -> bool,
) -> Option<String> {
    let reason = filed.as_ref().err()?;
    let key = if !context.config.features.browser_fallback {
        keys::FAILED
    } else if open() {
        return None;
    } else {
        keys::FAILED_AND_OPEN_FAILED
    };
    Some(fill(&text(context.lookup, key), &[("reason", reason)]))
}

/// Writes scrubbed copies of the logs; empty when there are none to write.
fn copies_of(attachments: &[Attachment], names: &[String]) -> Vec<Attachment> {
    if attachments.is_empty() {
        Vec::new()
    } else {
        logs::write_copies(attachments, names)
    }
}

/// The files a report hands the reporter to drag in, by their real paths: the
/// chosen screenshots, and the scrubbed log copies. These are not the
/// display-scrubbed paths a body shows, which a reveal could not open.
struct Handoff {
    screenshots: Vec<PathBuf>,
    copies: Vec<PathBuf>,
}

impl Handoff {
    fn new(draft: &Draft, copies: &[Attachment]) -> Self {
        Self {
            screenshots: screenshots::filter(&draft.screenshots),
            copies: copies.iter().filter_map(|copy| copy.path.clone()).collect(),
        }
    }

    /// The screenshots, and with `with_logs` the log copies too.
    fn files(&self, with_logs: bool) -> Vec<&Path> {
        let copies = self.copies.iter().filter(|_| with_logs);
        self.screenshots
            .iter()
            .chain(copies)
            .map(PathBuf::as_path)
            .collect()
    }
}

/// Shows `files` in the file manager. Whether every one was shown: false when
/// the app has no way to, or any reveal failed; true when there was nothing to
/// show.
fn reveal_all(context: &ReportContext, files: &[&Path]) -> bool {
    if files.is_empty() {
        return true;
    }
    let Some(reveal) = context.reveal else {
        return false;
    };
    // Every file is revealed even after one fails.
    let shown: Vec<bool> = files.iter().map(|path| reveal(path)).collect();
    shown.iter().all(|&ok| ok)
}

/// Opens `url` with the app's opener when it has one, which can say it failed;
/// gpui's own cannot.
fn open_url(context: &ReportContext, url: &str, cx: &mut App) -> bool {
    match context.open_url {
        Some(open) => open(url),
        None => {
            cx.open_url(url);
            true
        }
    }
}

/// Puts the full text on the clipboard, and says so, when the compose URL
/// could only carry part of it.
fn copy_overflow(context: &ReportContext, report: &Report, cx: &mut App) -> Option<Notification> {
    let full = compose_overflow(report)?;
    cx.write_to_clipboard(ClipboardItem::new_string(full));
    let note = text(context.lookup, keys::COPIED);
    Some(Notification::warning(note).title(text(context.lookup, keys::TITLE)))
}

/// `issue` when it is an https URL, which is all `gh` should print.
fn https_url(issue: &str) -> Option<&str> {
    issue.starts_with("https://").then_some(issue)
}

fn filed_notification(
    filed: Result<String, String>, (context, handoff): (&ReportContext, &Handoff), cx: &mut App,
) -> Notification {
    let lookup = context.lookup;
    let title = text(lookup, keys::TITLE);
    match filed {
        Ok(issue) => {
            let mut key = keys::FILED;
            if !handoff.screenshots.is_empty() {
                if let Some(page) = https_url(&issue) {
                    open_url(context, page, cx);
                }
                key = if reveal_all(context, &handoff.files(false)) {
                    keys::FILED_SCREENSHOTS
                } else {
                    keys::FILED_SCREENSHOTS_BY_HAND
                };
            }
            Notification::success(fill(&text(lookup, key), &[("issue", &issue)]))
                .title(text(lookup, keys::FILED_TITLE))
        }
        // Only reached with the browser opened; see `kept_after_failure`.
        Err(reason) => {
            let mut message = fill(&text(lookup, keys::FALLBACK), &[("reason", &reason)]);
            if !reveal_all(context, &handoff.files(true)) {
                message = format!("{message} {}", text(lookup, keys::BROWSER_FILES_BY_HAND));
            }
            Notification::warning(message).title(title)
        }
    }
}

fn home_dir() -> Option<String> {
    std::env::var("HOME").ok().filter(|home| !home.is_empty())
}

/// What the reporter typed and chose, before the logs are read.
struct Draft {
    subject: String,
    description: String,
    kind: usize,
    screenshots: Vec<PathBuf>,
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use std::path::Path;

    use super::{ReportContext, https_url, kept_after_failure, reveal_all};
    use crate::report::Config;

    static REVEALED: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn a_gh_failure_keeps_the_report_unless_the_browser_took_it() {
        let failed = Err("HTTP 502".to_string());
        let mut context = context(None);
        assert_eq!(kept_after_failure(&failed, &context, || true), None);
        let note = kept_after_failure(&failed, &context, || false).unwrap();
        assert!(note.contains("HTTP 502") && note.contains("before trying again"));

        context.config.features.browser_fallback = false;
        let note = kept_after_failure(&failed, &context, || panic!("no fallback")).unwrap();
        assert!(note.contains("HTTP 502"), "{note}");
        assert_eq!(
            kept_after_failure(&Ok(String::new()), &context, || true),
            None
        );
    }

    fn reveal_all_ok(_: &Path) -> bool {
        REVEALED.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn reveal_one_fails(path: &Path) -> bool {
        REVEALED.fetch_add(1, Ordering::SeqCst);
        !path.ends_with("bad.png")
    }

    fn context(reveal: Option<fn(&Path) -> bool>) -> ReportContext {
        ReportContext {
            config: Config::new("o/r").unwrap(),
            diagnostics: vec![],
            label: None,
            kinds: vec![],
            logs: vec![],
            gh_path: String::new,
            lookup: None,
            reveal,
            open_url: None,
        }
    }

    #[test]
    fn reveal_all_reports_success_and_shows_every_file() {
        REVEALED.store(0, Ordering::SeqCst);
        let files = [Path::new("/a/one.png"), Path::new("/a/two.png")];
        assert!(reveal_all(&context(Some(reveal_all_ok)), &files));
        assert_eq!(REVEALED.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn one_failed_reveal_fails_the_set_but_the_rest_are_still_shown() {
        REVEALED.store(0, Ordering::SeqCst);
        let files = [Path::new("/a/bad.png"), Path::new("/a/good.png")];
        assert!(!reveal_all(&context(Some(reveal_one_fails)), &files));
        assert_eq!(REVEALED.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn no_hook_cannot_show_files_but_nothing_to_show_is_fine() {
        assert!(!reveal_all(&context(None), &[Path::new("/a/one.png")]));
        assert!(reveal_all(&context(None), &[]));
    }

    #[test]
    fn only_https_issue_urls_are_opened() {
        assert_eq!(
            https_url("https://github.com/o/r/issues/1"),
            Some("https://github.com/o/r/issues/1")
        );
        assert_eq!(https_url("file:///etc/passwd"), None);
        assert_eq!(https_url("javascript:alert(1)"), None);
    }
}
