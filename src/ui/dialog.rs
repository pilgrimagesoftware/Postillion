//! Opens the Report Issue dialog on the active window and works out how
//! Report will file.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::*;

use super::context::ReportContext;
use super::form::Form;
use super::prefill::Prefill;
use super::state::{ReportState, Route};
use super::text::{keys, text};
use crate::forge::{ForgeRunner, GhRunner};

/// Opens the dialog over the active window, its fields filled from `prefill`.
/// Call it from a deferred task when the caller runs inside a window update.
pub fn open(cx: &mut App, context: ReportContext, prefill: Option<Prefill>) {
    let Some(handle) = cx.active_window() else {
        return;
    };
    let _ = handle.update(cx, |_, window, cx| {
        let (subject_text, description_text) = prefill
            .map(|prefill| (prefill.subject, prefill.description))
            .unwrap_or_default();
        let (subject_hint, description_hint) = context.placeholders(0);
        let subject = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder(subject_hint);
            input.set_value(subject_text, window, cx);
            input
        });
        let description = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx).placeholder(description_hint);
            input.set_value(description_text, window, cx);
            input
        });
        let state = cx.new(|_| ReportState::default());
        check_route(state.clone(), window.window_handle(), &context, cx);
        window.open_dialog(cx, move |dialog, _window, cx| {
            let form = Form {
                subject: subject.clone(),
                description: description.clone(),
                state: state.clone(),
                context: context.clone(),
            };
            // Escape and the backdrop would discard what was typed; the close
            // button goes too while filing, which can't be cancelled.
            let sending = state.read(cx).sending;
            dialog
                .keyboard(false)
                .overlay_closable(false)
                .close_button(!sending)
                .title(text(context.lookup, keys::TITLE))
                .w(px(440.))
                .content(move |content, _window, cx| content.child(form.clone().render(cx)))
        });
    });
}

/// Finds out off the UI thread whether `gh` is ready, then redraws the dialog
/// to say which way Report will go.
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
