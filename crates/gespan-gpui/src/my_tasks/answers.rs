//! The ask card's answers as one numbered list (V3 Tasks, variant A): every
//! kind of task lists its answers as data, the card draws each as the same
//! numbered row, and the digit keys pick them by number. J and K move
//! through the queue.
use super::*;
use crate::glass::{self, Button};
use gpui::{Div, SharedString, Stateful, px};

/// A tool approval's answers, in order: allowing once is the main answer,
/// allowing for the session the secondary one, denying the quiet way out.
fn approval_answers(can_remember: bool) -> Vec<(&'static str, &'static str, Button, Decision)> {
    let mut answers = vec![(
        "my-tasks-allow",
        "Allow once",
        Button::Primary,
        Decision::Allow,
    )];
    if can_remember {
        answers.push((
            "my-tasks-allow-session",
            "Allow for this session",
            Button::Glass,
            Decision::Session,
        ));
    }
    answers.push(("my-tasks-deny", "Deny", Button::Ghost, Decision::Deny));
    answers
}

/// A Flow approval's answers: approving is the main one; rejecting the quiet
/// one. The flag is whether the answer approves.
const FLOW_ANSWERS: [(&str, &str, Button, bool); 2] = [
    ("my-tasks-flow-approve", "Approve", Button::Primary, true),
    ("my-tasks-flow-reject", "Reject", Button::Ghost, false),
];

/// A draft review's answers: submitting is the main one; keeping it as a
/// draft the secondary one. The flag is whether the answer submits.
const DRAFT_ANSWERS: [(&str, &str, Button, bool); 2] = [
    (
        "my-tasks-draft-submit",
        "Submit review",
        Button::Primary,
        true,
    ),
    ("my-tasks-draft-keep", "Keep as draft", Button::Glass, false),
];

/// A Pilot choice's options: the first leads, the rest are glass.
fn choice_weight(ix: usize) -> Button {
    if ix == 0 {
        Button::Primary
    } else {
        Button::Glass
    }
}

/// What picking an answer sends.
#[derive(Clone, Debug)]
pub(super) enum Reply {
    Decide {
        session: i64,
        request: String,
        decision: Decision,
    },
    /// A Flow step; the note is read from the card's field when it is sent.
    Flow {
        run: String,
        approved: bool,
    },
    Draft {
        run: String,
        submit: bool,
    },
    Choose {
        key: String,
        pilot: String,
        text: String,
    },
}

/// One numbered answer: its selector, its words, its weight and what it sends.
#[derive(Clone)]
pub(super) struct Answer {
    pub selector: String,
    pub label: String,
    pub weight: Button,
    pub reply: Reply,
    /// Whether Enter gives this answer; its row wears the ↵ chip.
    pub enter: bool,
    /// The digit that picks it, shown on its row.
    pub number: usize,
}

/// A tool request's answers keep their digits whether or not "for this
/// session" is offered, so 3 always denies and never grants more on the
/// next request. Only the three answers in [`approval_answers`] are listed.
fn approval_number(decision: &Decision) -> usize {
    match decision {
        Decision::Allow => 1,
        Decision::Session => 2,
        Decision::Deny => 3,
        Decision::Steer(_)
        | Decision::Answer(_)
        | Decision::KeepOpen
        | Decision::Hold
        | Decision::Release => 0,
    }
}

