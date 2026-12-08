//! The report window's fields, diagnostics and buttons, and the Report action.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::*;

use super::context::ReportContext;
use super::state::{ReportState, Route, fields_filled};
use super::text::{fill, keys, text};
use crate::screenshots;

#[derive(Clone)]
pub struct Form {
    pub subject: Entity<InputState>,
    pub description: Entity<TextareaState>,
    /// The diagnostics as read-only text, so they can be selected and copied.
    pub diagnostics: Entity<TextareaState>,
    pub state: Entity<ReportState>,
    pub context: ReportContext,
    /// The window active when the report opened.
    pub origin: Option<AnyWindowHandle>,
}

impl Form {
    pub fn render(self, cx: &App) -> AnyElement {
        let state = self.state.read(cx);
        let (route, kind) = (state.route, state.kind);
        let lookup = self.context.lookup;
        let label = |key: &str| {
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(lookup, key))
        };
        let theme = cx.theme();
        let theme_color = theme.muted_foreground;
        let rule = theme.border;
        let divider = move || div().flex_none().w_full().h(px(1.)).my_2().bg(rule);
        // The muted text color, faded: some host themes draw `input` and
        // `border` too faint to find an unfocused field.
        let field = theme_color.opacity(0.35);
        // Fills the scroll area so the description takes the spare height.
        let mut column = div().flex().flex_col().flex_grow(1.).gap_2();
        if self.context.kinds.len() > 1 {
            column = column
                .child(label(keys::KIND_LABEL))
                .child(self.kind_chooser(kind))
                .child(divider());
        }
        let mut column = column
            .child(label(keys::SUBJECT_LABEL))
            .child(Input::new(&self.subject).w_full().border_color(field))
            .child(divider())
            .child(label(keys::DESCRIPTION_LABEL))
            .child(
                div()
                    .debug_selector(|| "report-issue-description".into())
                    .flex_1()
                    .min_h(px(120.))
                    .child(
                        Textarea::new(&self.description)
                            .w_full()
                            .h_full()
                            .border_color(field),
                    ),
            );
        if self.context.config.features.diagnostics {
            column = column
                .child(divider())
                .child(label(keys::DIAGNOSTICS_LABEL))
                .child(self.hint(keys::DIAGNOSTICS_HINT, cx))
                .child(self.hint(keys::PUBLIC_NOTE, cx))
                .child(
                    Textarea::new(&self.diagnostics)
                        .readonly(true)
                        .w_full()
                        .text_xs(),
                );
        } else {
            column = column
                .child(divider())
                .child(self.hint(keys::PUBLIC_NOTE, cx));
        }
        if self.context.offers_logs(kind) {
            column = column
                .child(divider())
                .child(label(keys::LOGS_LABEL))
                .child(self.logs_box(cx));
        }
        if self.context.config.features.screenshots {
            column = column
                .child(divider())
                .child(label(keys::SCREENSHOTS_LABEL))
                .child(self.screenshots_box(cx));
        }
        let logs_by_hand =
            route == Route::Browser && self.context.offers_logs(kind) && !state.attached.is_empty();
        if logs_by_hand {
            column = column.child(self.hint(keys::ROUTE_BROWSER_LOGS, cx));
        }
        column.into_any_element()
    }

    /// How Report will file, over Cancel and Report. Drawn outside the
    /// scrolling fields so it stays in view.
    pub fn footer(
        &self, on_cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, cx: &App,
    ) -> impl IntoElement {
        let state = self.state.read(cx);
        // Not while checking: Report must not guess the browser before gh
        // answers.
        let enabled = !state.sending
            && matches!(state.route, Route::Gh | Route::Browser)
            && fields_filled(
                &self.subject.read(cx).value(),
                &self.description.read(cx).value(),
            );
        let route_line = match state.route {
            Route::Checking => keys::ROUTE_CHECKING,
            Route::Gh => keys::ROUTE_GH,
            Route::Browser => keys::ROUTE_BROWSER,
            Route::Unavailable => keys::ROUTE_UNAVAILABLE,
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.hint(route_line, cx).id(ROUTE_LINE)),
            )
            .child(self.buttons(enabled, state.sending, on_cancel))
    }

    /// A muted line of the window's text for `key`.
    fn hint(&self, key: &str, cx: &App) -> Div {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text(self.context.lookup, key))
    }

    /// One radio choice per kind. Choosing swaps the fields' hints; what was
    /// typed stays.
    fn kind_chooser(&self, chosen: usize) -> impl IntoElement {
        let form = self.clone();
        RadioGroup::horizontal("report-issue-kind")
            .children(self.context.kinds.iter().enumerate().map(|(index, kind)| {
                Radio::new(("report-issue-kind", index)).label(kind.name.clone())
            }))
            .selected_index(Some(chosen))
            .on_click(move |index, window, cx| form.choose_kind(*index, window, cx))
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
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.hint(keys::LOGS_HINT, cx))
            .child(div().flex().gap_4().children(boxes))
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
        let hint = fill(
            &text(lookup, keys::SCREENSHOTS_HINT),
            &[("max", &screenshots::MAX_SCREENSHOTS.to_string())],
        );
        let mut column = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(hint),
            )
            .children(rows);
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
            div().flex().child(
                Button::new("report-issue-screenshots-add")
                    .label(text(lookup, keys::SCREENSHOTS_ADD))
                    .ghost()
                    .on_click(move |_, window, cx| form.choose_screenshots(window, cx)),
            ),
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

    fn buttons(
        &self, enabled: bool, sending: bool,
        on_cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let lookup = self.context.lookup;
        div()
            .flex()
            .flex_none()
            .gap_2()
            .child(
                Button::new("report-issue-cancel")
                    .label(text(lookup, keys::CANCEL))
                    .ghost()
                    // The filing can't be cancelled, so neither
                    // can the window.
                    .disabled(sending)
                    .on_click(on_cancel),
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
}

/// The window's line saying how Report will file, for tests and accessibility.
const ROUTE_LINE: &str = "report-issue-route";
