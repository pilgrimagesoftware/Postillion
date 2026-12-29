use gpui_kit::{App, AppContext as _, Empty, TestAppContext, WindowOptions};

use super::{OpenReport, ReportWindow, open};
use crate::report::Config;
use crate::ui::state::{ReportState, Route};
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

/// The window opens asynchronously, so the later calls find none to raise.
#[gpui_kit::test]
fn quick_calls_open_one_window_and_keep_the_first_prefill(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        open(cx, context(), None);
        open(cx, context(), Some(Prefill::of("first", None)));
        open(cx, context(), Some(Prefill::of("second", None)));
    });
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    let subject = report(cx, |view, cx| {
        view.form.subject.read(cx).value().to_string()
    });
    assert_eq!(subject, "first");
}

/// The window exists before the waiting calls are applied to it.
#[gpui_kit::test]
fn a_call_once_the_window_exists_does_not_overtake_a_waiting_one(cx: &mut TestAppContext) {
    init(cx);
    let _late = cx.update(|cx| {
        cx.observe_global::<OpenReport>(|cx| {
            open(cx, context(), Some(Prefill::of("late", None)));
        })
    });
    cx.update(|cx| {
        open(cx, context(), None);
        open(cx, context(), Some(Prefill::of("first", None)));
    });
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    let subject = report(cx, |view, cx| {
        view.form.subject.read(cx).value().to_string()
    });
    assert_eq!(subject, "first");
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
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Empty))
            .detach();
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
    assert!(!cx.has_pending_prompt());
}

#[gpui_kit::test]
fn escape_keeps_a_window_with_typed_text(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    cx.simulate_input(handle, "typed");
    press_escape(cx);
    assert!(cx.has_pending_prompt());
    assert_eq!(cx.windows().len(), 1);
}

#[gpui_kit::test]
fn closing_a_touched_window_asks_and_obeys_the_answer(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    cx.simulate_input(handle, "typed");

    // Title bar, then Cancel's path; "Keep Editing" leaves the window.
    assert!(!close_requested(cx));
    cx.simulate_prompt_answer("Keep Editing");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);

    let view = cx.update(|cx| cx.global::<OpenReport>().view.upgrade().expect("open"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.close(window, cx))
    })
    .unwrap();
    cx.simulate_prompt_answer("Discard");
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn escape_keeps_a_window_with_a_chosen_kind_log_or_screenshot(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    let state = report(cx, |view, _| view.form.state.clone());
    let changes: [fn(&mut ReportState); 3] = [
        |state| state.kind = 1,
        |state| state.attached = vec![0],
        |state| state.screenshots = vec!["a.png".into()],
    ];
    for change in changes {
        state.update(cx, |state, _| {
            *state = ReportState::default();
            change(state);
        });
        press_escape(cx);
        assert_eq!(cx.windows().len(), 1);
        cx.simulate_prompt_answer("Keep Editing");
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_gh_failure_without_a_browser_fallback_keeps_the_text(cx: &mut TestAppContext) {
    init(cx);
    let mut context = context();
    context.config.features.browser_fallback = false;
    let prefill = Prefill::of("Crash", Some("detail"));
    cx.update(|cx| open(cx, context, Some(prefill)));
    cx.run_until_parked();
    let form = report(cx, |view, _| view.form.clone());
    // `gh_path` is empty, so filing fails.
    form.state.update(cx, |state, _| state.route = Route::Gh);
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    cx.update_window(handle, |_, window, cx| form.report(window, cx))
        .unwrap();
    cx.run_until_parked();

    assert_eq!(cx.windows().len(), 1);
    assert!(!form.state.read_with(cx, |state, _| state.sending));
    let subject = report(cx, |view, cx| {
        view.form.subject.read(cx).value().to_string()
    });
    assert_eq!(subject, "Crash");
}

#[gpui_kit::test]
fn the_description_takes_the_height_the_window_gains(cx: &mut TestAppContext) {
    init(cx);
    open_with(cx, None);
    let handle = cx.update(|cx| cx.global::<OpenReport>().window);
    let mut window = gpui_kit::VisualTestContext::from_window(handle, cx);
    let mut height_at = |height: f32| {
        window.simulate_resize(gpui_kit::size(gpui_kit::px(560.), gpui_kit::px(height)));
        window.run_until_parked();
        window
            .debug_bounds("report-issue-description")
            .expect("drawn")
            .size
            .height
    };
    let short = height_at(900.);
    let tall = height_at(1200.);
    assert_eq!(tall - short, gpui_kit::px(300.));
}
