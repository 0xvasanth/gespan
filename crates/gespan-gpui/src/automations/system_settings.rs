//! A system code review's settings (V3 board "ReviewAutomation"): who made
//! it and what it works with, what the user can change, and the facts Gespan
//! sets. The locked facts are one table, [`LockedFact`]; a new one is a
//! variant and its words, and the compiler finds every place it shows.
use super::editor::{panel, section, settings_row};
use super::*;
use crate::glass;

impl Automations {
    /// A system code review's settings: who made it, when it reviews, the
    /// reviewer and where findings go, then what Gespan keeps locked.
    pub(super) fn render_system_settings(
        &self,
        repo: String,
        reviewer: gpui::Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editor = self.editor.as_ref().expect("editor");
        let draft = &editor.draft;
        let which_now = self
            .automations
            .iter()
            .find(|automation| Some(&automation.id) == self.selected.as_ref())
            .and_then(system::which_of);
        // The draft's triggers change before Save; read the choice from them.
        let which = draft
            .triggers
            .as_ref()
            .and_then(|triggers| {
                let probe = Automation {
                    triggers: Some(triggers.clone()),
                    ..self
                        .automations
                        .iter()
                        .find(|automation| Some(&automation.id) == self.selected.as_ref())?
                        .clone()
                };
                system::which_of(&probe)
            })
            .or(which_now);
        let which_options: Vec<(String, String)> = system::which_choices(&repo)
            .iter()
            .filter_map(|choice| review_setup::WHICH.iter().find(|(w, ..)| w == choice))
            .map(|(_, id, label)| (id.to_string(), format!("When a pull request {label}")))
            .collect();
        let which_label = which
            .map(|which| format!("When a pull request {}", review_setup::which_label(which)))
            .unwrap_or_else(|| "Choose when".into());
        let results = draft
            .review_results
            .unwrap_or(gespan_core::review_policy::ReviewResults::Gespan);
        let allowed = review_setup::results_for(&draft.harness);
        let results_control = self
            .select_control(
                "automation-results",
                review_setup::results_label(results).into(),
                Choice::Results,
                review_setup::RESULTS
                    .iter()
                    .filter(|(r, ..)| allowed.contains(r))
                    .map(|(_, id, label)| (id.to_string(), label.to_string()))
                    .collect(),
                cx,
            )
            .debug_selector(|| "automation-results".into());
        let warning = review_setup::post_warning(results).map(|text| {
            div()
                .debug_selector(|| "automation-results-post-warning".into())
                .px(px(16.))
                .pb(px(10.))
                .text_size(px(11.))
                .text_color(content(0.6))
                .child(text)
        });
        let change = div().child(section("You can change")).child(
            panel()
                .mt(px(12.))
                .debug_selector(|| "automation-system-settings".into())
                .child(settings_row(
                    "Reviews when",
                    "What starts a review of this repo",
                    self.select_control(
                        "automation-review-when",
                        which_label,
                        Choice::ReviewWhen,
                        which_options,
                        cx,
                    )
                    .debug_selector(|| "automation-review-when".into()),
                ))
                .child(settings_row("Reviewer", "Provider and model", reviewer))
                .child(
                    settings_row(
                        "Findings go",
                        "Where each review's findings land",
                        results_control,
                    )
                    .border_b_0(),
                )
                .children(warning),
        );
        let facts = LockedFact::ALL.map(|fact| {
            locked_row(fact.label(), fact.value(&repo, &draft.cwd))
                .debug_selector(move || format!("automation-locked-{}", fact.key()))
        });
        let locked = div().child(section("Set by Gespan")).child(
            panel()
                .mt(px(12.))
                .debug_selector(|| "automation-system-locked".into())
                .children(facts),
        );
        let note = div()
            .debug_selector(|| "automation-system-note".into())
            .px(px(4.))
            .text_size(px(12.))
            .text_color(content(0.55))
            .child("Gespan made this for the repo's code review. Turning it off, here or in Settings › Git, pauses it and keeps its history.");
        let frame = |section: gpui::Div| {
            div()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .px(px(36.))
                .child(section)
        };
        div()
            .id("automation-settings-scroll")
            .debug_selector(|| "automation-settings-scroll".into())
            .track_scroll(&self.settings_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pt(px(20.))
            .pb(px(40.))
            .flex()
            .flex_col()
            .gap(px(32.))
            .child(frame(made_by(&repo, &draft.cwd)))
            .child(frame(change))
            .child(frame(locked))
            .child(frame(note))
            .into_any_element()
    }
}

/// What Gespan sets on a system review and the user cannot change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LockedFact {
    Instructions,
    RepoAndFolder,
    RunMode,
    Identity,
}

