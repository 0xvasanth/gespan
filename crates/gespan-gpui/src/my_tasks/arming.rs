//! Keeping an answer off a request the user has not seen.
//!
//! Answering opens the next task, and requests arrive while the page is
//! open. When the queue, not the user, puts another task on the card, a
//! digit or Enter typed just then was meant for what was there before: it
//! must not allow a command nobody read; nor may a double-click on an
//! answer. So for [`ARMING`] after such a change, answers by key or click
//! do nothing. A move the user makes (J, K, clicking a row) shows them the
//! task they asked for, and answers at once.
//!
//! The clock is the executor's, so tests step it without sleeping.
use std::time::{Duration, Instant};

/// How long the keys wait after the queue moved the card.
pub(crate) const ARMING: Duration = Duration::from_millis(500);

/// The task on the card and, when the queue put it there, when.
#[derive(Debug, Default)]
pub(super) struct Selection {
    key: Option<String>,
    queued_at: Option<Instant>,
}

impl Selection {
    pub(super) fn key(&self) -> Option<&String> {
        self.key.as_ref()
    }

    /// The queue put `key` on the card: when that is another task, the keys
    /// wait from `now`. Returns whether the card moved.
    pub(super) fn queue_to(&mut self, key: Option<String>, now: Instant) -> bool {
        let moved = self.key != key;
        if moved {
            self.key = key;
            self.queued_at = Some(now);
        }
        moved
    }

    /// The user picked `key` (J, K, a click, a search): it answers at once.
    pub(super) fn choose(&mut self, key: Option<String>) {
        self.key = key;
        self.queued_at = None;
    }

    /// The wait is over, however much time has passed: a test seam.
    #[cfg(test)]
    pub(super) fn settle(&mut self) {
        self.queued_at = None;
    }

    /// Whether answers, by key or click, still wait at `now`.
    pub(super) fn arming(&self, now: Instant) -> bool {
        self.queued_at
            .is_some_and(|at| now.saturating_duration_since(at) < ARMING)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{NOW, click, page, show, task};
    use super::super::*;
    use super::*;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn the_keys_wait_only_after_the_queue_moved_the_card() {
        let start = Instant::now();
        let mut selection = Selection::default();
        assert!(!selection.arming(start), "nothing armed yet");
        assert!(selection.queue_to(Some("a".into()), start));
        assert!(selection.arming(start));
        assert!(selection.arming(start + ARMING - Duration::from_millis(1)));
        assert!(
            !selection.arming(start + ARMING),
            "armed for exactly ARMING"
        );
        assert!(
            !selection.queue_to(Some("a".into()), start + ARMING),
            "the same task again is no move and starts no wait"
        );
        assert!(!selection.arming(start + ARMING));
        selection.queue_to(Some("b".into()), start);
        selection.choose(Some("c".into()));
        assert!(
            !selection.arming(start),
            "a pick of the user's answers at once"
        );
    }

    /// The Flow runs decided through the page's digit keys, in order.
    fn decisions(
        window: WindowHandle<MyTasks>,
        visual: &mut VisualTestContext,
    ) -> (Rc<RefCell<Vec<String>>>, gpui::Subscription) {
        let decided = Rc::new(RefCell::new(Vec::new()));
        let seen = decided.clone();
        let sub = window
            .update(visual, |view, window, cx| {
                view.focus.focus(window, cx);
                cx.subscribe(&cx.entity(), move |_, _, event: &Event, _| {
                    if let Event::FlowDecide { run, .. } = event {
                        seen.borrow_mut().push(run.clone());
                    }
                })
            })
            .unwrap();
        (decided, sub)
    }

    fn selected(window: WindowHandle<MyTasks>, visual: &mut VisualTestContext) -> Option<String> {
        window
            .read_with(visual, |view, _| view.selected().map(|t| t.key.clone()))
            .unwrap()
    }

    /// A new snapshot from the queue, answered straight away: unlike
    /// `show`, no time passes for the user to read it.
    fn queue(window: WindowHandle<MyTasks>, visual: &mut VisualTestContext, tasks: Vec<TaskItem>) {
        window
            .update(visual, |view, _, cx| view.set_tasks(tasks, NOW, cx))
            .unwrap();
        visual.run_until_parked();
        visual.refresh().unwrap();
    }

    /// `a` was answered elsewhere: the queue moves the card on to `b`.
    fn advance_past_a(window: WindowHandle<MyTasks>, visual: &mut VisualTestContext) {
        let b = task("b", Kind::FlowApproval, "/work/web", 5);
        queue(window, visual, vec![b]);
        assert_eq!(selected(window, visual).as_deref(), Some("b"));
    }

    fn two_tasks(cx: &mut TestAppContext) -> (WindowHandle<MyTasks>, VisualTestContext) {
        let (window, mut visual) = page(cx);
        let tasks = vec![
            task("a", Kind::FlowApproval, "/work/web", 9),
            task("b", Kind::FlowApproval, "/work/web", 5),
        ];
        show(window, &mut visual, tasks);
        (window, visual)
    }

    #[gpui::test]
    fn a_digit_right_after_the_queue_moved_on_answers_nothing(cx: &mut TestAppContext) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        advance_past_a(window, &mut visual);
        visual.simulate_keystrokes("1");
        visual.executor().advance_clock(ARMING / 2);
        visual.simulate_keystrokes("2");
        assert!(
            decided.borrow().is_empty(),
            "an answer meant for a landed on b"
        );
    }

