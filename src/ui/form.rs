//! The dialog's fields, diagnostics and buttons, and the Report action.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, WindowExt as _};
use gpui_kit::*;

use super::context::ReportContext;
use super::state::{ReportState, Route, fields_filled};
use super::text::{fill, keys, text};
use crate::body::{compose_url, issue_body};
use crate::forge::{ForgeRunner, GhRunner};
use crate::logs::{self, LogSource};
use crate::report::{Attachment, Report};
use crate::screenshots;

#[derive(Clone)]
pub struct Form {
    pub subject: Entity<InputState>,
    pub description: Entity<TextareaState>,
    pub state: Entity<ReportState>,
    pub context: ReportContext,
}

impl Form {
    pub fn render(self, cx: &App) -> AnyElement {
        let theme = cx.theme().clone();
        let state = self.state.read(cx);
        let (route, sending, kind) = (state.route, state.sending, state.kind);
        let enabled = !sending
            && route != Route::Unavailable
            && fields_filled(
                &self.subject.read(cx).value(),
                &self.description.read(cx).value(),
            );
        let lookup = self.context.lookup;
        let label = |key: &str| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(text(lookup, key))
        };
        let route_line = match route {
            Route::Checking => text(lookup, keys::ROUTE_CHECKING),
            Route::Gh => text(lookup, keys::ROUTE_GH),
            Route::Browser => text(lookup, keys::ROUTE_BROWSER),
            Route::Unavailable => text(lookup, keys::ROUTE_UNAVAILABLE),
        };
        let mut column = div().flex().flex_col().gap_2();
        if self.context.kinds.len() > 1 {
            column = column.child(self.kind_chooser(kind));
        }
        let mut column = column
            .child(label(keys::SUBJECT_LABEL))
            .child(Input::new(&self.subject).w_full())
            .child(label(keys::DESCRIPTION_LABEL))
            .child(Textarea::new(&self.description).w_full().h(px(120.)));
        if self.context.offers_logs(kind) {
            column = column.child(self.logs_box(cx));
        }
        if self.context.config.features.screenshots {
            column = column.child(self.screenshots_box(cx));
        }
        if self.context.config.features.diagnostics {
            column = column.child(self.diagnostics_box(cx));
        }
        column
            .child(
                div()
                    .id(ROUTE_LINE)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(route_line),
            )
            .child(self.buttons(enabled, sending))
            .into_any_element()
    }

    /// One button per kind, the chosen one highlighted. Choosing swaps the
    /// fields' hints; what was typed stays.
    fn kind_chooser(&self, chosen: usize) -> impl IntoElement {
        let buttons = self.context.kinds.iter().enumerate().map(|(index, kind)| {
            let form = self.clone();
            Button::new(("report-issue-kind", index))
                .label(kind.name.clone())
                .selected(index == chosen)
                .on_click(move |_, window, cx| form.choose_kind(index, window, cx))
        });
        div().flex().gap_2().children(buttons)
    }

    fn choose_kind(&self, index: usize, window: &mut Window, cx: &mut App) {
        let (subject, description) = self.context.placeholders(index);
        self.subject
            .update(cx, |input, cx| input.set_placeholder(subject, window, cx));
        self.description.update(cx, |input, cx| {
            input.set_placeholder(description, window, cx)
        });
        self.state.update(cx, |state, cx| {
            state.kind = index;
            cx.notify();
        });
        window.refresh();
    }

    /// One checkbox per log; none are checked until the reporter chooses.
    fn logs_box(&self, cx: &App) -> impl IntoElement {
        let attached = self.state.read(cx).attached.clone();
        let boxes = self.context.logs.iter().enumerate().map(|(index, log)| {
            let state = self.state.clone();
            Checkbox::new(("report-issue-log", index))
                .label(log.name.clone())
                .checked(attached.contains(&index))
                .on_click(move |checked, window, cx| {
                    state.update(cx, |state, cx| {
                        state.attached.retain(|&chosen| chosen != index);
                        if *checked {
                            state.attached.push(index);
                            state.attached.sort_unstable();
                        }
                        cx.notify();
                    });
                    window.refresh();
                })
        });
        div().flex().flex_col().gap_1().children(boxes)
    }

    /// The chosen screenshots with a remove button each, the add button, and
    /// a note when the last pick left files out.
    fn screenshots_box(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let lookup = self.context.lookup;
        let state = self.state.read(cx);
        let rows = state.screenshots.iter().enumerate().map(|(index, path)| {
            let form = self.clone();
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().child(screenshots::file_name(path)))
                .child(
                    Button::new(("report-issue-screenshot-remove", index))
                        .label(text(lookup, keys::SCREENSHOTS_REMOVE))
                        .ghost()
                        .on_click(move |_, window, cx| form.remove_screenshot(index, window, cx)),
                )
        });
        let mut column = div().flex().flex_col().gap_1().children(rows);
        if state.skipped > 0 {
            let note = fill(
                &text(lookup, keys::SCREENSHOTS_SKIPPED),
                &[("count", &state.skipped.to_string())],
            );
            column = column.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(note),
            );
        }
        let form = self.clone();
        column.child(
            Button::new("report-issue-screenshots-add")
                .label(text(lookup, keys::SCREENSHOTS_ADD))
                .on_click(move |_, window, cx| form.choose_screenshots(window, cx)),
        )
    }

    fn remove_screenshot(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            if index < state.screenshots.len() {
                state.screenshots.remove(index);
            }
            state.skipped = 0;
            cx.notify();
        });
        window.refresh();
    }

    /// Opens the platform's file picker and adds the images chosen.
    fn choose_screenshots(&self, window: &mut Window, cx: &mut App) {
        let prompt = text(self.context.lookup, keys::SCREENSHOTS_ADD);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(prompt.into()),
        });
        let state = self.state.clone();
        let handle = window.window_handle();
        cx.spawn(async move |cx| {
            let Ok(Ok(Some(picked))) = picked.await else {
                return;
            };
            state.update(cx, |state, cx| {
                state.skipped = screenshots::add(&mut state.screenshots, picked);
                cx.notify();
            });
            let _ = handle.update(cx, |_, window, _| window.refresh());
        })
        .detach();
    }

    fn diagnostics_box(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let lines = self.context.diagnostics.iter().map(|diagnostic| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("{} {}", diagnostic.label, diagnostic.value))
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(px(6.))
            .bg(theme.muted)
            .children(lines)
    }

    fn buttons(&self, enabled: bool, sending: bool) -> impl IntoElement {
        let lookup = self.context.lookup;
        div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                Button::new("report-issue-cancel")
                    .label(text(lookup, keys::CANCEL))
                    .ghost()
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            )
            .child(
                Button::new("report-issue-report")
                    .label(text(
                        lookup,
                        if sending {
                            keys::REPORTING
                        } else {
                            keys::REPORT
                        },
                    ))
                    .primary()
                    .disabled(!enabled)
                    .on_click({
                        let form = self.clone();
                        move |_, window, cx| form.report(window, cx)
                    }),
            )
    }

    /// Files through `gh` when it is ready, otherwise opens the browser. A
    /// `gh` failure opens the browser too, with a notification saying why.
    fn report(&self, window: &mut Window, cx: &mut App) {
        let subject = self.subject.read(cx).value().to_string();
        let description = self.description.read(cx).value().to_string();
        let state = self.state.read(cx);
        let route = state.route;
        if !fields_filled(&subject, &description) || state.sending || route == Route::Unavailable {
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
            Route::Unavailable => {
                self.state.update(cx, |state, cx| {
                    state.sending = false;
                    cx.notify();
                });
                window.refresh();
            }
            Route::Gh => self.file_with_gh(draft, (attachments, names), window, cx),
            Route::Checking | Route::Browser => {
                self.open_in_browser(draft, (attachments, names), window, cx)
            }
        }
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
                cx.open_url(&compose_url(&form.context.config.repo, &report));
                let shown = reveal_all(&form.context, &handoff.files(true));
                window.close_dialog(cx);
                if !shown {
                    let note = text(form.context.lookup, keys::BROWSER_FILES_BY_HAND);
                    let title = text(form.context.lookup, keys::TITLE);
                    window.push_notification(Notification::info(note).title(title), cx);
                }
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
                window.close_dialog(cx);
                let handoff = Handoff::new(&draft, &copies);
                let url = compose_url(
                    &form.context.config.repo,
                    &form.prepared_report(&draft, copies),
                );
                let notification = filed_notification(filed, &url, (&form.context, &handoff), cx);
                window.push_notification(notification, cx);
            });
        })
        .detach();
    }
}