impl LockedFact {
    /// In the order the board lists them.
    pub(super) const ALL: [Self; 4] = [
        Self::Instructions,
        Self::RepoAndFolder,
        Self::RunMode,
        Self::Identity,
    ];
    /// For the row's selector.
    fn key(self) -> &'static str {
        match self {
            Self::Instructions => "instructions",
            Self::RepoAndFolder => "repo",
            Self::RunMode => "run-mode",
            Self::Identity => "identity",
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Instructions => "Instructions",
            Self::RepoAndFolder => "Repo and folder",
            Self::RunMode => "Run mode",
            Self::Identity => "Name, Duplicate, Delete",
        }
    }
    /// What it is set to, for `repo` (`host:owner/name`) reviewed in `cwd`.
    pub(super) fn value(self, repo: &str, cwd: &str) -> String {
        match self {
            Self::Instructions => "Review prompt + learned rules".into(),
            Self::RepoAndFolder => {
                let (host, name) = repo.split_once(':').unwrap_or(("", repo));
                format!("{name} on {host} · {}", project_name(cwd))
            }
            Self::RunMode => "Read-only, strict command policy".into(),
            Self::Identity => "Not available".into(),
        }
    }
}

fn locked_row(label: &'static str, value: String) -> gpui::Div {
    div()
        .min_h(px(44.))
        .px(px(16.))
        .border_b_1()
        .border_color(glass::hairline())
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(12.5))
        .text_color(content(0.62))
        .child(icon("lock", 12.))
        .child(label)
        .child(div().ml_auto().text_color(content(0.82)).child(value))
}

/// Who made the review and what it works with: "Made by Gespan for
/// acme/app in app. Works with the Reviewer · app Pilot, which learns from
/// each review."
pub(super) fn made_by_words(repo: &str, cwd: &str) -> [String; 2] {
    let name = repo.split_once(':').map_or(repo, |(_, name)| name);
    [
        format!("Made by Gespan for {name} in {}.", project_name(cwd)),
        format!(
            "Works with the {} Pilot, which learns from each review.",
            gespan_core::pilot::reviewer_name(repo)
        ),
    ]
}

fn made_by(repo: &str, cwd: &str) -> gpui::Div {
    let [made, works] = made_by_words(repo, cwd);
    div()
        .debug_selector(|| "automation-system-made-by".into())
        .px(px(4.))
        .flex()
        .flex_wrap()
        .gap_x(px(4.))
        .text_size(px(12.5))
        .text_color(content(0.62))
        .child(made)
        .child(works)
}

#[cfg(test)]
mod tests {
    use super::super::layout_tests::{Drawn, click, open, page, save_code_review};
    use super::*;

    #[test]
    fn the_locked_facts_say_what_gespan_sets_for_the_repo() {
        let rows: Vec<_> = LockedFact::ALL
            .iter()
            .map(|fact| (fact.label(), fact.value("github:acme/app", "/work/app")))
            .collect();
        assert_eq!(
            rows,
            [
                ("Instructions", "Review prompt + learned rules".to_string()),
                ("Repo and folder", "acme/app on github · app".to_string()),
                ("Run mode", "Read-only, strict command policy".to_string()),
                ("Name, Duplicate, Delete", "Not available".to_string()),
            ]
        );
    }

    #[test]
    fn made_by_names_the_repo_its_folder_and_the_reviewer_pilot() {
        assert_eq!(
            made_by_words("gitlab:acme/platform", "/work/platform-fork"),
            [
                "Made by Gespan for acme/platform in platform-fork.".to_string(),
                "Works with the Reviewer · platform Pilot, which learns from each review."
                    .to_string(),
            ]
        );
        // The same name the roster makes the reviewer with.
        // The same name the roster makes the reviewer with, long ones too.
        let mut roster = gespan_core::pilot::Roster::default();
        for repo in [
            "gitlab:acme/platform",
            "github:acme/a-repository-name-well-past-the-pilot-limit",
        ] {
            let id = roster.ensure_reviewer(repo, "/work/platform-fork");
            let made = &roster.get(&id).unwrap().name;
            assert_eq!(made, &gespan_core::pilot::reviewer_name(repo));
            assert!(made.chars().count() <= 40, "{made}");
        }
    }

    #[gpui::test]
    fn a_system_review_draws_who_made_it_and_each_locked_fact(cx: &mut gpui::TestAppContext) {
        let page = page();
        let review = save_code_review(&page, "github:acme/app", "/work/app");
        let (_window, mut visual) = open(&page, "/work/app", cx);
        click(&mut visual, &format!("automation-card-{}", review.id));
        let made = visual
            .drawn("automation-system-made-by")
            .expect("who made it");
        let change = visual.drawn("automation-system-settings").unwrap();
        assert!(made.bottom() <= change.top(), "it leads the settings");
        let mut last = change.bottom();
        for fact in LockedFact::ALL {
            let row = visual
                .drawn(&format!("automation-locked-{}", fact.key()))
                .unwrap_or_else(|| panic!("{fact:?} is not drawn"));
            assert!(row.top() >= last, "{fact:?} is out of order");
            last = row.bottom();
        }
    }
}
