//! "Skip drafts and bots" on a code review: the pull requests it leaves
//! alone when it starts on its own.
//!
//! A draft's event is left unclaimed rather than marked done, so a draft
//! made ready while it is still recent enough for the review to catch up
//! (the automation's missed-run grace) is reviewed then; one made ready
//! later is not started on its own. A bot's pull request (Dependabot,
//! Renovate, any `[bot]` or `app/` login: the Inbox's own bot rule) is never
//! reviewed on its own. Someone with push access asking with the review
//! command, or the Review button, still reviews either: a person asked.
//!
//! Stored in the review's role in the definition JSON, beside `learns`, so
//! no table changes.

use super::SystemRole;
use crate::automations::{is_review_command_event, Automation, Service};
use crate::inbox::{queue, Item};

/// Whether `automation` is a code review set to skip drafts and bots.
pub fn skips_drafts_and_bots(automation: &Automation) -> bool {
    matches!(
        automation.system,
        Some(SystemRole::CodeReview {
            skip_drafts_and_bots: true,
            ..
        })
    )
}

/// Whether `automation` leaves `item` alone when `event` would start it.
/// A review set to start on drafts (`draft_opened`) asked for them, so
/// only their bots are skipped.
pub fn skips(automation: &Automation, item: &Item, event: &str) -> bool {
    if !skips_drafts_and_bots(automation) || is_review_command_event(event) {
        return false;
    }
    let waits_for_ready = item.draft && event != "draft_opened";
    waits_for_ready || queue::is_bot(&item.author)
}

