use gpui_kit::{App, Empty, TestAppContext, WindowOptions};

use super::{OpenReport, ReportWindow, open};
use crate::report::Config;
use crate::ui::{Prefill, ReportContext};

fn context() -> ReportContext {
    ReportContext {
        config: Config::new("o/r").unwrap(),
        diagnostics: vec![],
        label: None,
        kinds: vec![],
        logs: vec![],
        gh_path: String::new,
        lookup: None,
        reveal: None,
        open_url: None,
    }
}

fn init(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
}

fn open_with(cx: &mut TestAppContext, prefill: Option<Prefill>) {
    cx.update(|cx| open(cx, context(), prefill));
    cx.run_until_parked();
}

fn report<R>(cx: &mut TestAppContext, read: impl FnOnce(&ReportWindow, &App) -> R) -> R {
    cx.update(|cx| {
        let view = cx.global::<OpenReport>().view.upgrade().expect("open");
        read(view.read(cx), cx)
    })
}

fn close_requested(cx: &mut TestAppContext) -> bool {
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    gpui_kit::VisualTestContext::from_window(handle, cx).simulate_close()
}

fn press_escape(cx: &mut TestAppContext) {
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn opens_with_no_other_window_and_only_once(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    open_with(cx, None);
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn a_second_open_fills_empty_fields_but_never_replaces_text(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    open_with(cx, Some(Prefill::of("first", None)));
    open_with(cx, Some(Prefill::of("second", None)));
    let subject = report(cx, |view, cx| {
        view.form.subject.read(cx).value().to_string()
    });
    assert_eq!(subject, "first");
}

#[gpui_kit::test]
fn closing_closes_only_the_report_and_it_can_reopen(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        cx.open_window(WindowOptions::default(), |_, cx| {
            gpui_kit::AppContext::new(cx, |_| Empty)
        })
        .unwrap();
    });
    open_with(cx, None);
    assert_eq!(cx.windows().len(), 2);

    assert!(close_requested(cx));
    press_escape(cx);
    assert_eq!(cx.windows().len(), 1);

    open_with(cx, None);
    assert_eq!(cx.windows().len(), 2);
}

#[gpui_kit::test]
fn the_window_cannot_be_closed_while_filing(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    let state = report(cx, |view, _| view.form.state.clone());
    state.update(cx, |state, _| state.sending = true);
    assert!(!close_requested(cx));
    assert!(!report(cx, |view, cx| view.untouched(cx)));
}

#[gpui_kit::test]
fn escape_keeps_a_window_with_typed_text(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    cx.simulate_input(handle, "typed");
    press_escape(cx);
    assert_eq!(cx.windows().len(), 1);
}