/// The answers a task offers, in the order they are numbered. A question
/// card answers itself and a decision has its own controls, so neither
/// lists any here.
pub(super) fn answers(task: &TaskItem) -> Vec<Answer> {
    let answer = |selector: &str, label: &str, weight, reply| Answer {
        selector: selector.into(),
        label: label.into(),
        weight,
        reply,
        enter: false,
        number: 0,
    };
    let mut listed = match (&task.body, &task.source) {
        (Body::Approval { approval, .. }, Source::Session(session)) => {
            approval_answers(approval.can_remember)
                .into_iter()
                .enumerate()
                .map(|(ix, (id, label, weight, decision))| {
                    let number = approval_number(&decision);
                    let reply = Reply::Decide {
                        session: *session,
                        request: approval.id.clone(),
                        decision,
                    };
                    // Enter allows a tool request once.
                    Answer {
                        enter: ix == 0,
                        number,
                        ..answer(id, label, weight, reply)
                    }
                })
                .collect()
        }
        (Body::Flow { .. }, Source::FlowRun(run)) => FLOW_ANSWERS
            .iter()
            .map(|&(id, label, weight, approved)| {
                let reply = Reply::Flow {
                    run: run.clone(),
                    approved,
                };
                answer(id, label, weight, reply)
            })
            .collect(),
        (Body::DraftReview { .. }, Source::DraftReview { run, .. }) => DRAFT_ANSWERS
            .iter()
            .map(|&(id, label, weight, submit)| {
                let reply = Reply::Draft {
                    run: run.clone(),
                    submit,
                };
                answer(id, label, weight, reply)
            })
            .collect(),
        (Body::Choice { options }, Source::Pilot { pilot, .. }) => options
            .iter()
            .enumerate()
            .map(|(ix, option)| {
                let reply = Reply::Choose {
                    key: task.key.clone(),
                    pilot: pilot.clone(),
                    text: option.clone(),
                };
                answer(
                    &format!("my-tasks-choice-{ix}"),
                    option,
                    choice_weight(ix),
                    reply,
                )
            })
            .collect(),
        // A body that came from a source it never comes from has nothing to
        // answer with; the question and the decision answer elsewhere.
        (
            Body::Approval { .. }
            | Body::Flow { .. }
            | Body::DraftReview { .. }
            | Body::Choice { .. }
            | Body::Question(_)
            | Body::Decision { .. },
            _,
        ) => Vec::new(),
    };
    // Every other kind numbers its answers in order.
    for (ix, answer) in listed.iter_mut().enumerate() {
        if answer.number == 0 {
            answer.number = ix + 1;
        }
    }
    listed
}

/// The line under the answers: which numbers pick, and what Enter does.
pub(super) fn answers_hint(answers: &[Answer]) -> String {
    let numbers: Vec<usize> = answers.iter().map(|a| a.number).collect();
    let contiguous = numbers.windows(2).all(|pair| pair[1] == pair[0] + 1);
    let keys = match (numbers.as_slice(), contiguous) {
        ([one], _) => format!("Press {one}"),
        ([first, .., last], true) => format!("Press {first}\u{2013}{last}"),
        (_, _) => format!(
            "Press {}",
            numbers
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" or ")
        ),
    };
    match answers.iter().find(|a| a.enter) {
        Some(_) => format!("{keys} \u{b7} \u{21b5} allows once and opens the next task"),
        None => format!("{keys} \u{b7} answering opens the next task"),
    }
}

/// A key the page answers to while it, and not a field, has focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageKey {
    Next,
    Previous,
    /// Enter: allows the selected tool request once.
    Enter,
    /// A digit: the answer with that number, counted from zero.
    Answer(usize),
}

/// The page key a keystroke names, if any.
pub(super) fn page_key(key: &str) -> Option<PageKey> {
    match key {
        "j" => Some(PageKey::Next),
        "k" => Some(PageKey::Previous),
        "enter" => Some(PageKey::Enter),
        digit => digit
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=9).contains(n))
            .map(|n| PageKey::Answer(n - 1)),
    }
}

/// One answer as a numbered row: its number in a key chip, then its words.
/// The main answer is the raised one; the quiet one has no plate.
pub(super) fn answer_row(answer: &Answer) -> Stateful<Div> {
    let selector = answer.selector.clone();
    let (fill, edge) = match answer.weight {
        Button::Primary => (glass::selected_fill(), glass::edge()),
        Button::Glass => (glass::fill(), glass::edge()),
        Button::Ghost => (gpui::transparent_black(), glass::hairline()),
    };
    div()
        .id(SharedString::from(answer.selector.clone()))
        .debug_selector(move || selector.clone())
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(answer.label.clone()))
        .cursor_pointer()
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(10.))
        .border_1()
        .border_color(edge)
        .bg(fill)
        .hover(|s| s.bg(glass::hover_fill()))
        .child(
            div()
                .flex_shrink_0()
                .size(px(20.))
                .rounded(px(6.))
                .border_1()
                .border_color(glass::edge())
                .flex()
                .items_center()
                .justify_center()
                .font_family(crate::fonts::monospace())
                .text_size(px(11.))
                .text_color(content(0.7))
                .child(answer.number.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(content(0.92))
                .child(answer.label.clone()),
        )
}

