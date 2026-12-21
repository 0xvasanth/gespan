//! Settings › Git › Code review's "Reviewer for <project>" card (V3 E1):
//! the review's system automation and system Pilot with their counts, then
//! what the user may tune: the reviewer model, where findings go, and
//! whether it learns.
//!
//! Every value is the review automation's own (`automations::system`), the
//! one Automations edits too: a change here goes to the Shell as
//! [`SettingsEvent::TuneCodeReview`] or [`SettingsEvent::CodeReviewLearning`],
//! never into a second copy.
use crate::settings::{SettingsEvent, SettingsView, quiet};
use gespan_core::{
    automations::{review_setup::WhichPrs, system::ReviewSettings},
    provider::Kind,
    review_policy::{ReviewResults, supported_results},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};

/// One repo's system code review, as Settings › Git shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodeReviewRow {
    /// `repo_key`, e.g. `github:acme/app`.
    pub repo: String,
    pub id: String,
    pub cwd: String,
    pub enabled: bool,
    /// Its reviewer learns from comments: off once the switch turns it off,
    /// on for a review the Review button made.
    pub learns: bool,
    /// The repo's reviewer Pilot, which learns from your corrections.
    pub reviewer: Option<String>,
    /// When it reviews, the reviewer and where findings go, as the
    /// automation holds them. `None` for one that no longer reads as a
    /// review (its triggers were changed outside Gespan).
    pub settings: Option<ReviewSettings>,
    /// Its runs in the last seven days.
    pub runs_this_week: usize,
    /// The rules its reviewer has learned.
    pub rules: usize,
}

/// A change to one of a review's settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReviewTune {
    When(WhichPrs),
    Reviewer { harness: String, model: String },
    Findings(ReviewResults),
}

impl ReviewTune {
    pub(crate) fn apply(self, settings: &mut ReviewSettings) {
        match self {
            Self::When(which) => settings.which = which,
            Self::Reviewer { harness, model } => {
                settings.harness = harness;
                settings.model = model;
            }
            Self::Findings(results) => settings.results = results,
        }
    }
}

/// When a review starts, in the Reviews column's words: its option id and
/// label. Which ones a repo offers, and in what order, is core's
/// `which_choices`; this only words them, so a new choice fails to compile
/// here until it has words.
pub(super) fn when_words(which: WhichPrs) -> (&'static str, &'static str) {
    match which {
        WhichPrs::ReviewRequested => ("review-requested", "When I'm asked"),
        WhichPrs::Opened => ("opened", "New PRs"),
        WhichPrs::OpenedAndDrafts => ("opened-and-drafts", "New PRs and drafts"),
        WhichPrs::CommentCommand => ("comment-command", "On \u{201c}/gespan review\u{201d}"),
    }
}

/// Where findings go, in the card's words: the segment's id, its word and
/// what it means. Which ones a reviewer offers is core's
/// `supported_results`.
pub(super) fn findings_words(results: ReviewResults) -> (&'static str, &'static str, &'static str) {
    match results {
        ReviewResults::Gespan => (
            "gespan",
            "Into Files",
            "Into Files keeps everything in Gespan until you submit.",
        ),
        ReviewResults::Draft => (
            "draft",
            "Draft",
            "Drafts a review in Gespan for you to approve before it is posted.",
        ),
        ReviewResults::Pending => (
            "pending",
            "Pending review",
            "Leaves a pending review on the pull request, each finding on its line, for you to submit.",
        ),
        ReviewResults::Post => (
            "post",
            "Post",
            "Posts the review straight away. Posted reviews skip your approval.",
        ),
    }
}

/// The rows of a reviewer card, in order. A new setting is one variant
/// and its arm in [`SettingsView::reviewer_row`]. Lane B's "Skip drafts and
/// bots", once stored on the review, joins here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardRow {
    Automation,
    Pilot,
    Model,
    Findings,
    Learn,
}

impl CardRow {
    pub(super) const ALL: [Self; 5] = [
        Self::Automation,
        Self::Pilot,
        Self::Model,
        Self::Findings,
        Self::Learn,
    ];
}

/// "1 run", "14 runs".
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The automation row's line.
pub(super) fn automation_line(review: &CodeReviewRow) -> String {
    let runs = count(review.runs_this_week, "run", "runs");
    if review.enabled {
        format!("Automation · runs read-only on each PR · {runs} this week")
    } else {
        format!("Automation · paused · {runs} this week")
    }
}

/// The Pilot row's line.
pub(super) fn pilot_line(review: &CodeReviewRow) -> String {
    let rules = count(review.rules, "rule", "rules");
    if review.learns {
        format!("Pilot · {rules} learned from your reviews and maintainers' comments")
    } else {
        format!("Pilot · {rules} learned · learning paused, keeps what it learned")
    }
}

