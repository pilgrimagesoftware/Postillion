//! The Report Issue window: its own, non-modal window, so the report can be
//! written beside what it describes and opens with no other window at all.

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Root};
use gpui_kit::*;

use super::context::ReportContext;
use super::form::Form;
use super::prefill::Prefill;
use super::state::{ReportState, Route};
use super::text::{keys, text};
use crate::forge::{ForgeRunner, GhRunner};

const WIDTH: f32 = 560.;
const HEIGHT: f32 = 760.;
const MIN_HEIGHT: f32 = 420.;

/// The open report window. Both go stale once it closes.
struct OpenReport {
    window: AnyWindowHandle,
    view: WeakEntity<ReportWindow>,
}

impl Global for OpenReport {}

/// Set from the request for a report window, which gpui opens asynchronously,
/// until the calls made meanwhile are applied to it: their prefills, in order.
#[derive(Default)]
struct Opening(Vec<Option<Prefill>>);

impl Global for Opening {}

/// Opens the report window, its fields filled from `prefill`, or raises the one
/// already open. A raised window takes the prefill only while both its fields
/// are empty, so typed text is never replaced.
pub fn open(cx: &mut App, context: ReportContext, prefill: Option<Prefill>) {
    // Deferred so a caller inside a window update works.
    cx.defer(move |cx| {
        // First, since the window exists before the waiting calls reach it.
        if cx.has_global::<Opening>() {
            cx.global_mut::<Opening>().0.push(prefill);
        } else if !raise(cx, prefill.as_ref()) {
            open_new(cx, context, prefill);
        }
    });
}

/// Raises the open report window; false when there is none.
fn raise(cx: &mut App, prefill: Option<&Prefill>) -> bool {
    let Some((handle, view)) = cx
        .try_global::<OpenReport>()
        .and_then(|open| Some((open.window, open.view.upgrade()?)))
    else {
        return false;
    };
    handle
        .update(cx, |_, window, cx| {
            window.activate_window();
            let form = view.read(cx).form.clone();
            if let Some(prefill) = prefill
                && form.subject.read(cx).value().is_empty()
                && form.description.read(cx).value().is_empty()
            {
                form.subject.update(cx, |input, cx| {
                    input.set_value(prefill.subject.clone(), window, cx)
                });
                form.description.update(cx, |input, cx| {
                    input.set_value(prefill.description.clone(), window, cx)
                });
                view.update(cx, |_, cx| cx.notify());
            }
        })
        .is_ok()
}

fn open_new(cx: &mut App, context: ReportContext, prefill: Option<Prefill>) {
    // Where the "filed" toast goes once this window has closed.
    let origin = cx.active_window();
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(text(context.lookup, keys::TITLE).into()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(WIDTH), px(HEIGHT)),
            cx,
        )),
        window_min_size: Some(size(px(WIDTH), px(MIN_HEIGHT))),
        ..WindowOptions::default()
    };
    cx.set_global(Opening::default());
    let window = cx.open_window(options, move |window, cx| {
        let view = cx.new(|cx| ReportWindow::new(context, prefill, origin, window, cx));
        cx.set_global(OpenReport {
            window: window.window_handle(),
            view: view.downgrade(),
        });
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = window.await.is_ok();
        cx.update(|cx| {
            let Opening(waiting) = cx.remove_global::<Opening>();
            if opened {
                for prefill in waiting {
                    raise(cx, prefill.as_ref());
                }
            }
        });
    })
    .detach();
}

/// The window's root view: the form, scrolling when the window is short.
struct ReportWindow {
    form: Form,
    /// The fields as opened; closing asks first once they differ.
    initial: (String, String),
    /// Holds focus when no field does, so Escape still reaches the window.
    focus: FocusHandle,
    /// A discard confirmation is showing.
    confirming: bool,
    _subscriptions: Vec<Subscription>,
}

