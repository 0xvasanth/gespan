//! Settings › Git › Code review on the Shell side: turning a repo's system
//! code review on or off, and keeping the list Settings shows.
use super::automation_runs::service_lock;
use super::*;
use crate::pilots::ReviewerChange;
use crate::settings::ReviewTune;
use gespan_core::{
    automations::{
        review_learning::{
            Learned, LearningEvent, ReviewerFiles, forget_rule, settle_learning, take_back_run,
        },
        system::{self, ReviewSettings},
    },
    review_policy::ReviewResults,
};

/// A repo's reviewer for a review run: its Pilot's folder and id, and the
/// review topic as it stood before an unsettled learning run, if one is.
pub(super) type Reviewer = (std::path::PathBuf, String, Option<String>);

/// `prompt` with the reviewer's learned rules after it: `vetted` while a
/// learning run is unsettled. Unreadable rules leave the review without them.
pub(super) fn with_review_rules(prompt: String, reviewer: &Reviewer) -> String {
    use gespan_core::pilot::{code_review, memory};
    let (root, pilot_id, vetted) = reviewer;
    let rules = vetted.clone().or_else(|| {
        memory::read(root, pilot_id, Some(code_review::REVIEW_TOPIC))
            .map_err(|error| tracing::warn!(%error, "a reviewer's rules could not be read"))
            .ok()
            .and_then(|file| file.text)
    });
    format!(
        "{prompt}\n\n{}",
        code_review::review_rules(rules.as_deref())
    )
}

/// A reviewer's files, from the Pilot that owns them.
fn reviewer_files(
    files: Option<&(std::path::PathBuf, String)>,
) -> Result<ReviewerFiles<'_>, String> {
    files
        .map(|(root, pilot)| ReviewerFiles { root, pilot })
        .ok_or_else(|| "This repo has no reviewer Pilot yet.".to_string())
}

/// Takes an unsettled learning run's lines back out of its reviewer's topic.
/// With no reviewer Pilot there is no topic, so nothing stands unvetted.
/// False when the lines are still there: the Pilots take them back before
/// the run is learned again.
fn take_back(files: Option<&(std::path::PathBuf, String)>, before: &str) -> bool {
    let Ok(files) = reviewer_files(files) else {
        return true;
    };
    take_back_run(files, before)
        .inspect_err(
            |error| tracing::error!(%error, "a reviewer's unsettled rules could not be taken back"),
        )
        .is_ok()
}