/// A model choice's value: its provider and model.
fn model_value(harness: &str, model: &str) -> String {
    format!("{harness}\u{1f}{model}")
}

/// The provider and model a [`model_value`] names.
fn model_of(value: &str) -> Option<(String, String)> {
    let (harness, model) = value.split_once('\u{1f}')?;
    Some((harness.to_owned(), model.to_owned()))
}

/// The reviewer models to offer: every model of every provider Settings
/// knows, the review's own first if no catalog has it.
pub(super) fn model_choices(
    catalogs: &std::collections::HashMap<String, Vec<(String, String)>>,
    harness: &str,
    model: &str,
) -> Vec<(String, SharedString)> {
    let mut out: Vec<(String, SharedString)> = Vec::new();
    for kind in Kind::ALL {
        for (id, label) in catalogs.get(kind.id()).into_iter().flatten() {
            out.push((
                model_value(kind.id(), id),
                format!("{} · {label}", kind.label()).into(),
            ));
        }
    }
    let current = model_value(harness, model);
    if !out.iter().any(|(value, _)| *value == current) {
        let name = if model.is_empty() { "default" } else { model };
        out.insert(
            0,
            (
                current,
                format!("{} · {name}", Kind::from_id(harness).label()).into(),
            ),
        );
    }
    out
}

impl SettingsView {
    /// One row of `review`'s card.
    pub(super) fn reviewer_row(
        &self,
        row: CardRow,
        first: bool,
        ix: usize,
        review: &CodeReviewRow,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let repo = review.repo.clone();
        let (_, name) = review.repo.split_once(':').unwrap_or(("", &review.repo));
        let name = name.to_owned();
        let project = super::folder_name(&review.cwd);
        let element = match row {
            CardRow::Automation => {
                let automation = review.id.clone();
                system_row(
                    first,
                    "Review pull requests",
                    automation_line(review),
                    quiet::button(("settings-review-open", ix), "Open", quiet::Weight::Ghost)
                        .debug_selector(move || format!("settings-review-open-{ix}"))
                        .aria_label(format!("Open the code review of {name} in Automations"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::OpenAutomation(automation.clone()))
                        })),
                )
                .into_any_element()
            }
            CardRow::Pilot => {
                let pilot = review.reviewer.clone()?;
                system_row(
                    first,
                    format!("Reviewer · {project}"),
                    pilot_line(review),
                    quiet::button(("settings-review-pilot", ix), "Open", quiet::Weight::Ghost)
                        .debug_selector(move || format!("settings-review-pilot-{ix}"))
                        .aria_label(format!("Open the reviewer Pilot of {name}"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::OpenPilot(pilot.clone()))
                        })),
                )
                .into_any_element()
            }
            CardRow::Model => {
                let settings = review.settings.as_ref()?;
                let options = model_choices(&self.ctx.catalogs, &settings.harness, &settings.model)
                    .into_iter()
                    .map(|(value, label)| (value, label, None))
                    .collect();
                let select = self.select(
                    format!("review-model-{ix}"),
                    "Reviewer model",
                    &model_value(&settings.harness, &settings.model),
                    options,
                    Some(220.),
                    cx,
                    move |_, value, cx| {
                        if let Some((harness, model)) = model_of(&value) {
                            cx.emit(SettingsEvent::TuneCodeReview {
                                repo: repo.clone(),
                                tune: ReviewTune::Reviewer { harness, model },
                            })
                        }
                    },
                );
                quiet::row(first)
                    .child(quiet::label("Reviewer model", None).flex_1())
                    .child(select)
                    .into_any_element()
            }
            CardRow::Findings => {
                let settings = review.settings.as_ref()?;
                let choices = supported_results(Kind::from_id(&settings.harness));
                let (.., meaning) = findings_words(settings.results);
                let track = quiet::segmented(("settings-review-findings", ix), "Findings go")
                    .children(choices.iter().map(|&results| {
                        let (id, word, _) = findings_words(results);
                        let repo = repo.clone();
                        quiet::option(
                            SharedString::from(format!("settings-review-findings-{ix}-{id}")),
                            word,
                            results == settings.results,
                        )
                        .debug_selector(move || format!("settings-review-findings-{ix}-{id}"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::TuneCodeReview {
                                repo: repo.clone(),
                                tune: ReviewTune::Findings(results),
                            })
                        }))
                    }));
                quiet::row(first)
                    .child(
                        quiet::label("Findings go", Some(meaning.into()))
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(track)
                    .into_any_element()
            }
            CardRow::Learn => {
                let on = review.learns;
                quiet::row(first)
                    .child(
                        quiet::label(
                            "Learn from reviews",
                            Some(
                                "Your add, edit and dismiss choices, and comments from people with push access. Never the PR's own text."
                                    .into(),
                            ),
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(
                        quiet::switch(("settings-review-learn", ix), "Learn from reviews", on)
                            .debug_selector(move || format!("settings-review-learn-{ix}"))
                            .cursor_pointer()
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(SettingsEvent::CodeReviewLearning {
                                    repo: repo.clone(),
                                    on: !on,
                                })
                            })),
                    )
                    .into_any_element()
            }
        };
        Some(element)
    }
}