impl ReportWindow {
    fn new(
        context: ReportContext, prefill: Option<Prefill>, origin: Option<AnyWindowHandle>,
        window: &mut Window, cx: &mut Context<Self>,
    ) -> Self {
        let Prefill {
            subject: subject_text,
            description: description_text,
        } = prefill.unwrap_or_default();
        let (subject_hint, description_hint) = context.placeholders(0);
        let subject = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder(subject_hint);
            input.set_value(subject_text.clone(), window, cx);
            input
        });
        let description = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx).placeholder(description_hint);
            input.set_value(description_text.clone(), window, cx);
            input
        });
        let lines = context
            .diagnostics
            .iter()
            .map(|diagnostic| format!("{}: {}", diagnostic.label, diagnostic.value))
            .collect::<Vec<_>>();
        let diagnostics = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx).auto_grow(1, 8);
            input.set_value(lines.join("\n"), window, cx);
            input
        });
        let state = cx.new(|_| ReportState::default());
        // Report's enabled state follows the fields and the route.
        let subscriptions = vec![
            cx.subscribe(&subject, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&description, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.observe(&state, |_, _, cx| cx.notify()),
        ];
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            view.update(cx, |this, cx| this.may_close(window, cx))
                .unwrap_or(true)
        });
        subject.update(cx, |input, cx| input.focus(window, cx));
        check_route(state.clone(), window.window_handle(), &context, cx);
        Self {
            form: Form {
                subject,
                description,
                diagnostics,
                state,
                context,
                origin,
            },
            initial: (subject_text, description_text),
            focus: cx.focus_handle(),
            confirming: false,
            _subscriptions: subscriptions,
        }
    }

    /// Whether closing loses nothing: nothing typed or chosen, nothing filing.
    fn untouched(&self, cx: &App) -> bool {
        let state = self.form.state.read(cx);
        !state.sending
            && state.kind == 0
            && state.attached.is_empty()
            && state.screenshots.is_empty()
            && self.form.subject.read(cx).value() == self.initial.0.as_str()
            && self.form.description.read(cx).value() == self.initial.1.as_str()
    }

    /// Answers a deliberate close: true when the window can go now. With
    /// something entered, asks first and removes the window on "Discard".
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.untouched(cx) {
            return true;
        }
        // Closing can't cancel a filing, so the window stays until it ends.
        if self.form.state.read(cx).sending || self.confirming {
            return false;
        }
        self.confirming = true;
        let lookup = self.form.context.lookup;
        let answer = window.prompt(
            PromptLevel::Warning,
            &text(lookup, keys::DISCARD_TITLE),
            Some(&text(lookup, keys::DISCARD_DETAIL)),
            &[
                PromptButton::cancel(text(lookup, keys::DISCARD_KEEP)),
                PromptButton::new(text(lookup, keys::DISCARD_CONFIRM)),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let discard = answer.await == Ok(1);
            let _ = this.update_in(cx, |this, window, _| {
                this.confirming = false;
                if discard {
                    window.remove_window();
                }
            });
        })
        .detach();
        false
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }
}

impl Render for ReportWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if window.focused(cx).is_none() {
            window.focus(&self.focus.clone(), cx);
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close(window, cx);
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scrollbar()
                    .p_5()
                    .child(self.form.clone().render(cx)),
            )
            .child(div().px_5().pb_5().pt_3().child(self.form.footer(
                cx.listener(|this, _, window, cx| this.close(window, cx)),
                cx,
            )))
    }
}

/// Finds out off the UI thread whether `gh` is ready, then records which way
/// Report will go.
fn check_route(
    state: Entity<ReportState>, window: AnyWindowHandle, context: &ReportContext, cx: &mut App,
) {
    let path = context.gh_path;
    let fallback = context.config.features.browser_fallback;
    let ready = cx.background_spawn(async move { GhRunner::new(path()).ready() });
    cx.spawn(async move |cx| {
        let route = match (ready.await, fallback) {
            (true, _) => Route::Gh,
            (false, true) => Route::Browser,
            (false, false) => Route::Unavailable,
        };
        state.update(cx, |state, cx| {
            state.route = route;
            cx.notify();
        });
        let _ = window.update(cx, |_, window, _| window.refresh());
    })
    .detach();
}

#[cfg(test)]
mod tests;