/// The dialog's line saying how Report will file, for tests and accessibility.
const ROUTE_LINE: &str = "report-issue-route";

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

/// `issue` when it is an https URL, which is all `gh` should print.
fn https_url(issue: &str) -> Option<&str> {
    issue.starts_with("https://").then_some(issue)
}

fn filed_notification(
    filed: Result<String, String>, url: &str, (context, handoff): (&ReportContext, &Handoff),
    cx: &mut App,
) -> Notification {
    let lookup = context.lookup;
    let title = text(lookup, keys::TITLE);
    match filed {
        Ok(issue) => {
            let mut key = keys::FILED;
            if !handoff.screenshots.is_empty() {
                if let Some(page) = https_url(&issue) {
                    cx.open_url(page);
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
        Err(reason) if context.config.features.browser_fallback => {
            cx.open_url(url);
            let mut message = fill(&text(lookup, keys::FALLBACK), &[("reason", &reason)]);
            if !reveal_all(context, &handoff.files(true)) {
                message = format!("{message} {}", text(lookup, keys::BROWSER_FILES_BY_HAND));
            }
            Notification::warning(message).title(title)
        }
        Err(reason) => {
            Notification::error(fill(&text(lookup, keys::FAILED), &[("reason", &reason)]))
                .title(title)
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

    use super::{ReportContext, https_url, reveal_all};
    use crate::report::Config;

    static REVEALED: AtomicUsize = AtomicUsize::new(0);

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