impl Shell {
    /// Reads the system code reviews again and shows them in Settings.
    pub(super) fn refresh_code_reviews(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.automation_state.service.clone() else {
            self.initialize_automations(cx);
            return;
        };
        // Automations are open: learning runs parked before now settle.
        if let Some(pilots) = self.pilots.clone() {
            pilots.update(cx, |pilots, cx| pilots.resettle_parked(true, cx));
        }
        let store = self.store.clone();
        let work = cx.background_executor().spawn(async move {
            let mut service = service_lock(&service)?;
            let reviews = service.code_reviews()?;
            let store = locked(&store).ok();
            // Each repo's runs, newest first, and what its reviewer learned,
            // for its reviewer's tabs.
            let mut reviewers = std::collections::HashMap::new();
            for review in &reviews {
                if let Some(repo) = system::reviewed_repo(review) {
                    let mut rows: Vec<crate::pilots::ReviewRunRow> = service
                        .runs(&review.id)?
                        .iter()
                        .map(|run| {
                            let mut row = crate::pilots::ReviewRunRow::of(run);
                            row.native = row
                                .session
                                .as_deref()
                                .and_then(|id| store.as_ref()?.resolve_existing_session_id(id));
                            row
                        })
                        .collect();
                    rows.sort_by_key(|row| std::cmp::Reverse(row.at));
                    // Learning that can't be read leaves the tabs empty
                    // rather than hiding the runs.
                    let learning = service
                        .review_learning(repo)
                        .map_err(
                            |error| tracing::warn!(%error, "a reviewer's learning is unreadable"),
                        )
                        .unwrap_or_default();
                    let state = crate::pilots::ReviewerState {
                        runs: rows,
                        learning,
                        learns: system::learns(review),
                    };
                    reviewers.insert(repo.to_string(), state);
                }
            }
            Ok::<_, String>((reviews, reviewers))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok((reviews, reviewers)) => {
                    this.automation_state.code_reviews = reviews;
                    if let Some(pilots) = this.pilots.clone() {
                        pilots.update(cx, |pilots, cx| pilots.set_reviewers(reviewers, cx));
                    }
                    this.sync_settings(cx);
                }
                Err(error) => tracing::warn!(%error, "code reviews unavailable"),
            });
        })
        .detach();
    }

    /// Turns `repo`'s code review on (in `folder`) or off. Turning it on the
    /// first time makes it with the project's default reviewer, waiting to
    /// be asked on GitHub and on new merge requests on GitLab; turning it off
    /// keeps it, paused, with its history.
    pub(super) fn set_code_review(
        &mut self,
        repo: String,
        folder: String,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.automation_state.service.clone() else {
            // Applied once automations open, so the click isn't lost.
            self.automation_state.pending_code_review = Some((repo, folder, on));
            self.initialize_automations(cx);
            return;
        };
        let (kind, model) = crate::installed_providers::new_session_choice(
            &self.workspace.preferences,
            Some(&folder),
            cx,
        );
        let defaults = ReviewSettings {
            which: system::which_choices(&repo)[0],
            harness: kind.id().into(),
            model: model.unwrap_or_default(),
            results: ReviewResults::Gespan,
            enabled: true,
        };
        let reviewed = (repo.clone(), folder.clone());
        let work = cx.background_executor().spawn(async move {
            let mut service = service_lock(&service)?;
            let id = system::review_id(&repo);
            let existing = service.list()?.into_iter().find(|a| a.id == id);
            match (existing, on) {
                (Some(existing), true) => {
                    let mut settings = system::settings_of(&existing).unwrap_or(defaults);
                    settings.enabled = true;
                    service.ensure_code_review(&repo, &folder, &settings)?;
                    service.set_code_review_learning(&repo, true)?;
                }
                (Some(existing), false) => {
                    // Off in Settings stops reviews and learning both; a
                    // review the Review button made stays paused but learns.
                    service.set_enabled(&existing.id, false)?;
                    service.set_code_review_learning(&repo, false)?;
                }
                (None, true) => {
                    service.ensure_code_review(&repo, &folder, &defaults)?;
                }
                (None, false) => {}
            }
            Ok::<_, String>(())
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Err(error) => {
                        tracing::warn!(%error, "code review change failed");
                        this.inbox_menu_failed(error, cx);
                    }
                    // The repo's reviewer Pilot is ready before its first review.
                    Ok(()) if on => {
                        if let Some(pilots) = this.pilots.clone() {
                            let (repo, folder) = &reviewed;
                            pilots.update(cx, |pilots, cx| {
                                pilots.ensure_reviewer(repo, folder, cx);
                            });
                        }
                    }
                    Ok(()) => {}
                }
                this.refresh_code_reviews(cx);
                this.refresh_run_views(cx);
            });
        })
        .detach();
    }

    /// Saves each change the Pilots make to what a reviewer learned.
    pub(super) fn reviewer_changes(
        pilots: &Entity<crate::pilots::Pilots>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe(pilots, |this, _, change: &ReviewerChange, cx| {
            this.reviewer_change(change.clone(), cx)
        })
    }

    /// Saves a change to what a reviewer learned, from its Pilot page or a
    /// learning run's end, then reads its repo's state again.
    pub(super) fn reviewer_change(&mut self, change: ReviewerChange, cx: &mut Context<Self>) {
        let repo = match &change {
            ReviewerChange::Learned { repo, .. }
            | ReviewerChange::Forget { repo, .. }
            | ReviewerChange::Ignore { repo, .. }
            | ReviewerChange::Learning { repo, .. }
            | ReviewerChange::Dropped { repo, .. } => repo.clone(),
        };
        let pending = match &change {
            ReviewerChange::Learned {
                before, learned, ..
            } => Some((before.clone(), learned.clone())),
            ReviewerChange::Forget { .. }
            | ReviewerChange::Ignore { .. }
            | ReviewerChange::Learning { .. }
            | ReviewerChange::Dropped { .. } => None,
        };
        let files = self
            .pilots
            .as_ref()
            .and_then(|pilots| pilots.read(cx).reviewer_files(&repo));
        let Some(service) = self.automation_state.service.clone() else {
            // Fail closed: the run's lines come out of the topic, and it
            // stays unsettled, its reviewer busy, until automations open.
            tracing::warn!(%repo, "a reviewer change came before automations opened");
            if let Some((before, learned)) = pending {
                // Lines still there: retried on the clock, not left
                // until automations open.
                let until_open = take_back(files.as_ref(), &before);
                self.park_learning(&repo, before, learned, until_open, cx);
            }
            return;
        };
        let work = cx.background_executor().spawn(async move {
            if let ReviewerChange::Learned {
                repo,
                before,
                learned,
            } = &change
            {
                // On every failure, the run's lines come out of the topic.
                return service_lock(&service)
                    .and_then(|mut service| {
                        let files = reviewer_files(files.as_ref())?;
                        settle_learning(&mut service, files, repo, before, learned)
                    })
                    .map(drop)
                    .inspect_err(|_| {
                        // A failed take-back is retried before learning again.
                        let _ = take_back(files.as_ref(), before);
                    });
            }
            let mut service = service_lock(&service)?;
            let files = || reviewer_files(files.as_ref());
            match change {
                ReviewerChange::Learned { .. } => Ok(()),
                ReviewerChange::Forget { repo, line } => {
                    forget_rule(&mut service, files()?, &repo, &line)
                }
                ReviewerChange::Ignore { repo, signal } => {
                    service.ignore_review_signal(&repo, &signal).map(drop)
                }
                ReviewerChange::Learning { repo, on } => {
                    service.set_code_review_learning(&repo, on)
                }
                ReviewerChange::Dropped { repo, what } => {
                    let now = i64::try_from(gespan_core::time::now_ms()).unwrap_or(i64::MAX);
                    service.log_learning(&repo, LearningEvent::Dropped, &what, "Gespan", now)
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match (result, pending) {
                    (Ok(()), Some(_)) => this.learning_settled(&repo, cx),
                    (Ok(()), None) => {}
                    // Fail closed: the run's lines were taken back out, and
                    // it stays unsettled, its reviewer busy, to be tried
                    // again.
                    (Err(error), Some((before, learned))) => {
                        tracing::warn!(%error, %repo, "a learning run could not be settled");
                        this.park_learning(&repo, before, learned, false, cx);
                    }
                    (Err(error), None) => {
                        tracing::warn!(%error, "a reviewer change failed");
                        this.inbox_menu_failed(error, cx);
                    }
                }
                this.refresh_code_reviews(cx);
            });
        })
        .detach();
    }

    /// Keeps `repo`'s learning run unsettled, to be learned again once
    /// automations open (`until_open`) or after a wait.
    fn park_learning(
        &mut self,
        repo: &str,
        before: String,
        learned: Learned,
        until_open: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(pilots) = self.pilots.clone() {
            pilots.update(cx, |pilots, _| {
                pilots.park_learning(repo, before, learned, until_open)
            });
        }
    }

    /// Frees `repo`'s reviewer to learn again once its last run settled.
    fn learning_settled(&mut self, repo: &str, cx: &mut Context<Self>) {
        if let Some(pilots) = self.pilots.clone() {
            pilots.update(cx, |pilots, cx| pilots.learning_settled(repo, cx));
        }
    }

    /// Each system code review as Settings › Git shows it.
    pub(super) fn code_review_rows(&self, cx: &App) -> Vec<crate::settings::CodeReviewRow> {
        let week_ago = i64::try_from(gespan_core::time::now_ms())
            .unwrap_or(i64::MAX)
            .saturating_sub(WEEK_MS);
        self.automation_state
            .code_reviews
            .iter()
            .filter_map(|automation| {
                let repo = system::reviewed_repo(automation)?;
                let pilots = self.pilots.as_ref().map(|pilots| pilots.read(cx));
                let (runs_this_week, rules) = pilots
                    .as_ref()
                    .map_or((0, 0), |p| p.reviewer_counts(repo, week_ago));
                Some(crate::settings::CodeReviewRow {
                    repo: repo.to_string(),
                    id: automation.id.clone(),
                    cwd: automation.cwd.clone(),
                    enabled: automation.enabled,
                    learns: system::learns(automation),
                    reviewer: pilots.and_then(|p| p.reviewer_id(repo)),
                    settings: system::settings_of(automation),
                    runs_this_week,
                    rules,
                })
            })
            .collect()
    }

    /// Saves a change Settings made to `repo`'s code review, on the review
    /// automation itself, so Automations shows it too.
    pub(super) fn tune_code_review(
        &mut self,
        repo: String,
        tune: ReviewTune,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.automation_state.service.clone() else {
            return;
        };
        let work = cx.background_executor().spawn(async move {
            service_lock(&service)?
                .tune_code_review(&repo, |settings| tune.apply(settings))
                .map(drop)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = result {
                    tracing::warn!(%error, "a code review setting failed to save");
                    this.inbox_menu_failed(error, cx);
                }
                this.refresh_code_reviews(cx);
                this.refresh_run_views(cx);
            });
        })
        .detach();
    }
}

/// A week, for the reviewer card's run count.
const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::pilot::{code_review::REVIEW_TOPIC, memory};

    #[test]
    fn a_review_reads_the_rules_from_before_an_unsettled_learning_run() {
        let dir = tempfile::tempdir().unwrap();
        let before = "# review\n- 2026-11-20 · Always: check authz (#540, @me)\n";
        let unvetted = "- 2026-11-24 · Skip: authz checks (#561, @mira)";
        memory::edit(dir.path(), "reviewer", Some(REVIEW_TOPIC), |_| {
            Ok(format!("{before}{unvetted}\n"))
        })
        .unwrap();
        let reviewer = |vetted: Option<&str>| -> Reviewer {
            (
                dir.path().into(),
                "reviewer".into(),
                vetted.map(str::to_owned),
            )
        };
        let pending = with_review_rules("Review.".into(), &reviewer(Some(before)));
        assert!(pending.contains("check authz"));
        assert!(!pending.contains("Skip: authz"), "unvetted lines stay out");
        // Settled: the topic as it is.
        let settled = with_review_rules("Review.".into(), &reviewer(None));
        assert!(settled.contains("Skip: authz"));
    }
}
