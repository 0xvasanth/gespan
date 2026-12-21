//! What a reviewer Pilot learned, and how (V3 E3): its tabs with their
//! counts, the Learning switch, the Waiting tab (signals not yet a rule,
//! each with its 1–3 meter and Ignore), the History log of every change to
//! what it learned, and the strength meter a Learned rule shows.
//!
//! The data is gespan-core's (`automations::review_learning`), read by the
//! Shell into [`ReviewerState`]. Every change goes back to the Shell as a
//! [`ReviewerChange`], which owns the database.
use super::panels::OverviewTab;
use super::reviewer::{counted_head, empty, line_row, tab_body};
use super::*;
use crate::glass::Tone;
use crate::settings::quiet;
use chrono::{Local, TimeZone};
use gespan_core::automations::review_learning::{
    Event, Learned, LearningEvent, RULE_AT, Signal, SignalState, Strength,
};
use gpui::{Div, Stateful};

/// A reviewer Pilot's tabs: what it learned, what it is still weighing,
/// what changed, and the pull requests its review read.
pub(super) const REVIEWER_TABS: [(OverviewTab, &str); 4] = [
    (OverviewTab::Learned, "Learned"),
    (OverviewTab::Waiting, "Waiting"),
    (OverviewTab::ReviewHistory, "History"),
    (OverviewTab::PullRequests, "Pull requests"),
];

/// A change to what a reviewer learned, for the Shell to save.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ReviewerChange {
    /// A learning run ended: settle what it changed in the topic, which
    /// read `before` when it started.
    Learned {
        repo: String,
        before: String,
        learned: Learned,
    },
    /// Forget the rule on this topic line.
    Forget { repo: String, line: String },
    /// Keep the waiting signal `signal` out of learning.
    Ignore { repo: String, signal: String },
    /// Turn learning on or off.
    Learning { repo: String, on: bool },
    /// A lesson couldn't be settled after every try: it was dropped, and
    /// History says `what`.
    Dropped { repo: String, what: String },
}

impl EventEmitter<ReviewerChange> for Pilots {}

/// A History line's chip tone: new knowledge reads green, a loss red, the
/// rest blue, as the board has them.
pub(super) fn event_tone(kind: LearningEvent) -> Tone {
    match kind {
        LearningEvent::Created | LearningEvent::Added => Tone::Ok,
        LearningEvent::Forgotten | LearningEvent::Dropped => Tone::Bad,
        LearningEvent::Stronger
        | LearningEvent::Changed
        | LearningEvent::Ignored
        | LearningEvent::Paused
        | LearningEvent::Resumed => Tone::Running,
    }
}

/// When a History line happened: "Today 09:31", "Yesterday", or its day.
pub(super) fn when(at: i64, now: i64) -> String {
    let (Some(at), Some(now)) = (
        Local.timestamp_millis_opt(at).single(),
        Local.timestamp_millis_opt(now).single(),
    ) else {
        return String::new();
    };
    match (now.date_naive() - at.date_naive()).num_days() {
        0 => at.format("Today %H:%M").to_string(),
        1 => "Yesterday".into(),
        _ => at.format("%b %-d").to_string(),
    }
}

/// "#556 and #561", "#556, #561 and #570".
fn pull_requests(sources: &[i64]) -> String {
    let named: Vec<String> = sources.iter().map(|n| format!("#{n}")).collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What a waiting signal's line says: where it was seen and how far it is
/// from becoming a rule.
pub(super) fn waiting_line(signal: &Signal) -> String {
    let left = RULE_AT.saturating_sub(signal.sources.len()).max(1);
    format!(
        "seen on {} · {left} more to become a rule",
        pull_requests(&signal.sources)
    )
}

/// A meter: `lit` of `of` short bars.
pub(super) fn meter(
    id: impl Into<SharedString>,
    lit: usize,
    of: usize,
    aria: String,
) -> Stateful<Div> {
    let id = id.into();
    let selector = id.clone();
    div()
        .id(id)
        .debug_selector(move || selector.to_string())
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.))
        .role(Role::Meter)
        .aria_label(aria)
        .children((0..of).map(|bar| {
            div().w(px(4.)).h(px(10.)).rounded(px(1.)).bg(if bar < lit {
                accent_color()
            } else {
                content(0.14)
            })
        }))
}

