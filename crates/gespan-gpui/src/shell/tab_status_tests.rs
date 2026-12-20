//! A chat tab's status: it needs you while an approval waits, here or on
//! another machine, works while its agent runs and rests otherwise.
use super::*;
use crate::shell::tests::window;
use gpui::TestAppContext;

#[gpui::test]
fn a_tab_says_whether_it_needs_you_works_or_rests(cx: &mut TestAppContext) {
    let (window, other, _) = window(cx);
    let status = |window: gpui::WindowHandle<Shell>, cx: &mut TestAppContext| {
        window
            .update(cx, |shell, _, cx| shell.tab_status(other, cx))
            .unwrap()
    };
    assert_eq!(status(window, cx), tab_status::TabStatus::Idle);
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&other].update(cx, |view, cx| {
                view.busy = true;
                cx.emit(crate::conversation::SessionChanged);
            })
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(status(window, cx), tab_status::TabStatus::Working);
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&other].update(cx, |view, cx| {
                view.set_approvals_for_test(vec![gespan_core::agent::Approval {
                    id: "a1".into(),
                    title: "Run a command?".into(),
                    detail: "git status".into(),
                    can_remember: false,
                    tool: None,
                }]);
                cx.emit(crate::conversation::SessionChanged);
            })
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(status(window, cx), tab_status::TabStatus::NeedsYou);
}

/// A chat running on another machine reports its approval through the remote
/// marks, not a live conversation here: its tab still needs you.
#[gpui::test]
fn a_tab_waiting_on_another_machine_needs_you(cx: &mut TestAppContext) {
    let (window, other, _) = window(cx);
    let status = window
        .update(cx, |shell, _, cx| {
            shell.remote_marks.insert(other, (false, true));
            shell.tab_status(other, cx)
        })
        .unwrap();
    assert_eq!(status, tab_status::TabStatus::NeedsYou);
    // A tab restored in the background has only its summary loaded.
    let status = window
        .update(cx, |shell, _, cx| {
            shell.sessions.remove(&other);
            assert!(shell.session_summaries.contains_key(&other));
            shell.tab_status(other, cx)
        })
        .unwrap();
    assert_eq!(status, tab_status::TabStatus::NeedsYou);
}