impl Service {
    /// Turns "Skip drafts and bots" on or off for `repo`'s code review and
    /// returns it, or `None` when the repo has no review.
    pub fn set_code_review_skips(
        &mut self,
        repo: &str,
        on: bool,
    ) -> Result<Option<Automation>, String> {
        self.change_role(repo, |role| {
            let SystemRole::CodeReview {
                skip_drafts_and_bots,
                ..
            } = role;
            *skip_drafts_and_bots = on;
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{review_id, ReviewSettings, ID_TAKEN};
    use super::*;
    use crate::automations::{
        claim_inbox_events_retry, now_millis, review_setup::WhichPrs, AutomationUpsert,
        GITHUB_REVIEW_COMMAND_EVENT,
    };
    use crate::review_policy::ReviewResults;

    fn service() -> (tempfile::TempDir, Service) {
        let directory = tempfile::tempdir().unwrap();
        let service = Service::open(&directory.path().join("sessions.sqlite")).unwrap();
        (directory, service)
    }

    fn review(service: &mut Service, repo: &str) -> Automation {
        let settings = ReviewSettings {
            which: WhichPrs::Opened,
            harness: "claude".into(),
            model: "claude-opus-5-5".into(),
            results: ReviewResults::Gespan,
            enabled: true,
        };
        service
            .ensure_code_review(repo, "/repo", &settings)
            .unwrap()
    }

    fn pr(provider: &str, number: i64, author: &str, draft: bool) -> Item {
        Item {
            provider: provider.into(),
            kind: "pr".into(),
            repo: "acme/app".into(),
            project_path: "/repo".into(),
            number,
            id: format!("{provider}-{number}"),
            title: format!("Change {number}"),
            author: author.into(),
            draft,
            created_at: chrono::DateTime::from_timestamp_millis(now_millis())
                .unwrap()
                .to_rfc3339(),
            ..Default::default()
        }
    }

    fn claimed(service: &mut Service, items: &[Item]) -> Vec<String> {
        let (runs, retry) = claim_inbox_events_retry(service, items, now_millis()).unwrap();
        assert!(retry.is_empty());
        let mut titles: Vec<String> = runs
            .into_iter()
            .filter_map(|due| due.run.event_title)
            .collect();
        titles.sort();
        titles
    }

    #[test]
    fn a_new_review_skips_and_an_older_one_keeps_reviewing_everything() {
        let (_dir, mut service) = service();
        let made = review(&mut service, "github:acme/app");
        assert!(skips_drafts_and_bots(&made), "the board's default is on");
        // A review stored before the setting came has no field: it keeps
        // reviewing drafts and bots, as it always did.
        let role: SystemRole =
            serde_json::from_str(r#"{"kind":"codeReview","repo":"github:acme/app"}"#).unwrap();
        let older = Automation {
            system: Some(role),
            ..made.clone()
        };
        assert!(!skips_drafts_and_bots(&older));
        // Saved under its camelCase name, and only when on.
        let stored = serde_json::to_string(&made.system).unwrap();
        assert!(stored.contains(r#""skipDraftsAndBots":true"#), "{stored}");
    }

    #[test]
    fn what_a_skipping_review_leaves_alone() {
        let (_dir, mut service) = service();
        let on = review(&mut service, "github:acme/app");
        let ready = pr("github", 1, "lee", false);
        let draft = pr("github", 2, "lee", true);
        let bot = pr("github", 3, "dependabot[bot]", false);
        let app = pr("github", 4, "app/renovate", false);
        let cases = [
            (&ready, "pull_request_opened", false),
            (&ready, "pull_request_review_requested", false),
            (&draft, "pull_request_review_requested", true),
            (&draft, "merge_request_opened", true),
            (&bot, "pull_request_opened", true),
            (&app, "pull_request_opened", true),
            // Asked for drafts: the draft is reviewed, its bot still isn't.
            (&draft, "draft_opened", false),
            (
                &pr("github", 5, "renovate[bot]", true),
                "draft_opened",
                true,
            ),
            // Someone with push access asked: never skipped.
            (&draft, GITHUB_REVIEW_COMMAND_EVENT, false),
            (&bot, GITHUB_REVIEW_COMMAND_EVENT, false),
        ];
        for (item, event, skipped) in cases {
            assert_eq!(
                skips(&on, item, event),
                skipped,
                "#{} by {} on {event}",
                item.number,
                item.author
            );
        }
        // Turned off, and on a user's own automation, nothing is skipped.
        let off = service
            .set_code_review_skips("github:acme/app", false)
            .unwrap()
            .unwrap();
        let mut mine = AutomationUpsert::new("/repo".into(), "claude".into(), "m".into());
        mine.name = "Mine".into();
        mine.prompt = "Review".into();
        let mine = service.upsert(mine).unwrap();
        for automation in [&off, &mine] {
            for (item, event, _) in cases {
                assert!(!skips(automation, item, event), "{}", automation.name);
            }
        }
    }

    #[test]
    fn the_review_trigger_waits_for_drafts_and_never_starts_on_bots() {
        let (_dir, mut service) = service();
        // GitLab starts on every new merge request, drafts included.
        review(&mut service, "gitlab:acme/app");
        let draft = pr("gitlab", 7, "lee", true);
        let bot = pr("gitlab", 8, "renovate-bot", false);
        let ready = pr("gitlab", 9, "lee", false);
        assert_eq!(
            claimed(&mut service, &[draft.clone(), bot.clone(), ready]),
            ["acme/app#9 Change 9"]
        );
        // The draft was left unclaimed, so made ready while still recent it
        // is reviewed then; the bot's never is.
        let now_ready = Item {
            draft: false,
            ..draft
        };
        assert_eq!(
            claimed(&mut service, &[now_ready, bot]),
            ["acme/app#7 Change 7"]
        );
    }

    #[test]
    fn turned_off_the_review_trigger_starts_on_drafts_and_bots_again() {
        let (_dir, mut service) = service();
        review(&mut service, "github:acme/app");
        let bot = pr("github", 3, "dependabot[bot]", false);
        assert!(claimed(&mut service, std::slice::from_ref(&bot)).is_empty());
        let off = service
            .set_code_review_skips("github:acme/app", false)
            .unwrap()
            .unwrap();
        assert!(!skips_drafts_and_bots(&off));
        assert_eq!(claimed(&mut service, &[bot]), ["acme/app#3 Change 3"]);
    }

    #[test]
    fn the_setting_survives_the_users_saves_and_settings_changes() {
        let (_dir, mut service) = service();
        let made = review(&mut service, "github:acme/app");
        service
            .set_code_review_skips("github:acme/app", false)
            .unwrap();
        // A save from the automation's page keeps the role it had.
        let mut draft = AutomationUpsert::from_automation(&made);
        draft.model = "claude-sonnet-5".into();
        assert!(!skips_drafts_and_bots(&service.upsert(draft).unwrap()));
        // Settings › Git saving the review again keeps it too.
        let again = review(&mut service, "github:acme/app");
        assert!(!skips_drafts_and_bots(&again));
        // And learning still turns on and off on its own.
        service
            .set_code_review_learning("github:acme/app", false)
            .unwrap();
        let reviews = service.code_reviews().unwrap();
        assert!(!skips_drafts_and_bots(&reviews[0]));
        assert!(!super::super::learns(&reviews[0]));
    }

    #[test]
    fn a_repo_without_a_review_or_held_by_a_users_automation_is_left_alone() {
        let (_dir, mut service) = service();
        assert!(matches!(
            service.set_code_review_skips("github:acme/none", true),
            Ok(None)
        ));
        let mut mine = AutomationUpsert::new("/repo".into(), "claude".into(), "m".into());
        mine.id = review_id("github:acme/taken");
        mine.name = "Mine".into();
        mine.prompt = "Review".into();
        service.upsert(mine).unwrap();
        assert_eq!(
            service
                .set_code_review_skips("github:acme/taken", true)
                .map(|_| ()),
            Err(ID_TAKEN.to_string())
        );
    }
}
