//! A system code review's settings (V3 board "ReviewAutomation"): who made
//! it and what it works with, what the user can change, the facts Gespan
//! sets, its latest runs and how its reviewer learns. The locked facts are
//! one table, [`LockedFact`]; a new one is a variant and its words, and the
//! compiler finds every place it shows.
use super::editor::{panel, section, settings_row, toggle};
use super::*;
use crate::glass;

mod review_loop;

/// How many runs the page lists; the Recent runs tab has the rest.
const RUNS_SHOWN: usize = 3;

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
                .child(settings_row(
                    "Findings go",
                    "Where each review's findings land",
                    results_control,
                ))
                .children(warning)
                .child(self.skip_row(&repo, cx).border_b_0()),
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
            .child(frame(self.runs_list(cx)))
            .child(frame(review_loop::review_loop()))
            .child(frame(note))
            .into_any_element()
    }

    /// "Skip drafts and bots": saved as soon as it is flipped, like the
    /// automation's own On switch, since it lives in the review's role.
    fn skip_row(&self, repo: &str, cx: &mut Context<Self>) -> gpui::Div {
        let on = self
            .automations
            .iter()
            .find(|automation| Some(&automation.id) == self.selected.as_ref())
            .is_some_and(system::skip::skips_drafts_and_bots);
        let repo = repo.to_string();
        let switch = toggle("automation-skip-drafts-bots", on)
            .debug_selector(|| "automation-skip-drafts-bots".into())
            .aria_label("Skip drafts and bots")
            .aria_toggled(if on {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .on_click(
                cx.listener(move |this, _, _, cx| this.set_review_skips(repo.clone(), !on, cx)),
            );
        settings_row(
            "Skip drafts and bots",
            "Drafts and bots' pull requests aren't reviewed on their own. /gespan review and the Review button still run.",
            switch,
        )
    }

    fn set_review_skips(&mut self, repo: String, on: bool, cx: &mut Context<Self>) {
        let service = self.service.clone();
        let work = cx.background_executor().spawn(async move {
            service
                .lock()
                .map_err(|_| "Automations unavailable".to_string())?
                .set_code_review_skips(&repo, on)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Some(saved)) => {
                        if let Some(shown) = this.automations.iter_mut().find(|a| a.id == saved.id)
                        {
                            *shown = saved;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.error = Some(error),
                }
                this.refresh(cx);
            });
        })
        .detach();
    }

    /// The review's latest runs, each with its status chip, and "See all"
    /// for the Recent runs tab.
    fn runs_list(&self, cx: &mut Context<Self>) -> gpui::Div {
        let rows: Vec<_> = self.history_rows().into_iter().take(RUNS_SHOWN).collect();
        let body = if rows.is_empty() {
            panel().child(
                div()
                    .px(px(16.))
                    .py(px(18.))
                    .text_size(px(12.))
                    .text_color(content(0.45))
                    .child("No reviews yet. One starts when a pull request asks for it."),
            )
        } else {
            panel().children(rows.iter().enumerate().map(|(index, row)| {
                let session = row.session.clone();
                crate::runs::row::compact_row(
                    row,
                    index == 0,
                    cx.listener(move |_, _, _, cx| {
                        if let Some(id) = &session {
                            cx.emit(Event::OpenSession(id.clone()));
                        }
                    }),
                )
            }))
        };
        let see_all = div()
            .id("automation-system-runs-all")
            .debug_selector(|| "automation-system-runs-all".into())
            .role(Role::Link)
            .aria_label("See all runs")
            .cursor_pointer()
            .px(px(6.))
            .rounded(px(6.))
            .text_size(px(12.))
            .text_color(content(0.6))
            .hover(|s| s.bg(content(0.05)).text_color(content(1.)))
            .child("See all")
            .on_click(cx.listener(|this, _, _, cx| {
                this.history = true;
                cx.notify();
            }));
        div()
            .debug_selector(|| "automation-system-runs".into())
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section("Runs"))
                    .child(see_all),
            )
            .child(body)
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

    #[gpui::test]
    fn skip_drafts_and_bots_starts_on_and_saves_when_flipped(cx: &mut gpui::TestAppContext) {
        use gespan_core::automations::system::skip::skips_drafts_and_bots;
        let page = page();
        let review = save_code_review(&page, "github:acme/app", "/work/app");
        let (_window, mut visual) = open(&page, "/work/app", cx);
        click(&mut visual, &format!("automation-card-{}", review.id));
        let change = visual.drawn("automation-system-settings").unwrap();
        let switch = visual
            .drawn("automation-skip-drafts-bots")
            .expect("the switch is drawn");
        assert!(
            change.contains(&switch.center()),
            "it is something you can change"
        );
        let stored = |page: &super::super::layout_tests::Page| {
            page.service
                .lock()
                .unwrap()
                .code_reviews()
                .unwrap()
                .remove(0)
        };
        assert!(
            skips_drafts_and_bots(&stored(&page)),
            "on, as the board has it"
        );
        click(&mut visual, "automation-skip-drafts-bots");
        assert!(
            !skips_drafts_and_bots(&stored(&page)),
            "saved at once, no Save"
        );
        assert!(stored(&page).system.is_some(), "still a system review");
        click(&mut visual, "automation-skip-drafts-bots");
        assert!(skips_drafts_and_bots(&stored(&page)));
    }

    #[gpui::test]
    fn the_page_lists_the_latest_runs_with_their_chips(cx: &mut gpui::TestAppContext) {
        let page = page();
        let review = save_code_review(&page, "github:acme/app", "/work/app");
        let at = gespan_core::time::now_ms() as i64 - 60_000;
        let runs: Vec<_> = {
            let mut service = page.service.lock().unwrap();
            let mut runs = Vec::new();
            for (offset, status) in [(0, "failed"), (1, "succeeded"), (2, "succeeded"), (3, "")] {
                let run = service.run_now(&review.id, at + offset * 1_000).unwrap();
                if !status.is_empty() {
                    service
                        .update_run(&run.id, status, None, None, at + offset * 1_000 + 500)
                        .unwrap();
                }
                runs.push(run);
            }
            runs
        };
        let (window, mut visual) = open(&page, "/work/app", cx);
        click(&mut visual, &format!("automation-card-{}", review.id));
        let locked = visual.drawn("automation-system-locked").unwrap();
        let list = visual
            .drawn("automation-system-runs")
            .expect("the runs list");
        assert!(list.top() >= locked.bottom(), "it follows Set by Gespan");
        // The newest three, newest first; the oldest waits in Recent runs.
        let mut last = list.top();
        for run in runs.iter().rev().take(RUNS_SHOWN) {
            let row = visual
                .drawn(&format!("runs-compact-{}", run.id))
                .unwrap_or_else(|| panic!("run {} is not listed", run.id));
            assert!(row.top() >= last, "newest first");
            last = row.bottom();
        }
        assert!(
            visual
                .drawn(&format!("runs-compact-{}", runs[0].id))
                .is_none()
        );
        // Each row reads the runs module's own words for its status.
        let chips: Vec<String> = window
            .update(&mut visual, |view, _, _| {
                view.history_rows()
                    .into_iter()
                    .take(RUNS_SHOWN)
                    .map(|row| row.chip())
                    .collect()
            })
            .unwrap();
        assert_eq!(chips, ["Queued", "Succeeded", "Succeeded"]);
        click(&mut visual, "automation-system-runs-all");
        assert!(
            window
                .update(&mut visual, |view, _, _| view.history)
                .unwrap(),
            "See all opens Recent runs"
        );
    }

    #[gpui::test]
    fn a_review_without_runs_says_so_and_explains_how_it_learns(cx: &mut gpui::TestAppContext) {
        let page = page();
        let review = save_code_review(&page, "github:acme/app", "/work/app");
        let (_window, mut visual) = open(&page, "/work/app", cx);
        click(&mut visual, &format!("automation-card-{}", review.id));
        assert!(visual.drawn("automation-system-runs").is_some());
        let runs = visual.drawn("automation-system-runs").unwrap();
        let explainer = visual
            .drawn("automation-review-loop")
            .expect("how the reviewer learns");
        assert!(explainer.top() >= runs.bottom(), "it follows the runs");
        for number in 1..=review_loop::STEPS.len() {
            assert!(
                visual
                    .drawn(&format!("automation-loop-step-{number}"))
                    .is_some(),
                "step {number} is not drawn"
            );
        }
        assert!(visual.drawn("automation-loop-return").is_some());
    }

    #[gpui::test]
    fn a_listed_run_opens_its_thread_and_one_without_does_nothing(cx: &mut gpui::TestAppContext) {
        let page = page();
        let review = save_code_review(&page, "github:acme/app", "/work/app");
        let at = gespan_core::time::now_ms() as i64 - 60_000;
        let (with, without) = {
            let mut service = page.service.lock().unwrap();
            let with = service.run_now(&review.id, at).unwrap();
            service
                .update_run(
                    &with.id,
                    "succeeded",
                    Some("session-7".into()),
                    None,
                    at + 500,
                )
                .unwrap();
            let without = service.run_now(&review.id, at + 1_000).unwrap();
            service
                .update_run(
                    &without.id,
                    "failed",
                    None,
                    Some("no CLI".into()),
                    at + 1_500,
                )
                .unwrap();
            (with, without)
        };
        let (window, mut visual) = open(&page, "/work/app", cx);
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let sink = opened.clone();
        let _subscription = window
            .update(&mut visual, |_, _, cx| {
                cx.subscribe(&cx.entity(), move |_, _, event: &Event, _| {
                    if let Event::OpenSession(id) = event {
                        sink.borrow_mut().push(id.clone());
                    }
                })
            })
            .unwrap();
        click(&mut visual, &format!("automation-card-{}", review.id));
        click(&mut visual, &format!("runs-compact-{}", without.id));
        assert!(
            opened.borrow().is_empty(),
            "a run without a thread opens nothing"
        );
        click(&mut visual, &format!("runs-compact-{}", with.id));
        assert_eq!(*opened.borrow(), ["session-7"]);
    }
}