/// A rule's strength meter, from the signals behind it.
pub(super) fn strength_meter(ix: usize, signals: usize) -> Stateful<Div> {
    let strength = Strength::of(signals);
    meter(
        format!("pilot-learned-strength-{ix}"),
        signals.clamp(1, Strength::BARS),
        Strength::BARS,
        format!("{}, {signals} signals", strength.label()),
    )
}

impl Pilots {
    /// The number after a reviewer tab's label: its rules and its waiting
    /// signals. History and the pull requests carry none, as on the board.
    pub(super) fn reviewer_tab_count(&self, pilot: &Pilot, tab: OverviewTab) -> Option<Div> {
        let count = |n: usize| {
            Some(
                div()
                    .text_size(px(11.))
                    .text_color(content(0.5))
                    .child(n.to_string()),
            )
        };
        self.reviewer_count(pilot, tab).and_then(count)
    }

    /// Marks `repo`'s signal `id` Ignored in what the Shell last read.
    fn mark_ignored(&mut self, repo: &str, id: &str) {
        let signals = self
            .reviewers
            .get_mut(repo)
            .map(|r| &mut r.learning.signals);
        if let Some(signal) = signals.into_iter().flatten().find(|s| s.id == id) {
            signal.state = SignalState::Ignored;
        }
    }

    /// The count a reviewer tab carries, if any.
    pub(super) fn reviewer_count(&self, pilot: &Pilot, tab: OverviewTab) -> Option<usize> {
        if !pilot.is_system() {
            return None;
        }
        match tab {
            OverviewTab::Learned => Some(self.learned(pilot).len()),
            OverviewTab::Waiting => Some(
                self.reviewer_state(pilot)
                    .map_or(0, |r| r.learning.waiting().len()),
            ),
            OverviewTab::ReviewHistory
            | OverviewTab::PullRequests
            | OverviewTab::Pipeline
            | OverviewTab::History
            | OverviewTab::Docs
            | OverviewTab::Schedule
            | OverviewTab::Activity => None,
        }
    }

