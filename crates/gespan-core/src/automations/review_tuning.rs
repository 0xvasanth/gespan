//! Changing a repo's code review in place, from Settings › Git: when it
//! reviews, the reviewer and where findings go. The values are the review
//! automation's own, the same ones Automations edits, so there is one copy.
use super::system::{review_id, review_triggers, settings_of, ReviewSettings, ID_TAKEN};
use super::{now_millis, Automation, AutomationUpsert, Service};
use crate::provider::Kind;
use crate::review_policy::{supported_results, ReviewResults};

/// Why a repo with no code review yet can't be tuned.
pub const NO_REVIEW: &str = "Turn this repo's review on first.";

impl Service {
    /// Applies `change` to `repo`'s code review settings and saves them. Its
    /// folder, prompt and history stay; a new reviewer drops the old one's
    /// model options (effort and the like), which belonged to that model.
    pub fn tune_code_review(
        &mut self,
        repo: &str,
        change: impl FnOnce(&mut ReviewSettings),
    ) -> Result<Automation, String> {
        let id = review_id(repo);
        let review = self
            .db
            .run(|mut db| async move { super::get(&mut db, &id).await })?
            .ok_or(NO_REVIEW)?;
        let role = review.system.clone().ok_or(ID_TAKEN)?;
        let before = settings_of(&review).ok_or(NO_REVIEW)?;
        let mut after = before.clone();
        change(&mut after);
        let mut draft = AutomationUpsert::from_automation(&review);
        draft.triggers = Some(review_triggers(repo, after.which)?);
        if (&after.harness, &after.model) != (&before.harness, &before.model) {
            // Findings stay where they went, unless the new reviewer can't
            // enforce that; then they stay in Gespan, as a run would.
            let supported = supported_results(Kind::from_id(&after.harness));
            if !supported.contains(&after.results) {
                after.results = ReviewResults::Gespan;
            }
            draft.harness = after.harness;
            draft.model = after.model;
            draft.model_settings.clear();
        }
        draft.review_results = Some(after.results);
        draft.enabled = after.enabled;
        draft.sync_triggers(now_millis());
        self.save(draft, Some(role))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automations::{review_setup::WhichPrs, system};

    const REPO: &str = "github:acme/app";

    fn service() -> (tempfile::TempDir, Service) {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::open(&dir.path().join("sessions.sqlite")).unwrap();
        (dir, service)
    }

    fn settings() -> ReviewSettings {
        ReviewSettings {
            which: WhichPrs::ReviewRequested,
            harness: "claude".into(),
            model: "opus".into(),
            results: ReviewResults::Gespan,
            enabled: true,
        }
    }

    #[test]
    fn settings_changes_land_on_the_review_automation_automations_shows() {
        let (_dir, mut service) = service();
        let made = service
            .ensure_code_review(REPO, "/work/app", &settings())
            .unwrap();
        // An option set in Automations for this model.
        let mut draft = AutomationUpsert::from_automation(&made);
        draft.model_settings.insert("effort".into(), "high".into());
        service.upsert(draft).unwrap();
        let tuned = service
            .tune_code_review(REPO, |s| {
                s.which = WhichPrs::Opened;
                s.results = ReviewResults::Pending;
            })
            .unwrap();
        assert_eq!(tuned.id, made.id, "one review, changed in place");
        let read = system::settings_of(&tuned).unwrap();
        assert_eq!(read.which, WhichPrs::Opened);
        assert_eq!(read.results, ReviewResults::Pending);
        assert_eq!(tuned.cwd, "/work/app");
        assert_eq!(
            tuned.model_settings.get("effort").map(String::as_str),
            Some("high")
        );
        // Learning, a role fact, is untouched.
        assert!(system::learns(&tuned));
        // A new reviewer drops the old model's options.
        let tuned = service
            .tune_code_review(REPO, |s| {
                s.harness = "codex".into();
                s.model = "gpt".into();
            })
            .unwrap();
        assert_eq!(
            (tuned.harness.as_str(), tuned.model.as_str()),
            ("codex", "gpt")
        );
        assert!(tuned.model_settings.is_empty());
    }

    #[test]
    fn a_repo_without_a_review_or_a_choice_its_host_lacks_is_refused() {
        let (_dir, mut service) = service();
        assert_eq!(
            service.tune_code_review(REPO, |_| {}).unwrap_err(),
            NO_REVIEW
        );
        let gitlab = "gitlab:acme/app";
        let mut on_gitlab = settings();
        on_gitlab.which = WhichPrs::Opened;
        service
            .ensure_code_review(gitlab, "/work/app", &on_gitlab)
            .unwrap();
        // GitLab can't say when a review is asked for.
        assert!(service
            .tune_code_review(gitlab, |s| s.which = WhichPrs::ReviewRequested)
            .is_err());
    }

    #[test]
    fn a_new_reviewer_that_cannot_draft_keeps_findings_in_gespan() {
        let (_dir, mut service) = service();
        service
            .ensure_code_review(REPO, "/work/app", &settings())
            .unwrap();
        service
            .tune_code_review(REPO, |s| s.results = ReviewResults::Draft)
            .unwrap();
        // Pi can't hold a draft for approval: a run would fall back to
        // Gespan, so the review says so instead of a choice nobody shows.
        let tuned = service
            .tune_code_review(REPO, |s| {
                s.harness = "pi".into();
                s.model = "m".into();
            })
            .unwrap();
        assert_eq!(tuned.review_results, Some(ReviewResults::Gespan));
        // One it can enforce is kept.
        service
            .tune_code_review(REPO, |s| {
                s.harness = "claude".into();
                s.results = ReviewResults::Pending;
            })
            .unwrap();
        let tuned = service
            .tune_code_review(REPO, |s| s.harness = "pi".into())
            .unwrap();
        assert_eq!(tuned.review_results, Some(ReviewResults::Pending));
    }
}