/// A row for something Gespan made and keeps (`SYSTEM`), with its action.
fn system_row(
    first: bool,
    title: impl Into<SharedString>,
    description: String,
    action: impl IntoElement,
) -> Div {
    quiet::row(first)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(quiet::label(title, None).flex_initial())
                        .child(quiet::chip("SYSTEM", crate::glass::Tone::Muted)),
                )
                .child(quiet::wrap(description)),
        )
        .child(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(enabled: bool, learns: bool, runs: usize, rules: usize) -> CodeReviewRow {
        CodeReviewRow {
            repo: "github:acme/app".into(),
            id: "r".into(),
            cwd: "/work/app".into(),
            enabled,
            learns,
            reviewer: None,
            settings: None,
            runs_this_week: runs,
            rules,
        }
    }

    #[test]
    fn the_card_counts_runs_and_rules_and_says_when_it_is_paused() {
        assert_eq!(
            automation_line(&review(true, true, 14, 9)),
            "Automation · runs read-only on each PR · 14 runs this week"
        );
        assert_eq!(
            automation_line(&review(false, true, 1, 0)),
            "Automation · paused · 1 run this week"
        );
        assert_eq!(
            pilot_line(&review(true, true, 0, 1)),
            "Pilot · 1 rule learned from your reviews and maintainers' comments"
        );
        assert_eq!(
            pilot_line(&review(true, false, 0, 9)),
            "Pilot · 9 rules learned · learning paused, keeps what it learned"
        );
    }

    #[test]
    fn a_tune_changes_only_its_own_setting() {
        let mut settings = ReviewSettings {
            which: WhichPrs::Opened,
            harness: "claude".into(),
            model: "opus".into(),
            results: ReviewResults::Gespan,
            enabled: true,
        };
        let before = settings.clone();
        ReviewTune::When(WhichPrs::CommentCommand).apply(&mut settings);
        assert_eq!(settings.which, WhichPrs::CommentCommand);
        assert_eq!(
            (settings.model.as_str(), settings.results),
            ("opus", before.results)
        );
        ReviewTune::Findings(ReviewResults::Pending).apply(&mut settings);
        assert_eq!(settings.results, ReviewResults::Pending);
        ReviewTune::Reviewer {
            harness: "codex".into(),
            model: "gpt".into(),
        }
        .apply(&mut settings);
        assert_eq!(
            (settings.harness.as_str(), settings.model.as_str()),
            ("codex", "gpt")
        );
        assert!(settings.enabled, "a tune never turns a review on or off");
    }

    #[test]
    fn the_model_picker_offers_every_known_model_and_always_the_current_one() {
        let catalogs = std::collections::HashMap::from([(
            "claude".to_string(),
            vec![
                ("opus".to_string(), "Opus".to_string()),
                ("sonnet".to_string(), "Sonnet".to_string()),
            ],
        )]);
        let choices = model_choices(&catalogs, "claude", "opus");
        let labels: Vec<_> = choices.iter().map(|(_, l)| l.to_string()).collect();
        assert_eq!(labels, ["Claude Code · Opus", "Claude Code · Sonnet"]);
        // Each choice says which provider runs it, models with any name.
        for (value, _) in &choices {
            let (harness, _) = model_of(value).unwrap();
            assert_eq!(harness, "claude");
        }
        assert_eq!(
            model_of(&model_value("codex", "gpt-5 · high")),
            Some(("codex".into(), "gpt-5 · high".into()))
        );
        assert_eq!(model_of("no separator"), None);
        // A model no catalog lists (not loaded yet) is still shown, first.
        let choices = model_choices(&catalogs, "codex", "gpt-x");
        assert_eq!(choices[0].0, model_value("codex", "gpt-x"));
        assert_eq!(choices.len(), 3);
    }

    #[test]
    fn every_choice_has_its_own_id() {
        let which = [
            WhichPrs::ReviewRequested,
            WhichPrs::Opened,
            WhichPrs::OpenedAndDrafts,
            WhichPrs::CommentCommand,
        ];
        let mut ids: Vec<_> = which.map(|w| when_words(w).0).to_vec();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), which.len());
        let results = [
            ReviewResults::Gespan,
            ReviewResults::Draft,
            ReviewResults::Pending,
            ReviewResults::Post,
        ];
        let mut ids: Vec<_> = results.map(|r| findings_words(r).0).to_vec();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), results.len());
    }
}