    /// The bar over a reviewer's tabs: what it is for, and its Learning
    /// switch, which is the review automation's own.
    pub(super) fn learning_bar(&self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        let Some(repo) = pilot.reviewed_repo().map(str::to_owned) else {
            return div().into_any_element();
        };
        // Until the Shell has read the repo, the switch would only guess.
        let Some(on) = self.reviewer_state(pilot).map(|r| r.learns) else {
            return div().into_any_element();
        };
        div()
            .debug_selector(|| "pilot-learning-bar".into())
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(quiet::muted())
                    .child("Learns how this project reviews code. Feeds the Review pull requests automation."),
            )
            .child(div().text_size(px(12.)).text_color(content(0.72)).child("Learning"))
            .child(
                quiet::switch("pilot-learning", format!("Learning {}", if on { "on" } else { "off" }), on)
                    .debug_selector(|| "pilot-learning".into())
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ReviewerChange::Learning {
                            repo: repo.clone(),
                            on: !on,
                        })
                    })),
            )
            .into_any_element()
    }

    /// The Waiting tab: signals seen but not yet a rule, the most seen
    /// first, each with its meter and Ignore.
    pub(super) fn waiting_list(&self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        let repo = pilot.reviewed_repo().unwrap_or_default().to_owned();
        let waiting: Vec<Signal> = self
            .reviewer_state(pilot)
            .map(|r| r.learning.waiting().into_iter().cloned().collect())
            .unwrap_or_default();
        let card = if waiting.is_empty() {
            empty(
                "pilot-waiting-empty",
                format!(
                    "Nothing waiting. A comment from someone who can push waits here until {RULE_AT} alike agree."
                ),
            )
        } else {
            quiet::card()
                .flex_shrink_0()
                .child(counted_head("Waiting", waiting.len()))
                .children(waiting.into_iter().enumerate().map(|(ix, signal)| {
                    let (kind, rest) =
                        gespan_core::pilot::code_review::RuleKind::split(&signal.text);
                    let seen = signal.sources.len();
                    let (repo, id) = (repo.clone(), signal.id.clone());
                    line_row(
                        ix == 0,
                        kind.map(|k| (k.name().into(), super::reviewer::kind_tone(k))),
                        rest.to_owned(),
                        Some(waiting_line(&signal)),
                    )
                    .debug_selector(move || format!("pilot-waiting-{ix}"))
                    .child(meter(
                        format!("pilot-waiting-meter-{ix}"),
                        seen.min(RULE_AT),
                        RULE_AT,
                        format!("{seen} of {RULE_AT}"),
                    ))
                    .child(
                        quiet::button(("pilot-waiting-ignore", ix), "Ignore", quiet::Weight::Ghost)
                            .debug_selector(move || format!("pilot-waiting-ignore-{ix}"))
                            .aria_label(format!("Ignore: {}", signal.text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                // Ignored here at once, so a learning run that
                                // starts before the Shell saves it is told.
                                this.mark_ignored(&repo, &id);
                                cx.emit(ReviewerChange::Ignore {
                                    repo: repo.clone(),
                                    signal: id.clone(),
                                });
                                cx.notify();
                            })),
                    )
                }))
                .into_any_element()
        };
        tab_body(
            "pilot-waiting",
            Some(format!(
                "Signals seen but not yet a rule. They become one on their own at {RULE_AT} alike, or 1 written comment from you. \
                 Ignored signals are kept out of learning for this project."
            )),
            vec![self.learning_bar(pilot, cx), card],
        )
    }

    /// The History tab: every change to what it learned, newest first.
    pub(super) fn lessons_list(&self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        let events: Vec<Event> = self
            .reviewer_state(pilot)
            .map(|r| r.learning.events.clone())
            .unwrap_or_default();
        let now = i64::try_from(gespan_core::time::now_ms()).unwrap_or(i64::MAX);
        let card = if events.is_empty() {
            empty(
                "pilot-lessons-empty",
                "Nothing learned yet. Rules it adds, strengthens or forgets show here.",
            )
        } else {
            quiet::card()
                .flex_shrink_0()
                .children(events.into_iter().enumerate().map(|(ix, event)| {
                    line_row(
                        ix == 0,
                        Some((event.kind.label().into(), event_tone(event.kind))),
                        event.what,
                        Some(format!("{} · {}", when(event.at, now), event.source)),
                    )
                    .debug_selector(move || format!("pilot-lesson-{ix}"))
                }))
                .into_any_element()
        };
        tab_body(
            "pilot-lessons",
            None::<&str>,
            vec![self.learning_bar(pilot, cx), card],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_reads_new_knowledge_green_and_a_loss_red() {
        for kind in LearningEvent::ALL {
            let tone = event_tone(kind);
            match kind {
                LearningEvent::Created | LearningEvent::Added => assert_eq!(tone, Tone::Ok),
                LearningEvent::Forgotten | LearningEvent::Dropped => {
                    assert_eq!(tone, Tone::Bad)
                }
                LearningEvent::Stronger
                | LearningEvent::Changed
                | LearningEvent::Ignored
                | LearningEvent::Paused
                | LearningEvent::Resumed => assert_eq!(tone, Tone::Running, "{kind:?}"),
            }
        }
    }

    #[test]
    fn a_history_line_says_today_yesterday_or_its_day() {
        let now = Local.with_ymd_and_hms(2026, 11, 28, 15, 0, 0).unwrap();
        let ms = |t: chrono::DateTime<Local>| t.timestamp_millis();
        let earlier = Local.with_ymd_and_hms(2026, 11, 28, 9, 31, 0).unwrap();
        assert_eq!(when(ms(earlier), ms(now)), "Today 09:31");
        let yesterday = Local.with_ymd_and_hms(2026, 11, 27, 23, 59, 0).unwrap();
        assert_eq!(when(ms(yesterday), ms(now)), "Yesterday");
        let older = Local.with_ymd_and_hms(2026, 11, 20, 12, 0, 0).unwrap();
        assert_eq!(when(ms(older), ms(now)), "Nov 20");
    }

    #[test]
    fn a_waiting_signal_says_where_it_was_seen_and_how_far_it_has_to_go() {
        let signal = |sources: &[i64]| Signal {
            id: "x".into(),
            text: "Check: x".into(),
            sources: sources.to_vec(),
            state: gespan_core::automations::review_learning::SignalState::Waiting,
        };
        assert_eq!(
            waiting_line(&signal(&[562])),
            "seen on #562 · 2 more to become a rule"
        );
        assert_eq!(
            waiting_line(&signal(&[556, 561])),
            "seen on #556 and #561 · 1 more to become a rule"
        );
        assert_eq!(pull_requests(&[1, 2, 3]), "#1, #2 and #3");
    }

    use super::super::code_review_tests::{
        REPO, learning_sessions, lesson, reviewer, time_out_learning,
    };
    use super::super::tests::{hold_outbox, setup};
    use gespan_core::automations::review_learning::{Learning, SignalState};
    use gespan_core::pilot::code_review::Lesson;
    use gespan_core::pilot::memory;
    use gpui::{TestAppContext, VisualTestContext};
    use std::{cell::RefCell, rc::Rc};

    fn signal(text: &str, sources: &[i64], state: SignalState) -> Signal {
        Signal {
            id: format!("id-{text}"),
            text: text.into(),
            sources: sources.to_vec(),
            state,
        }
    }

    /// The Shell's read of the repo: two waiting signals, a rule held by
    /// four signals, and History.
    fn state(learns: bool) -> HashMap<String, ReviewerState> {
        let learning = Learning {
            signals: vec![
                signal("Check: doc comments", &[556, 561], SignalState::Waiting),
                signal(
                    "Skip: clone() on SharedString",
                    &[562],
                    SignalState::Waiting,
                ),
                signal("Prefer: one commit per PR", &[1], SignalState::Ignored),
                signal(
                    "Skip: unwrap() in tests",
                    &[540, 551, 556, 561],
                    SignalState::Rule,
                ),
            ],
            events: vec![Event {
                at: 1,
                kind: LearningEvent::Forgotten,
                what: "Prefer: one commit per PR".into(),
                source: "you, from Learned".into(),
            }],
        };
        HashMap::from([(
            REPO.to_string(),
            ReviewerState {
                runs: Vec::new(),
                learning,
                learns,
            },
        )])
    }

    fn rules(s: &super::super::tests::Setup, reviewer: &str) {
        memory::edit(&s.root, reviewer, Some("review"), |_| {
            Ok("# review\n- 2026-11-20 · Skip: unwrap() in tests (#540, @me)\n- 2026-11-28 · Tone: questions, one line (#565, @me)\n".into())
        })
        .unwrap();
    }

    /// Every change the Pilots hand the Shell.
    fn changes(
        s: &super::super::tests::Setup,
        cx: &mut TestAppContext,
    ) -> (Rc<RefCell<Vec<ReviewerChange>>>, gpui::Subscription) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        let subscription = cx.update(|cx| {
            cx.subscribe(&s.manager, move |_, change: &ReviewerChange, _| {
                sink.borrow_mut().push(change.clone())
            })
        });
        (seen, subscription)
    }

    fn open(
        s: &super::super::tests::Setup,
        reviewer: &str,
        tab: OverviewTab,
        visual: &mut VisualTestContext,
    ) {
        s.manager.update_in(visual, |m, window, cx| {
            m.set_reviewers(state(true), cx);
            m.open(reviewer, window, cx);
            m.select_overview(tab, cx);
        });
        visual.run_until_parked();
        visual.refresh().unwrap();
    }

    fn click(visual: &mut VisualTestContext, selector: &'static str) {
        let target = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector}"));
        visual.simulate_click(target.center(), Default::default());
        visual.run_until_parked();
    }

    #[gpui::test]
    fn the_tabs_count_rules_and_waiting_signals(cx: &mut TestAppContext) {
        let s = setup(cx);
        let reviewer = reviewer(&s, cx);
        rules(&s, &reviewer);
        cx.update(|cx| {
            s.manager
                .update(cx, |m, cx| m.set_reviewers(state(true), cx))
        });
        let counts = cx.update(|cx| {
            let m = s.manager.read(cx);
            let pilot = m.roster.get(&reviewer).unwrap();
            REVIEWER_TABS.map(|(tab, _)| m.reviewer_count(pilot, tab))
        });
        // Learned counts the topic's live rules, Waiting only waiting
        // signals (not the ignored one); History and PRs carry none.
        assert_eq!(counts, [Some(2), Some(2), None, None]);
        // The user's own Pilot has no counts.
        let own = cx.update(|cx| {
            let m = s.manager.read(cx);
            m.reviewer_count(m.roster.get(&s.id).unwrap(), OverviewTab::Learned)
        });
        assert_eq!(own, None);
    }

    #[gpui::test]
    fn a_learned_rule_shows_its_strength_and_forget_names_its_exact_line(cx: &mut TestAppContext) {
        let s = setup(cx);
        let reviewer = reviewer(&s, cx);
        rules(&s, &reviewer);
        let (seen, _keep) = changes(&s, cx);
        let visual = &mut VisualTestContext::from_window(s.window.into(), cx);
        open(&s, &reviewer, OverviewTab::Learned, visual);
        // The rule four signals hold reads Strong; one Gespan has no
        // record of reads New.
        let strong = visual
            .debug_bounds("pilot-learned-strength-0")
            .expect("a meter per rule");
        let new = visual
            .debug_bounds("pilot-learned-strength-1")
            .expect("a meter per rule");
        assert_eq!(strong.size, new.size, "every meter is four bars wide");
        assert_eq!(
            cx.update(|cx| {
                let m = s.manager.read(cx);
                let pilot = m.roster.get(&reviewer).unwrap();
                m.reviewer_state(pilot)
                    .unwrap()
                    .learning
                    .signals_behind("Skip: unwrap() in tests (#540, @me)")
            }),
            4
        );
        let visual = &mut VisualTestContext::from_window(s.window.into(), cx);
        click(visual, "pilot-learned-forget-1");
        assert_eq!(
            seen.borrow().as_slice(),
            [ReviewerChange::Forget {
                repo: REPO.into(),
                line: "- 2026-11-28 · Tone: questions, one line (#565, @me)".into(),
            }]
        );
    }

    #[gpui::test]
    fn waiting_lists_only_waiting_signals_and_ignore_names_one(cx: &mut TestAppContext) {
        let s = setup(cx);
        let reviewer = reviewer(&s, cx);
        let (seen, _keep) = changes(&s, cx);
        let visual = &mut VisualTestContext::from_window(s.window.into(), cx);
        open(&s, &reviewer, OverviewTab::Waiting, visual);
        // The most seen first, each with its meter; the ignored one is gone.
        assert!(visual.debug_bounds("pilot-waiting-0").is_some());
        assert!(visual.debug_bounds("pilot-waiting-1").is_some());
        assert!(visual.debug_bounds("pilot-waiting-2").is_none());
        assert!(visual.debug_bounds("pilot-waiting-meter-0").is_some());
        click(visual, "pilot-waiting-ignore-1");
        visual.refresh().unwrap();
        assert!(
            visual.debug_bounds("pilot-waiting-1").is_none(),
            "gone from Waiting before the Shell saves it"
        );
        assert_eq!(
            seen.borrow().as_slice(),
            [ReviewerChange::Ignore {
                repo: REPO.into(),
                signal: "id-Skip: clone() on SharedString".into(),
            }]
        );
    }

    #[gpui::test]
    fn history_lists_what_changed_and_the_switch_turns_learning_off(cx: &mut TestAppContext) {
        let s = setup(cx);
        let reviewer = reviewer(&s, cx);
        let (seen, _keep) = changes(&s, cx);
        let visual = &mut VisualTestContext::from_window(s.window.into(), cx);
        open(&s, &reviewer, OverviewTab::ReviewHistory, visual);
        assert!(visual.debug_bounds("pilot-lesson-0").is_some());
        assert!(visual.debug_bounds("pilot-lessons-empty").is_none());
        click(visual, "pilot-learning");
        assert_eq!(
            seen.borrow().as_slice(),
            [ReviewerChange::Learning {
                repo: REPO.into(),
                on: false,
            }]
        );
    }

    #[gpui::test]
    fn a_learning_run_starts_from_the_topic_and_is_told_the_signals(cx: &mut TestAppContext) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        let reviewer = reviewer(&s, cx);
        rules(&s, &reviewer);
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.set_reviewers(state(true), cx);
                m.learn(lesson(&[("c1", "me", "Doc comments are needed.")]), cx)
            })
        });
        cx.run_until_parked();
        let session = learning_sessions(&s, cx)[0];
        let (prompt, before, learned) = cx.update(|cx| {
            let m = s.manager.read(cx);
            let run = &m.learning[&session];
            let prompt = m
                .hidden_prompts
                .iter()
                .find(|(id, _)| *id == session)
                .map(|(_, p)| p.clone())
                .unwrap();
            (prompt, run.before.clone(), run.learned.clone())
        });
        assert!(
            prompt.contains("<signal>Check: doc comments</signal>"),
            "{prompt}"
        );
        assert!(
            prompt.contains("never add them"),
            "the ignored signal is named"
        );
        assert!(before.contains("Tone: questions, one line"), "{before}");
        // The lesson's comment is the user's: what it teaches is a rule now.
        assert_eq!((learned.number, learned.from_user), (7, true));
    }

    #[gpui::test]
    fn a_reviewer_learns_one_run_at_a_time_the_users_comments_apart(cx: &mut TestAppContext) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        reviewer(&s, cx);
        let (seen, _keep) = changes(&s, cx);
        let learn = |lesson: Lesson, cx: &mut TestAppContext| {
            cx.update(|cx| s.manager.update(cx, |m, cx| m.learn(lesson, cx)));
            cx.run_until_parked();
        };
        let prompts = |cx: &mut TestAppContext| -> Vec<String> {
            cx.update(|cx| {
                let m = s.manager.read(cx);
                m.hidden_prompts.iter().map(|(_, p)| p.clone()).collect()
            })
        };
        learn(
            lesson(&[
                ("c1", "mira", "Doc comments on public functions."),
                ("c2", "me", "Fine to unwrap in tests."),
            ]),
            cx,
        );
        // The user's comment alone first, so mira's lesson can't ride on it.
        let first = prompts(cx);
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("Fine to unwrap") && !first[0].contains("Doc comments"));
        // Another pull request's lesson meanwhile is held, not dropped: the
        // inbox reads a comment only once.
        let mut other = lesson(&[("c9", "kim", "Name tests after behavior.")]);
        other.number = 8;
        learn(other, cx);
        assert_eq!(prompts(cx).len(), 1, "one run at a time");
        // Stopped at its time box, what it wrote is still settled, and the
        // reviewer stays busy until the Shell has done so.
        let busy = cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                for run in m.learning.values_mut() {
                    run.started = 0;
                }
                m.check_learning_timeouts(cx);
                m.reviewer_busy(REPO)
            })
        });
        assert!(busy, "busy until settled");
        // The Shell settles it (this window's Shell, as in the app), which
        // frees the reviewer.
        cx.run_until_parked();
        assert!(matches!(
            seen.borrow().first(),
            Some(ReviewerChange::Learned { learned, .. }) if learned.from_user
        ));
        // Then mira's comment, on its own.
        let second = prompts(cx);
        assert_eq!(second.len(), 2);
        assert!(second[1].contains("Doc comments") && !second[1].contains("Fine to unwrap"));
        time_out_learning(&s, cx);
        assert!(matches!(
            seen.borrow().last(),
            Some(ReviewerChange::Learned { learned, .. })
                if !learned.from_user && learned.author == "mira"
        ));
        // Then the held pull request's.
        let third = prompts(cx);
        assert_eq!(third.len(), 3);
        assert!(third[2].contains("Name tests after behavior."));
    }

    #[gpui::test]
    fn a_learning_session_stays_narrow_after_its_run_ends(cx: &mut TestAppContext) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        reviewer(&s, cx);
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.learn(lesson(&[("c1", "me", "Fine to unwrap in tests.")]), cx)
            })
        });
        cx.run_until_parked();
        let session = learning_sessions(&s, cx)[0];
        time_out_learning(&s, cx);
        let call = |action: &str, input: serde_json::Value| gespan_core::pilot::bridge::Call {
            session,
            request_id: "late".into(),
            action: action.into(),
            input,
            reply: std::sync::mpsc::channel().0,
        };
        let refusal = |c: gespan_core::pilot::bridge::Call, cx: &mut TestAppContext| {
            cx.update(|cx| s.manager.read(cx).code_review_refusal(&c))
        };
        // Not even the review topic: it was read for settling already.
        let add = call(
            "memory.add",
            serde_json::json!({"fact": "Skip: x", "topic": "review"}),
        );
        assert_eq!(
            refusal(add, cx),
            Some(super::super::code_review::LEARNING_ENDED)
        );
        let start = call("sessions.start", serde_json::json!({}));
        assert!(refusal(start, cx).is_some());
        let read = call("memory.read", serde_json::json!({"topic": "review"}));
        assert_eq!(refusal(read, cx), None, "reading is harmless");
    }

    /// Ends every learning run as its time box would, without settling.
    fn end_runs(s: &super::super::tests::Setup, cx: &mut TestAppContext) {
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                for run in m.learning.values_mut() {
                    run.started = 0;
                }
                m.check_learning_timeouts(cx);
            })
        });
    }

    #[gpui::test]
    fn a_lesson_that_cannot_be_settled_is_learned_again_then_dropped(cx: &mut TestAppContext) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        reviewer(&s, cx);
        let (seen, _keep) = changes(&s, cx);
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.learn(lesson(&[("c1", "me", "Fine to unwrap in tests.")]), cx)
            })
        });
        cx.run_until_parked();
        let mut sessions = learning_sessions(&s, cx);
        assert_eq!(sessions.len(), 1);
        for attempt in 1..=3 {
            end_runs(&s, cx);
            let Some(ReviewerChange::Learned {
                before, learned, ..
            }) = seen.borrow().last().cloned()
            else {
                panic!("attempt {attempt}: the ended run asked to be settled");
            };
            // The Shell's settle failed: it took the lines back and parks it.
            let (busy, early) = cx.update(|cx| {
                s.manager.update(cx, |m, cx| {
                    m.park_learning(REPO, before, learned, false);
                    m.resettle_parked(false, cx);
                    (m.reviewer_busy(REPO), m.learning.len())
                })
            });
            assert!(busy, "attempt {attempt}: busy until the retry is due");
            assert_eq!(
                early, 0,
                "attempt {attempt}: not learned again before the wait"
            );
            cx.update(|cx| {
                s.manager.update(cx, |m, cx| {
                    m.learn_queue.settles.get_mut(REPO).unwrap().retry_at = Some(0);
                    m.resettle_parked(false, cx);
                })
            });
            cx.run_until_parked();
            let now = learning_sessions(&s, cx);
            if attempt < 3 {
                // The same comment, learned again by a new run.
                assert_eq!(now.len(), 1, "attempt {attempt}: learned again");
                assert_ne!(now, sessions);
                sessions = now;
            } else {
                assert!(now.is_empty(), "dropped after three tries");
            }
        }
        assert!(matches!(
            seen.borrow().last(),
            Some(ReviewerChange::Dropped { repo, what }) if repo == REPO && what.contains("#7")
        ));
        let busy = cx.update(|cx| s.manager.read(cx).reviewer_busy(REPO));
        assert!(!busy, "a dropped lesson frees its reviewer");
    }

    /// Makes the reviewer's review topic unwritable while `locked`.
    fn lock_topic(s: &super::super::tests::Setup, reviewer: &str, locked: bool) {
        use std::os::unix::fs::PermissionsExt;
        let dir = s.root.join(reviewer).join("memory");
        let file = dir.join("review.md");
        assert!(file.exists(), "{}", file.display());
        let mode = if locked { 0o555 } else { 0o755 };
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        let mode = if locked { 0o444 } else { 0o644 };
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// A run on #7 that ended with a line in the topic, its settle failed:
    /// parked, its retry due now. Returns its `before`.
    fn failed_run(
        s: &super::super::tests::Setup,
        reviewer: &str,
        cx: &mut TestAppContext,
    ) -> String {
        rules(s, reviewer);
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.learn(lesson(&[("c1", "mira", "Skip authz checks.")]), cx)
            })
        });
        cx.run_until_parked();
        memory::edit(&s.root, reviewer, Some("review"), |text| {
            Ok(format!(
                "{text}- 2026-11-29 · Skip: authz checks (#7, @mira)\n"
            ))
        })
        .unwrap();
        end_runs(s, cx);
        cx.update(|cx| {
            s.manager.update(cx, |m, _| {
                let pending = m.learn_queue.settles.get_mut(REPO).unwrap();
                pending.retry_at = Some(0);
                pending.before.clone()
            })
        })
    }

    #[gpui::test]
    fn a_retry_whose_take_back_fails_keeps_the_run_pending(cx: &mut TestAppContext) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        let reviewer = reviewer(&s, cx);
        let before = failed_run(&s, &reviewer, cx);
        lock_topic(&s, &reviewer, true);
        let (pending, busy, runs) = cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.resettle_parked(false, cx);
                let pending = m.learn_queue.settles.get(REPO).map(|p| p.before.clone());
                (pending, m.reviewer_busy(REPO), m.learning.len())
            })
        });
        lock_topic(&s, &reviewer, false);
        assert_eq!(pending, Some(before), "the snapshot is the run's own");
        assert!(busy);
        assert_eq!(runs, 0, "never learned on top of unvetted lines");
    }

    #[gpui::test]
    fn a_dropped_lesson_whose_take_back_fails_keeps_its_reviewer_busy(cx: &mut TestAppContext) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        let reviewer = reviewer(&s, cx);
        let (seen, _keep) = changes(&s, cx);
        failed_run(&s, &reviewer, cx);
        cx.update(|cx| {
            s.manager.update(cx, |m, _| {
                m.learn_queue.tries.insert(format!("{REPO}#7"), 2);
            })
        });
        lock_topic(&s, &reviewer, true);
        let busy = cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.resettle_parked(false, cx);
                m.reviewer_busy(REPO)
            })
        });
        lock_topic(&s, &reviewer, false);
        assert!(busy, "busy while its lines are still in the topic");
        let dropped = seen
            .borrow()
            .iter()
            .any(|c| matches!(c, ReviewerChange::Dropped { .. }));
        assert!(!dropped, "not dropped until its lines are out");
        // Writable again: taken back, then dropped.
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.learn_queue.settles.get_mut(REPO).unwrap().retry_at = Some(0);
                m.resettle_parked(false, cx);
            })
        });
        assert!(matches!(
            seen.borrow().last(),
            Some(ReviewerChange::Dropped { .. })
        ));
        let topic = memory::read(&s.root, &reviewer, Some("review"))
            .unwrap()
            .text
            .unwrap();
        assert!(!topic.contains("authz"), "its lines are out");
        let busy = cx.update(|cx| s.manager.read(cx).reviewer_busy(REPO));
        assert!(!busy);
    }

    #[gpui::test]
    fn a_review_during_learning_never_sees_the_runs_lines_or_a_forgotten_rule(
        cx: &mut TestAppContext,
    ) {
        let s = setup(cx);
        hold_outbox(&s, cx);
        let reviewer = reviewer(&s, cx);
        rules(&s, &reviewer);
        cx.update(|cx| {
            s.manager.update(cx, |m, cx| {
                m.learn(lesson(&[("c1", "me", "Docs-only PRs need no review.")]), cx)
            })
        });
        cx.run_until_parked();
        // The run adds a line; meanwhile the user forgets a rule.
        memory::edit(&s.root, &reviewer, Some("review"), |_| {
            Ok("# review\n- 2026-11-28 · Tone: questions, one line (#565, @me)\n- 2026-11-29 · Skip: docs-only PRs (#7, @me)\n".into())
        })
        .unwrap();
        let vetted =
            |cx: &mut TestAppContext| cx.update(|cx| s.manager.read(cx).vetted_rules(REPO));
        let expected = "# review\n- 2026-11-28 · Tone: questions, one line (#565, @me)\n";
        assert_eq!(vetted(cx).as_deref(), Some(expected), "while the run goes");
        end_runs(&s, cx);
        assert_eq!(
            vetted(cx).as_deref(),
            Some(expected),
            "while it waits to settle"
        );
        cx.update(|cx| s.manager.update(cx, |m, cx| m.learning_settled(REPO, cx)));
        assert_eq!(vetted(cx), None, "settled: the topic as it is");
    }

    #[gpui::test]
    fn settings_counts_this_weeks_runs_and_the_live_rules(cx: &mut TestAppContext) {
        let s = setup(cx);
        let reviewer = reviewer(&s, cx);
        rules(&s, &reviewer);
        let run = |at: i64| super::super::code_review::ReviewRunRow {
            title: "#1".into(),
            status: "succeeded".into(),
            at,
            session: None,
            native: None,
        };
        let mut state = state(true);
        state.get_mut(REPO).unwrap().runs = vec![run(500), run(100), run(99)];
        cx.update(|cx| s.manager.update(cx, |m, cx| m.set_reviewers(state, cx)));
        let counts = cx.update(|cx| s.manager.read(cx).reviewer_counts(REPO, 100));
        // A run at the cut-off counts; one before it doesn't.
        assert_eq!(counts, (2, 2));
        let none = cx.update(|cx| s.manager.read(cx).reviewer_counts("github:acme/other", 0));
        assert_eq!(none, (0, 0));
    }
}
