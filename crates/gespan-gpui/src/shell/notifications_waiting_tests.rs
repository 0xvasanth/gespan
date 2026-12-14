//! What a waiting request raises: My tasks, the Dock badge and its notice.
use super::*;
use gpui::{TestAppContext, VisualTestContext};

#[gpui::test]
fn a_waiting_request_is_listed_on_my_tasks_with_no_toast_or_title_bar_button(
    cx: &mut TestAppContext,
) {
    let (window, first, second) = crate::shell::tests::window(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    cx.simulate_window_resize(window.into(), gpui::size(px(1280.), px(800.)));
    // Waiting in a session you're not looking at: before My tasks this
    // raised a toast, and closing it a title-bar button.
    window
        .update(cx, |shell, _, cx| {
            // Notices on, so a toast would have every chance to show.
            shell.allow_notices_for_test(true);
            let waiting = if shell.workspace.active == Some(first) {
                second
            } else {
                first
            };
            shell.sessions[&waiting].update(cx, |view, _| {
                view.set_approvals_for_test(vec![gespan_core::agent::Approval {
                    id: "a1".into(),
                    title: "Allow Bash?".into(),
                    detail: "git status".into(),
                    can_remember: false,
                    tool: None,
                }])
            });
            shell.process_notification_inputs(cx);
            cx.notify();
        })
        .unwrap();
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.refresh().unwrap();
    // No toast: the notice stack, where it used to show, stays empty.
    let stack = visual.debug_bounds("notification-stack");
    assert!(
        stack.is_none_or(|bounds| bounds.size.height < px(8.)),
        "nothing on the notice stack: {stack:?}"
    );
    assert!(
        visual.debug_bounds("waiting-requests").is_none(),
        "no title-bar waiting button"
    );
    window
        .read_with(visual, |shell, cx| {
            assert_eq!(shell.my_task_count(cx), 1, "My tasks lists it");
            assert_eq!(
                shell.notification_state.badge, 1,
                "the dock still counts it"
            );
        })
        .unwrap();
    assert!(
        visual
            .debug_bounds("sidebar-navigation-count-My tasks")
            .is_some()
    );
}

/// Render and session events both announce a waiting approval; they used
/// to word it differently ("Allow Bash?" against "Approve: Allow Bash?").
#[gpui::test]
fn an_approval_reads_the_same_from_render_and_from_events(cx: &mut TestAppContext) {
    let (window, first, second) = crate::shell::tests::window(cx);
    let approval = |id: &str| gespan_core::agent::Approval {
        id: id.into(),
        title: "Allow Bash?".into(),
        detail: "git status".into(),
        can_remember: false,
        tool: None,
    };
    let bodies = window
        .update(cx, |shell, _, cx| {
            shell.allow_notices_for_test(true);
            let waiting = if shell.workspace.active == Some(first) {
                second
            } else {
                first
            };
            let view = shell.sessions[&waiting].clone();
            view.update(cx, |view, _| {
                view.set_approvals_for_test(vec![approval("a1")])
            });
            shell.sync_notices(cx);
            view.update(cx, |view, _| {
                view.set_approvals_for_test(vec![approval("a2")])
            });
            shell.process_notification_inputs(cx);
            shell
                .notification_state
                .session_notices
                .iter()
                .filter(|notice| notice.category == "agentInput")
                .map(|notice| notice.body.clone())
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(bodies.len(), 2, "one from each path: {bodies:?}");
    assert!(bodies[0].starts_with("Approve: "), "{bodies:?}");
    assert_eq!(bodies[0], bodies[1]);
}
