//! A reviewer Pilot's panel tabs (V3 E3), in quiet cards: Learned lists its
//! rules, each led by its kind, with its strength and Forget, and Pull
//! requests splits its repo's runs into what is in queue and what finished.
//! Waiting and History are in `reviewer_learning`.
//!
//! Rule kinds come from `RuleKind`, which the learning prompt names too. Run statuses are read as the
//! Runs page reads them (`runs::live`, `runs::row::status_label`), so a new
//! one is added there.
use super::code_review::ReviewRunRow;
use super::panels::Route;
use super::reviewer_learning::{ReviewerChange, strength_meter};
use super::*;
use crate::glass::Tone;
use crate::settings::quiet;
use gespan_core::automations::review_learning::{LearnedRule, ReviewerFiles};
use gespan_core::pilot::code_review::RuleKind;
use gespan_core::time::now_ms;
use gpui::{Div, Stateful};

/// A rule kind's chip tone: an "Always" rule blocks, the rest guide.
pub(super) fn kind_tone(kind: RuleKind) -> Tone {
    match kind {
        RuleKind::Always => Tone::Bad,
        RuleKind::Check | RuleKind::Prefer | RuleKind::Skip | RuleKind::Tone => Tone::Muted,
    }
}

/// A review run's chip: the Runs page's label and tone, except that a
/// running review reads "Reviewing" and a finished one "Done": a run that
/// succeeded only finished its turn, and carries no verdict on the PR.
pub(super) fn run_chip(status: &str) -> (&'static str, Tone) {
    let label = crate::runs::row::status_label(status);
    let worded = match label {
        "Running" => "Reviewing",
        "Succeeded" => "Done",
        other => other,
    };
    (worded, Tone::of_status(label))
}

/// A scrolling tab body: an intro line over its cards. Each card must not
/// shrink (`flex_shrink_0`), or a long list clips instead of scrolling.
pub(super) fn tab_body(
    id: &'static str,
    intro: Option<impl Into<SharedString>>,
    cards: Vec<AnyElement>,
) -> AnyElement {
    div()
        .debug_selector(move || id.into())
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .p(px(12.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .children(intro.map(|text| {
            div()
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(quiet::muted())
                .child(text.into())
        }))
        .children(cards)
        .into_any_element()
}

/// A muted line standing in for an empty card.
pub(super) fn empty(id: &'static str, text: impl Into<SharedString>) -> AnyElement {
    div()
        .debug_selector(move || id.into())
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(content(0.72))
        .child(text.into())
        .into_any_element()
}

/// A card head with a count after its title.
pub(super) fn counted_head(title: &'static str, count: usize) -> Div {
    quiet::head(title).child(
        div()
            .text_size(px(11.))
            .text_color(quiet::muted())
            .child(count.to_string()),
    )
}

/// A rule or run row: a chip, its text and a muted line under it.
pub(super) fn line_row(
    first: bool,
    chip: Option<(SharedString, Tone)>,
    text: String,
    sub: Option<String>,
) -> Div {
    quiet::row(first)
        .items_start()
        .children(chip.map(|(label, tone)| div().pt(px(1.)).child(quiet::chip(label, tone))))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(content(0.92))
                        .child(text),
                )
                .children(sub.map(|sub| {
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(quiet::muted())
                        .child(sub)
                })),
        )
}

impl Pilots {
    /// The live rules in `pilot`'s review topic; none if it can't be read.
    pub(super) fn learned(&self, pilot: &Pilot) -> Vec<LearnedRule> {
        let files = ReviewerFiles {
            root: &self.root,
            pilot: &pilot.id,
        };
        files.rules().unwrap_or_else(|error| {
            tracing::warn!(%error, pilot = %pilot.id, "a reviewer's rules could not be read");
            Vec::new()
        })
    }