    #[gpui::test]
    fn once_the_task_has_been_on_screen_a_moment_its_digits_answer(cx: &mut TestAppContext) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        advance_past_a(window, &mut visual);
        visual.executor().advance_clock(ARMING);
        visual.simulate_keystrokes("1");
        assert_eq!(*decided.borrow(), ["b"]);
    }

    #[gpui::test]
    fn moving_with_j_and_k_shows_the_task_and_answers_at_once(cx: &mut TestAppContext) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        visual.simulate_keystrokes("j 1");
        assert_eq!(*decided.borrow(), ["b"], "J does not arm");
        visual.simulate_keystrokes("k 2");
        assert_eq!(*decided.borrow(), ["b", "a"], "nor does K");
        // A move of the user's also ends a wait the queue started.
        advance_past_a(window, &mut visual);
        let c = task("c", Kind::FlowApproval, "/work/web", 1);
        let b = task("b", Kind::FlowApproval, "/work/web", 5);
        queue(window, &mut visual, vec![b, c]);
        visual.simulate_keystrokes("j 1");
        assert_eq!(decided.borrow().last().map(String::as_str), Some("c"));
    }

    #[gpui::test]
    fn enter_right_after_the_queue_moved_on_allows_nothing(cx: &mut TestAppContext) {
        let request = |key: &str, waited: u64| TaskItem {
            source: Source::Session(7),
            body: Body::Approval {
                approval: Box::new(gespan_core::agent::Approval {
                    id: key.into(),
                    title: "Run a command?".into(),
                    detail: "git push".into(),
                    can_remember: true,
                    tool: None,
                }),
                cwd: None,
            },
            ..task(key, Kind::Approval, "/work/web", waited)
        };
        let (window, mut visual) = page(cx);
        show(window, &mut visual, vec![request("a", 9), request("b", 5)]);
        let allowed = Rc::new(RefCell::new(Vec::new()));
        let seen = allowed.clone();
        let _sub = window
            .update(&mut visual, |view, window, cx| {
                view.focus.focus(window, cx);
                cx.subscribe(&cx.entity(), move |_, _, event: &Event, _| {
                    if let Event::Decide { request, .. } = event {
                        seen.borrow_mut().push(request.clone());
                    }
                })
            })
            .unwrap();
        queue(window, &mut visual, vec![request("b", 5)]);
        visual.simulate_keystrokes("enter");
        assert!(allowed.borrow().is_empty(), "Enter allowed b unseen");
        visual.executor().advance_clock(ARMING);
        visual.simulate_keystrokes("enter");
        assert_eq!(*allowed.borrow(), ["b"]);
    }

    #[gpui::test]
    fn a_click_right_after_the_queue_moved_on_answers_nothing_until_the_wait_is_over(
        cx: &mut TestAppContext,
    ) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        advance_past_a(window, &mut visual);
        // The second click of a double-click meant for a lands on b.
        click(&mut visual, "my-tasks-flow-approve");
        assert!(decided.borrow().is_empty(), "a click answered b unseen");
        visual.executor().advance_clock(ARMING);
        click(&mut visual, "my-tasks-flow-approve");
        assert_eq!(*decided.borrow(), ["b"]);
    }

    #[gpui::test]
    fn a_search_moves_the_card_at_once_but_a_snapshot_it_hides_the_card_from_waits(
        cx: &mut TestAppContext,
    ) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        let search = window
            .read_with(&visual, |view, _| view.search.clone())
            .unwrap();
        // The user's search hides a: the card moving to b is their doing.
        search.update(&mut visual, |input, cx| input.set_text("Task b".into(), cx));
        visual.run_until_parked();
        assert_eq!(selected(window, &mut visual).as_deref(), Some("b"));
        visual.simulate_keystrokes("1");
        assert_eq!(*decided.borrow(), ["b"]);
        // A snapshot renames b out of the search: the queue moved the card.
        let mut b = task("b", Kind::FlowApproval, "/work/web", 5);
        b.headline = "Renamed".into();
        let bb = task("bb", Kind::FlowApproval, "/work/web", 4);
        queue(window, &mut visual, vec![b, bb]);
        assert_eq!(selected(window, &mut visual).as_deref(), Some("bb"));
        visual.simulate_keystrokes("1");
        assert_eq!(*decided.borrow(), ["b"], "bb was answered unseen");
        visual.executor().advance_clock(ARMING);
        visual.simulate_keystrokes("1");
        assert_eq!(*decided.borrow(), ["b", "bb"]);
    }

    #[gpui::test]
    fn j_or_k_with_one_task_shown_does_not_end_its_wait(cx: &mut TestAppContext) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        advance_past_a(window, &mut visual);
        // b is all there is: J and K wrap onto it, moving nothing.
        visual.simulate_keystrokes("j 1 k 1");
        assert!(decided.borrow().is_empty(), "b was answered unseen");
        visual.executor().advance_clock(ARMING);
        visual.simulate_keystrokes("1");
        assert_eq!(*decided.borrow(), ["b"]);
    }

    #[gpui::test]
    fn picking_the_task_the_queue_just_showed_answers_at_once(cx: &mut TestAppContext) {
        let (window, mut visual) = two_tasks(cx);
        let (decided, _sub) = decisions(window, &mut visual);
        advance_past_a(window, &mut visual);
        // Clicking b's row in the list is the user saying they see it.
        click(&mut visual, "my-tasks-row-b");
        click(&mut visual, "my-tasks-flow-approve");
        assert_eq!(*decided.borrow(), ["b"]);
    }

    #[gpui::test]
    fn a_decision_review_click_right_after_the_queue_moved_on_decides_nothing(
        cx: &mut TestAppContext,
    ) {
        use gespan_core::decisions::{self as log, Entry};
        let proposal = |key: &str, id: i64, waited: u64| TaskItem {
            source: Source::Log,
            body: Body::Decision {
                entry: Box::new(Entry {
                    id,
                    kind: log::Kind::Decision,
                    scope: log::Scope::Project("/work/web".into()),
                    status: log::Status::Pending,
                    title: format!("Decision {id}"),
                    text: "Use Bun".into(),
                    why: String::new(),
                    user_answer: None,
                    source: log::Source::default(),
                    pinned: false,
                    supersedes: None,
                    replaced_by: None,
                    created_ms: 0,
                    decided_ms: None,
                    open_flags: 0,
                }),
                flag: None,
                similar: Vec::new(),
            },
            ..task(key, Kind::Decision, "/work/web", waited)
        };
        let (window, mut visual) = page(cx);
        show(
            window,
            &mut visual,
            vec![proposal("a", 1, 9), proposal("b", 2, 5)],
        );
        let reviewed = Rc::new(RefCell::new(Vec::new()));
        let seen = reviewed.clone();
        let _sub = window
            .update(&mut visual, |_, _, cx| {
                cx.subscribe(&cx.entity(), move |_, _, event: &Event, _| {
                    if let Event::DecisionReview { id, .. } = event {
                        seen.borrow_mut().push(*id);
                    }
                })
            })
            .unwrap();
        queue(window, &mut visual, vec![proposal("b", 2, 5)]);
        for button in ["my-tasks-review-approve", "my-tasks-review-reject"] {
            click(&mut visual, button);
        }
        assert!(reviewed.borrow().is_empty(), "b was decided unseen");
        visual.executor().advance_clock(ARMING);
        click(&mut visual, "my-tasks-review-reject");
        assert_eq!(*reviewed.borrow(), [2]);
    }
}
