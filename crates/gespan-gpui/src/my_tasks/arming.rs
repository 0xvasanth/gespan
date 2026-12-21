//! Keeping a keyboard answer off a request the user has not seen.
//!
//! Answering opens the next task, and requests arrive while the page is
//! open. When the queue, not the user, puts another task on the card, a
//! digit or Enter typed just then was meant for what was there before: it
//! must not allow a command nobody read. So for [`ARMING`] after such a
//! change those keys do nothing. A move the user makes (J, K, a click)
//! shows them the task they asked for, and answers at once.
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

    /// Whether digit and Enter answers still wait at `now`.
    pub(super) fn arming(&self, now: Instant) -> bool {
        self.queued_at
            .is_some_and(|at| now.saturating_duration_since(at) < ARMING)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{page, show, task};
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

    /// `a` was answered elsewhere: the queue moves the card on to `b`.
    fn advance_past_a(window: WindowHandle<MyTasks>, visual: &mut VisualTestContext) {
        let b = task("b", Kind::FlowApproval, "/work/web", 5);
        show(window, visual, vec![b]);
        assert_eq!(selected(window, visual).as_deref(), Some("b"));
    }

    fn two_tasks(cx: &mut TestAppContext) -> (WindowHandle<MyTasks>, VisualTestContext) {
        let (window, mut visual) = page(cx);
        let tasks = vec![
            task("a", Kind::FlowApproval, "/work/web", 9),
            task("b", Kind::FlowApproval, "/work/web", 5),
        ];
        show(window, &mut visual, tasks);
        // The first snapshot armed the card too; let it settle.
        visual.executor().advance_clock(ARMING);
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
        show(window, &mut visual, vec![b, c]);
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
        visual.executor().advance_clock(ARMING);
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
        show(window, &mut visual, vec![request("b", 5)]);
        visual.simulate_keystrokes("enter");
        assert!(allowed.borrow().is_empty(), "Enter allowed b unseen");
        visual.executor().advance_clock(ARMING);
        visual.simulate_keystrokes("enter");
        assert_eq!(*allowed.borrow(), ["b"]);
    }
}