    /// The Learned tab: each live review rule, led by its kind, with how
    /// strongly it holds and Forget.
    pub(super) fn learned_rules(&self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        let rules = self.learned(pilot);
        let repo = pilot.reviewed_repo().unwrap_or_default().to_owned();
        let state = self.reviewer_state(pilot);
        let card = if rules.is_empty() {
            empty(
                "pilot-learned-empty",
                "No rules yet. Comment on a pull request it reviewed, saying what it got wrong or missed, and it learns.",
            )
        } else {
            let count = rules.len();
            quiet::card()
                .flex_shrink_0()
                .child(counted_head("Rules", count))
                .children(rules.into_iter().enumerate().map(|(ix, learned)| {
                    let (kind, rest) = RuleKind::split(&learned.rule);
                    let signals = state.map_or(1, |s| s.learning.signals_behind(&learned.rule));
                    let (repo, line) = (repo.clone(), learned.line.clone());
                    line_row(
                        ix == 0,
                        kind.map(|kind| (kind.name().into(), kind_tone(kind))),
                        rest.to_owned(),
                        learned.day.map(|day| format!("Learned {day}")),
                    )
                    .debug_selector(move || format!("pilot-learned-rule-{ix}"))
                    .child(strength_meter(ix, signals))
                    .child(
                        quiet::button(("pilot-learned-forget", ix), "Forget", quiet::Weight::Ghost)
                            .debug_selector(move || format!("pilot-learned-forget-{ix}"))
                            .aria_label(format!("Forget: {}", learned.rule))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ReviewerChange::Forget {
                                    repo: repo.clone(),
                                    line: line.clone(),
                                })
                            })),
                    )
                }))
                .into_any_element()
        };
        tab_body(
            "pilot-learned",
            Some(
                "Learned from your comments, and those of people who can push, on pull requests it reviewed. \
                 Every review reads these; only a learning run changes them, never a review.",
            ),
            vec![self.learning_bar(pilot, cx), card],
        )
    }

    /// The Pull requests tab: its repo's runs, what is in queue over what
    /// finished, newest first; one opens its review session.
    pub(super) fn pull_requests_list(&self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        let runs = self
            .reviewer_state(pilot)
            .map(|r| r.runs.clone())
            .unwrap_or_default();
        if runs.is_empty() {
            return tab_body(
                "pilot-reviews",
                None::<&str>,
                vec![
                    self.learning_bar(pilot, cx),
                    empty(
                        "pilot-reviews-empty",
                        "No reviews yet. Press Review on a pull request, or turn the repo's review on in Settings › Git.",
                    ),
                ],
            );
        }
        let now = now_ms();
        let (queued, finished): (Vec<_>, Vec<_>) = runs
            .into_iter()
            .enumerate()
            .partition(|(_, run)| crate::runs::live(&run.status));
        let bar = self.learning_bar(pilot, cx);
        let cards = [("In queue", queued), ("Finished", finished)]
            .into_iter()
            .filter(|(_, runs)| !runs.is_empty())
            .map(|(title, runs)| {
                quiet::card()
                    .flex_shrink_0()
                    .child(counted_head(title, runs.len()))
                    .children(
                        runs.into_iter()
                            .enumerate()
                            .map(|(row, (ix, run))| self.run_row(row == 0, ix, run, now, cx)),
                    )
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        tab_body(
            "pilot-reviews",
            None::<&str>,
            std::iter::once(bar).chain(cards).collect(),
        )
    }

    fn run_row(
        &self,
        first: bool,
        ix: usize,
        run: ReviewRunRow,
        now: u64,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ago = super::schedule_ui::ago(u64::try_from(run.at).unwrap_or(0), now);
        let (session, native) = (run.session.clone(), run.native);
        line_row(
            first,
            Some({
                let (label, tone) = run_chip(&run.status);
                (label.into(), tone)
            }),
            run.title.clone(),
            Some(ago),
        )
        .id(SharedString::from(format!("pilot-review-run-{ix}")))
        .debug_selector(move || format!("pilot-review-run-{ix}"))
        .role(Role::Button)
        .aria_label(format!("Open the review of {}", run.title))
        .cursor_pointer()
        .hover(|s| s.bg(content(0.04)))
        .on_click(cx.listener(move |this, _, _, cx| {
            // The review opens inside its reviewer's page, like a
            // History session; one not resolved yet opens in the
            // workspace.
            if let Some(id) = native {
                this.route = Some(Route::Session(id));
                cx.notify();
            } else if let Some(id) = &session {
                cx.emit(OpenRunSession(id.clone()));
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_always_rule_blocks() {
        for kind in RuleKind::ALL {
            let blocks = kind_tone(kind) == Tone::Bad;
            assert_eq!(blocks, kind == RuleKind::Always, "{kind:?}");
        }
    }

    #[test]
    fn a_review_run_reads_as_the_runs_page_says_it_in_the_reviewers_words() {
        assert_eq!(run_chip("running"), ("Reviewing", Tone::Running));
        assert_eq!(run_chip("succeeded"), ("Done", Tone::Ok));
        assert_eq!(run_chip("failed"), ("Failed", Tone::Bad));
        assert_eq!(run_chip("cancelled"), ("Cancelled", Tone::Muted));
        // Claimed but not started, or a status this build doesn't know:
        // Queued, and still in queue, as on the Runs page.
        for status in ["pending", "queued", "timed out"] {
            assert_eq!(run_chip(status), ("Queued", Tone::Running), "{status}");
            assert!(crate::runs::live(status), "{status}");
        }
    }
}
