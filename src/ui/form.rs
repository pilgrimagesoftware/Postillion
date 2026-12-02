//! The dialog's fields, diagnostics and buttons, and the Report action.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _};
use gpui_kit::*;

use super::context::{ReportContext, diagnostics_markdown};
use super::state::{ReportState, Route, fields_filled};
use crate::body::{compose_url, issue_body};
use crate::forge::{ForgeRunner, GhRunner};
use crate::report::Report;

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
        let (route, sending) = (state.route, state.sending);
        let enabled = !sending
            && route != Route::Unavailable
            && fields_filled(
                &self.subject.read(cx).value(),
                &self.description.read(cx).value(),
            );
        let label = |text: &'static str| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let route_line = match route {
            Route::Checking => "Checking for the GitHub CLI\u{2026}",
            Route::Gh => "Report files the issue with the GitHub CLI (gh).",
            Route::Browser => "Report opens a prefilled issue in your browser.",
            Route::Unavailable => {
                "Report needs the GitHub CLI (gh), which is missing or signed out."
            }
        };
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label("Subject"))
            .child(Input::new(&self.subject).w_full())
            .child(label("Description"))
            .child(Textarea::new(&self.description).w_full().h(px(120.)));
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
        div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                Button::new("report-issue-cancel")
                    .label("Cancel")
                    .ghost()
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            )
            .child(
                Button::new("report-issue-report")
                    .label(if sending {
                        "Reporting\u{2026}"
                    } else {
                        "Report"
                    })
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
        let report = self.prepared_report(subject, description);
        let url = compose_url(&self.context.config.repo, &report);
        match route {
            Route::Unavailable => {}
            Route::Gh => self.file_with_gh(&report, &url, window, cx),
            Route::Checking | Route::Browser => {
                cx.open_url(&url);
                window.close_dialog(cx);
            }
        }
    }

    /// The fields and diagnostics as a report, scrubbed and filtered by the
    /// app's features, so nothing reaches GitHub unscrubbed.
    fn prepared_report(&self, subject: String, description: String) -> Report {
        Report {
            title: subject,
            description,
            label: self.context.label.clone(),
            diagnostics: diagnostics_markdown(&self.context.diagnostics),
            attachments: Vec::new(),
        }
        .prepared(&self.context.config.features, home_dir().as_deref())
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
        let fallback = self.context.config.features.browser_fallback;
        cx.spawn(async move |cx| {
            let filed = filed.await;
            let _ = handle.update(cx, |_, window, cx| {
                window.close_dialog(cx);
                let notification = filed_notification(filed, &url, fallback, cx);
                window.push_notification(notification, cx);
            });
        })
        .detach();
    }
}

/// The dialog's line saying how Report will file, for tests and accessibility.
const ROUTE_LINE: &str = "report-issue-route";

fn filed_notification(
    filed: Result<String, String>, url: &str, fallback: bool, cx: &mut App,
) -> Notification {
    match filed {
        Ok(issue) => Notification::success(format!("Filed {issue}")).title("Issue reported"),
        Err(reason) if fallback => {
            cx.open_url(url);
            Notification::warning(format!(
                "The GitHub CLI couldn't file it ({reason}), so it opened in your browser instead."
            ))
            .title("Report Issue")
        }
        Err(reason) => Notification::error(format!("The GitHub CLI couldn't file it ({reason})."))
            .title("Report Issue"),
    }
}

fn home_dir() -> Option<String> {
    std::env::var("HOME").ok().filter(|home| !home.is_empty())
}
