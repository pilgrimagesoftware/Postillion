//! The dialog's fields, diagnostics and buttons, and the Report action.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, WindowExt as _};
use gpui_kit::*;

use super::context::ReportContext;
use super::state::{ReportState, Route, fields_filled};
use super::text::{fill, keys, text};
use crate::body::{compose_url, issue_body};
use crate::forge::{ForgeRunner, GhRunner};
use crate::report::Report;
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
        let route = self.state.read(cx).route;
        if !fields_filled(&subject, &description) || self.state.read(cx).sending {
            return;
        }
        let kind = self.state.read(cx).kind;
        let screenshots = self.state.read(cx).screenshots.clone();
        let report = self.prepared_report(subject, description, kind, screenshots);
        let url = compose_url(&self.context.config.repo, &report);
        match route {
            Route::Unavailable => {}
            Route::Gh => self.file_with_gh(&report, &url, window, cx),
            Route::Checking | Route::Browser => {
                cx.open_url(&url);
                let shown = reveal_all(&self.context, &report.screenshots);
                window.close_dialog(cx);
                if !report.screenshots.is_empty() && !shown {
                    let note = text(self.context.lookup, keys::BROWSER_SCREENSHOTS_BY_HAND);
                    let title = text(self.context.lookup, keys::TITLE);
                    window.push_notification(Notification::info(note).title(title), cx);
                }
            }
        }
    }

    /// The fields and diagnostics as a report, scrubbed and filtered by the
    /// app's features, so nothing reaches GitHub unscrubbed.
    fn prepared_report(
        &self, subject: String, description: String, kind: usize, screenshots: Vec<PathBuf>,
    ) -> Report {
        let mut report = self.context.report(subject, description, kind);
        report.screenshots = screenshots;
        report.prepared(&self.context.config.features, home_dir().as_deref())
    }

    fn file_with_gh(&self, report: &Report, url: &str, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.sending = true;
            cx.notify();
        });
        window.refresh();
        let path = (self.context.gh_path)();
        let repo = self.context.config.repo.clone();
        let title = report.title.clone();
        let body = issue_body(report);
        let label = report.label.clone();
        let filed = cx.background_spawn(async move {
            GhRunner::new(path).create_issue(&repo, &title, &body, label.as_deref())
        });
        let handle = window.window_handle();
        let url = url.to_string();
        let context = self.context.clone();
        let screenshots = report.screenshots.clone();
        cx.spawn(async move |cx| {
            let filed = filed.await;
            let _ = handle.update(cx, |_, window, cx| {
                window.close_dialog(cx);
                let notification = filed_notification(filed, &url, (&context, &screenshots), cx);
                window.push_notification(notification, cx);
            });
        })
        .detach();
    }
}

/// The dialog's line saying how Report will file, for tests and accessibility.
const ROUTE_LINE: &str = "report-issue-route";

/// Shows each screenshot in the file manager. Whether every one was shown:
/// false when the app has no way to, or any reveal failed.
fn reveal_all(context: &ReportContext, screenshots: &[PathBuf]) -> bool {
    let Some(reveal) = context.reveal else {
        return false;
    };
    // Every file is revealed even after one fails.
    let shown: Vec<bool> = screenshots.iter().map(|path| reveal(path)).collect();
    shown.iter().all(|&ok| ok)
}

/// `issue` when it is an https URL, which is all `gh` should print.
fn https_url(issue: &str) -> Option<&str> {
    issue.starts_with("https://").then_some(issue)
}

fn filed_notification(
    filed: Result<String, String>, url: &str, (context, screenshots): (&ReportContext, &[PathBuf]),
    cx: &mut App,
) -> Notification {
    let lookup = context.lookup;
    let title = text(lookup, keys::TITLE);
    match filed {
        Ok(issue) => {
            let mut key = keys::FILED;
            if !screenshots.is_empty() {
                if let Some(page) = https_url(&issue) {
                    cx.open_url(page);
                }
                key = if reveal_all(context, screenshots) {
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
            if !screenshots.is_empty() && !reveal_all(context, screenshots) {
                message = format!(
                    "{message} {}",
                    text(lookup, keys::BROWSER_SCREENSHOTS_BY_HAND)
                );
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