impl MyTasks {
    /// Sends an answer to the shell, by key or click alike: the one way any
    /// card's answer leaves the page. Nothing while the queue just moved the
    /// card (see [`arming::Selection`]), so a press or double-click meant for
    /// the last task can't answer one nobody has seen.
    pub(super) fn send_answer(&mut self, event: Event, cx: &mut Context<Self>) {
        if !self.selected.arming(cx.background_executor().now()) {
            cx.emit(event);
        }
    }

    /// Sends a picked numbered answer through [`Self::send_answer`].
    pub(super) fn reply(&mut self, reply: Reply, cx: &mut Context<Self>) {
        let event = match reply {
            Reply::Decide {
                session,
                request,
                decision,
            } => Event::Decide {
                session,
                request,
                decision,
            },
            Reply::Flow { run, approved } => Event::FlowDecide {
                run,
                approved,
                note: self.note.read(cx).content.to_string(),
            },
            Reply::Draft { run, submit } => Event::DraftDecide { run, submit },
            Reply::Choose { key, pilot, text } => Event::Choose { key, pilot, text },
        };
        self.send_answer(event, cx);
    }

    /// J and K step through the waiting tasks, a digit picks that answer,
    /// and Enter allows the selected tool request once, as its chip says.
    /// Only while the page itself has focus: typing in the search or a note
    /// stays typing. Answers go through [`Self::reply`], which waits out
    /// [`arming::ARMING`] after the queue moved the card.
    pub(super) fn key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.modifiers.modified()
            || event.is_held
            || self.tab != Tab::Waiting
            || !self.focus.is_focused(window)
        {
            return;
        }
        let Some(key) = page_key(&event.keystroke.key) else {
            return;
        };
        let shown = self.visible(cx);
        let Some(task) = self.selected_in(&shown).cloned() else {
            return;
        };
        match key {
            PageKey::Next => self.step(1, cx),
            PageKey::Previous => self.step(-1, cx),
            PageKey::Enter => {
                if let Some(answer) = answers(&task).into_iter().find(|a| a.enter) {
                    self.reply(answer.reply, cx);
                }
            }
            PageKey::Answer(ix) => {
                if let Some(answer) = answers(&task).into_iter().find(|a| a.number == ix + 1) {
                    self.reply(answer.reply, cx);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j_and_k_move_digits_answer_and_other_keys_do_nothing() {
        assert_eq!(page_key("j"), Some(PageKey::Next));
        assert_eq!(page_key("k"), Some(PageKey::Previous));
        assert_eq!(page_key("enter"), Some(PageKey::Enter));
        assert_eq!(page_key("1"), Some(PageKey::Answer(0)));
        assert_eq!(page_key("9"), Some(PageKey::Answer(8)));
        for key in ["0", "10", "x", "space", ""] {
            assert_eq!(page_key(key), None, "{key}");
        }
    }

    fn approval(can_remember: bool) -> TaskItem {
        TaskItem {
            source: Source::Session(7),
            body: Body::Approval {
                approval: Box::new(gespan_core::agent::Approval {
                    id: "r1".into(),
                    title: "Run a command?".into(),
                    detail: "gh pr create".into(),
                    can_remember,
                    tool: None,
                }),
                cwd: None,
            },
            ..super::super::tests::task("a", Kind::Approval, "/w/gespan", 5)
        }
    }

    fn labels(task: &TaskItem) -> Vec<String> {
        answers(task).into_iter().map(|a| a.label).collect()
    }

    #[test]
    fn each_kind_numbers_its_answers_main_one_first() {
        assert_eq!(
            labels(&approval(true)),
            ["Allow once", "Allow for this session", "Deny"]
        );
        assert_eq!(labels(&approval(false)), ["Allow once", "Deny"]);
        let first = answers(&approval(false)).remove(0);
        assert!(matches!(
            first.reply,
            Reply::Decide { session: 7, ref request, decision: Decision::Allow } if request == "r1"
        ));
        let flow = super::super::tests::task("f", Kind::FlowApproval, "/w/gespan", 5);
        assert_eq!(labels(&flow), ["Approve", "Reject"]);
        let choice = TaskItem {
            source: Source::Pilot {
                pilot: "gp".into(),
                session: 3,
            },
            body: Body::Choice {
                options: vec!["main".into(), "release/0.0.3".into()],
            },
            ..flow.clone()
        };
        let picked = answers(&choice);
        assert_eq!(picked[1].selector, "my-tasks-choice-1");
        assert!(matches!(
            &picked[1].reply,
            Reply::Choose { key, pilot, text }
                if key == "f" && pilot == "gp" && text == "release/0.0.3"
        ));
    }

    #[test]
    fn deny_keeps_its_digit_when_the_session_answer_is_missing() {
        let numbers = |task: &TaskItem| answers(task).iter().map(|a| a.number).collect::<Vec<_>>();
        assert_eq!(numbers(&approval(true)), [1, 2, 3]);
        // 2 never means Deny on one request and "for this session" on the next.
        assert_eq!(numbers(&approval(false)), [1, 3]);
        assert_eq!(
            answers_hint(&answers(&approval(false))),
            "Press 1 or 3 \u{b7} \u{21b5} allows once and opens the next task"
        );
        let flow = super::super::tests::task("f", Kind::FlowApproval, "/w", 1);
        assert_eq!(numbers(&flow), [1, 2]);
    }

    #[test]
    fn a_body_from_the_wrong_source_offers_no_answers() {
        let mut stray = approval(true);
        stray.source = Source::FlowRun("run".into());
        assert!(answers(&stray).is_empty());
    }

    #[test]
    fn the_hint_counts_the_answers_and_names_enter_only_where_an_answer_takes_it() {
        let tool = answers(&approval(true));
        assert_eq!(
            tool.iter().map(|a| a.enter).collect::<Vec<_>>(),
            [true, false, false],
            "Enter allows once"
        );
        assert_eq!(
            answers_hint(&tool),
            "Press 1\u{2013}3 \u{b7} \u{21b5} allows once and opens the next task"
        );
        let flow = answers(&super::super::tests::task("f", Kind::FlowApproval, "/w", 1));
        assert!(flow.iter().all(|a| !a.enter));
        assert_eq!(
            answers_hint(&flow),
            "Press 1\u{2013}2 \u{b7} answering opens the next task"
        );
    }

    /// Each answer's label with its weight.
    fn weights<'a, T>(answers: &'a [(&'a str, &'a str, Button, T)]) -> Vec<(&'a str, Button)> {
        answers
            .iter()
            .map(|(_, label, weight, _)| (*label, *weight))
            .collect()
    }

    #[test]
    fn allowing_once_leads_an_approval_and_deny_is_the_quiet_answer() {
        let answers = approval_answers(true);
        assert!(
            weights(&answers)
                == [
                    ("Allow once", Button::Primary),
                    ("Allow for this session", Button::Glass),
                    ("Deny", Button::Ghost),
                ]
        );
        assert!(matches!(answers[0].3, Decision::Allow));
        assert!(matches!(answers[2].3, Decision::Deny));
    }

    #[test]
    fn a_tool_that_cannot_be_remembered_offers_no_session_answer() {
        let answers = approval_answers(false);
        assert!(weights(&answers) == [("Allow once", Button::Primary), ("Deny", Button::Ghost)]);
    }

    #[test]
    fn approve_leads_a_flow_step_and_reject_is_the_quiet_answer() {
        assert!(
            weights(&FLOW_ANSWERS) == [("Approve", Button::Primary), ("Reject", Button::Ghost)]
        );
        // The flag the page sends must match the word on the button.
        assert!(FLOW_ANSWERS[0].3 && !FLOW_ANSWERS[1].3);
    }

    #[test]
    fn only_a_pilot_choice_first_option_is_primary() {
        assert!(choice_weight(0) == Button::Primary);
        assert!(choice_weight(1) == Button::Glass);
        assert!(choice_weight(4) == Button::Glass);
    }
}
