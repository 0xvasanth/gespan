//! Events on Inbox items that automations wait for: comments on pull and
//! merge requests, failed checks, review requests, merges and assignments.
//!
//! The Inbox lists items, not what happens on them. On each refresh,
//! [`watch_events`] asks the provider about the listed items in the projects
//! an automation watches, and turns what it finds into items carrying an
//! [`Occurrence`]. Those go through the same claim ledger as other events, so
//! each one starts a run once.
use super::{Checks, Comment, Item, Occurrence, Service};
use crate::automations::{
    is_review_command, Watch, CHECK_FAILED_EVENT, GITHUB_COMMENT_EVENT,
    GITHUB_REVIEW_COMMAND_EVENT, GITLAB_COMMENT_EVENT, GITLAB_REVIEW_COMMAND_EVENT,
    ISSUE_ASSIGNED_EVENT, MERGED_EVENT, REVIEW_REQUESTED_EVENT,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The most of a comment an automation is given.
pub const MAX_OCCURRENCE_TEXT: usize = 20_000;
/// Open pull requests looked at per repository for checks and review requests.
const OPEN_LIMIT: u32 = 50;
/// Recently merged pull requests looked at per repository.
const MERGED_LIMIT: u32 = 20;
/// Assigned issues looked at per repository.
const ASSIGNED_LIMIT: u32 = 30;

/// What a provider is asked while watching. [`LiveEvents`] asks the real one;
/// tests answer from memory.
pub trait EventSource {
    /// The connected account on `provider`, as seen from `project`.
    fn login(&mut self, provider: &str, project: &str) -> Result<String, String>;
    /// Every comment on the pull or merge request `item`, replies included.
    fn comments(&mut self, item: &Item) -> Result<Vec<Comment>, String>;
    /// Open pull requests in `repo` with their head commit and checks.
    /// `review_requested` keeps only those awaiting the account's review.
    fn open_pull_requests(
        &mut self,
        provider: &str,
        project: &str,
        repo: &str,
        review_requested: bool,
    ) -> Result<Vec<(Item, Checks)>, String>;
    /// Recently merged pull requests in `repo`, with when and by whom.
    fn merged_pull_requests(
        &mut self,
        provider: &str,
        project: &str,
        repo: &str,
    ) -> Result<Vec<(Item, String, String)>, String>;
    /// Open issues in `repo` assigned to the account.
    fn assigned_issues(
        &mut self,
        provider: &str,
        project: &str,
        repo: &str,
    ) -> Result<Vec<Item>, String>;
}

/// What one watch produced: event items to claim, the pull requests whose
/// comments were read (by key, with their update time then), and what failed.
#[derive(Debug, Default)]
pub struct Watched {
    pub items: Vec<Item>,
    pub read: Vec<(String, i64)>,
    pub errors: Vec<String>,
}

/// Looks for new events on `listed` for `watches`. Comments are read only
/// for open pull requests that changed since `read` last saw them; the other
/// events need one or two list calls per watched repository. A failed call
/// is reported in `errors` and tried again next time.
pub fn watch_events(
    watches: &[Watch],
    listed: &[Item],
    read: &HashMap<String, i64>,
    source: &mut impl EventSource,
) -> Watched {
    let mut out = Watched::default();
    let mut logins: HashMap<(String, String), Result<String, String>> = HashMap::new();
    let mut login =
        |source: &mut dyn FnMut() -> Result<String, String>, provider: &str, project: &str| {
            logins
                .entry((provider.to_string(), project.to_string()))
                .or_insert_with(source)
                .clone()
        };
    let watched = |provider: &str, event: &str, item: &Item| {
        let project = crate::files::path_key(&item.project_path);
        watches
            .iter()
            .filter(|watch| {
                watch.provider == provider
                    && watch.event == event
                    && crate::files::path_key(&watch.cwd) == project
            })
            .map(|watch| watch.since)
            .min()
    };

    // Comments, per changed open pull or merge request.
    for item in listed {
        if item.occurrence.is_some()
            || item.kind != "pr"
            || item.number <= 0
            || item.repo.trim().is_empty()
            || !matches!(item.status(), "Open" | "Draft")
        {
            continue;
        }
        let (comment, command) = match item.provider.as_str() {
            "github" => (GITHUB_COMMENT_EVENT, GITHUB_REVIEW_COMMAND_EVENT),
            "gitlab" => (GITLAB_COMMENT_EVENT, GITLAB_REVIEW_COMMAND_EVENT),
            _ => continue,
        };
        // Comments are read once for both: a review command is a comment.
        let Some(since) = [comment, command]
            .into_iter()
            .filter_map(|event| watched(&item.provider, event, item))
            .min()
        else {
            continue;
        };
        let updated = item.updated_ms();
        if updated != 0 && updated < since {
            continue;
        }
        if read.get(&item.key()).is_some_and(|seen| updated <= *seen) {
            continue;
        }
        let me = match login(
            &mut || source.login(&item.provider, &item.project_path),
            &item.provider,
            &item.project_path,
        ) {
            Ok(me) => me,
            Err(error) => {
                out.errors.push(error);
                continue;
            }
        };
        match source.comments(item) {
            Ok(comments) => {
                out.items.extend(comment_items(item, &comments, &me));
                out.read.push((item.key(), updated));
            }
            Err(error) => out.errors.push(error),
        }
    }

    // The rest, per watched repository the Inbox lists.
    let mut repos = Vec::new();
    let mut seen = HashSet::new();
    for item in listed {
        if item.host_features().repo_events
            && item.occurrence.is_none()
            && !item.repo.trim().is_empty()
            && seen.insert((
                crate::files::path_key(&item.project_path),
                item.repo.trim().to_lowercase(),
            ))
        {
            repos.push(item);
        }
    }
    for listed in repos {
        let provider = listed.provider_id().unwrap_or(listed.provider.as_str());
        let (project, repo) = (listed.project_path.as_str(), listed.repo.trim());
        let wants = |event| watched(provider, event, listed).is_some();
        let here = |mut item: Item| {
            item.provider = provider.into();
            item.project_path = project.to_string();
            item
        };
        if wants(CHECK_FAILED_EVENT) {
            match source.open_pull_requests(provider, project, repo, false) {
                Ok(prs) => {
                    for (pr, checks) in prs {
                        out.items.extend(check_failed_items(&here(pr), &checks));
                    }
                }
                Err(error) => out.errors.push(error),
            }
        }
        if wants(REVIEW_REQUESTED_EVENT) {
            match source.open_pull_requests(provider, project, repo, true) {
                Ok(prs) => {
                    for (pr, checks) in prs {
                        out.items
                            .push(review_requested_item(&here(pr), &checks.head_oid));
                    }
                }
                Err(error) => out.errors.push(error),
            }
        }
        if wants(MERGED_EVENT) {
            match source.merged_pull_requests(provider, project, repo) {
                Ok(prs) => {
                    for (pr, at, by) in prs {
                        out.items.push(merged_item(&here(pr), &at, &by));
                    }
                }
                Err(error) => out.errors.push(error),
            }
        }
        if wants(ISSUE_ASSIGNED_EVENT) {
            match login(&mut || source.login(provider, project), provider, project) {
                Ok(me) => match source.assigned_issues(provider, project, repo) {
                    Ok(issues) => {
                        for issue in issues {
                            out.items.push(assigned_item(&here(issue), &me));
                        }
                    }
                    Err(error) => out.errors.push(error),
                },
                Err(error) => out.errors.push(error),
            }
        }
    }
    out
}

fn occurred(source: &Item, at: &str, url: &str, occurrence: Occurrence) -> Item {
    Item {
        provider: source.provider.clone(),
        kind: source.kind.clone(),
        id: occurrence.id.clone(),
        number: source.number,
        title: source.title.clone(),
        url: if url.trim().is_empty() {
            source.url.clone()
        } else {
            url.trim().to_string()
        },
        state: source.state.clone(),
        draft: source.draft,
        created_at: at.to_string(),
        updated_at: at.to_string(),
        repo: source.repo.clone(),
        project_path: source.project_path.clone(),
        occurrence: Some(occurrence),
        ..Default::default()
    }
}

/// The repository permissions that can push. Anything else, including a
/// permission that could not be looked up, cannot.
pub fn can_write(permission: &str) -> bool {
    matches!(
        permission.trim().to_ascii_lowercase().as_str(),
        "admin" | "maintain" | "write"
    )
}

fn same_account(author: &str, me: &str) -> bool {
    let me = me.trim().trim_start_matches('@');
    !me.is_empty() && author.trim().eq_ignore_ascii_case(me)
}

/// The comments on pull or merge request `pr` as event items, oldest first,
/// replies after the comment they answer. `me` is the connected account.
/// A comment whose first line is `/gespan review` raises the review command
/// event instead of the comment event: it is addressed to Gespan.
pub fn comment_items(pr: &Item, comments: &[Comment], me: &str) -> Vec<Item> {
    let (comment_event, command_event) = if pr.provider == "gitlab" {
        (GITLAB_COMMENT_EVENT, GITLAB_REVIEW_COMMAND_EVENT)
    } else {
        (GITHUB_COMMENT_EVENT, GITHUB_REVIEW_COMMAND_EVENT)
    };
    let mut flat = Vec::new();
    for comment in comments {
        flat.push(comment);
        flat.extend(comment.replies.iter());
    }
    flat.into_iter()
        .filter(|comment| !comment.id.trim().is_empty())
        .filter_map(|comment| {
            let mut body = comment.body.trim().to_string();
            if body.is_empty() && comment.kind == "review" {
                body = match comment.state.to_ascii_uppercase().as_str() {
                    "APPROVED" => "Approved these changes.".into(),
                    "CHANGES_REQUESTED" => "Requested changes.".into(),
                    _ => String::new(),
                };
            }
            if body.is_empty() {
                return None;
            }
            let event = if is_review_command(&body) {
                command_event
            } else {
                comment_event
            };
            if !comment.path.trim().is_empty() {
                let line = comment
                    .line
                    .map(|line| format!(":{line}"))
                    .unwrap_or_default();
                body = format!("On {}{line}:\n{body}", comment.path.trim());
            }
            Some(occurred(
                pr,
                &comment.created_at,
                &comment.url,
                Occurrence {
                    event: event.into(),
                    id: comment.id.trim().into(),
                    author: comment.author.trim().into(),
                    body: body.chars().take(MAX_OCCURRENCE_TEXT).collect(),
                    mine: same_account(&comment.author, me),
                    trusted: can_write(&comment.permission),
                },
            ))
        })
        .collect()
}

/// One event per failing check on `pr`'s head commit. A check that fails
/// again after a new push is a new event; one still failing is not.
pub fn check_failed_items(pr: &Item, checks: &Checks) -> Vec<Item> {
    let head = checks.head_oid.trim();
    let short: String = head.chars().take(7).collect();
    checks
        .checks
        .iter()
        .filter(|check| check.state == "fail" && !check.name.trim().is_empty())
        .map(|check| {
            let name = check.name.trim();
            let workflow = check.workflow.trim();
            let label = if workflow.is_empty() || workflow == name {
                name.to_string()
            } else {
                format!("{workflow} / {name}")
            };
            let at = check
                .completed_at
                .as_deref()
                .or(check.started_at.as_deref())
                .filter(|at| !at.trim().is_empty())
                .unwrap_or(&pr.updated_at);
            occurred(
                pr,
                at,
                check.url.as_deref().unwrap_or_default(),
                Occurrence {
                    event: CHECK_FAILED_EVENT.into(),
                    id: format!("{head}:{label}"),
                    author: String::new(),
                    body: if short.is_empty() {
                        format!("Check \"{label}\" failed.")
                    } else {
                        format!("Check \"{label}\" failed on commit {short}.")
                    },
                    mine: false,
                    trusted: true,
                },
            )
        })
        .collect()
}

/// `pr` awaits the account's review. A request still open after new commits
/// are pushed is asked again: there is something new to review.
pub fn review_requested_item(pr: &Item, head: &str) -> Item {
    occurred(
        pr,
        &pr.updated_at,
        "",
        Occurrence {
            event: REVIEW_REQUESTED_EVENT.into(),
            id: if head.trim().is_empty() {
                "review".into()
            } else {
                head.trim().into()
            },
            author: String::new(),
            body: "Your review was requested.".into(),
            mine: false,
            trusted: true,
        },
    )
}

/// `pr` was merged at `at` by `by`. Merging your own pull request is the
/// usual end of one, not an agent waking itself, so it always counts.
pub fn merged_item(pr: &Item, at: &str, by: &str) -> Item {
    let at = if at.trim().is_empty() {
        &pr.updated_at
    } else {
        at
    };
    occurred(
        pr,
        at,
        "",
        Occurrence {
            event: MERGED_EVENT.into(),
            id: "merged".into(),
            author: by.trim().into(),
            body: if by.trim().is_empty() {
                "Merged.".into()
            } else {
                format!("Merged by @{}.", by.trim())
            },
            mine: false,
            trusted: true,
        },
    )
}

/// `issue` is assigned to `me`. GitHub's list says nothing about when, so
/// its last update stands in.
pub fn assigned_item(issue: &Item, me: &str) -> Item {
    occurred(
        issue,
        &issue.updated_at,
        "",
        Occurrence {
            event: ISSUE_ASSIGNED_EVENT.into(),
            id: me.trim().trim_start_matches('@').to_lowercase(),
            author: String::new(),
            body: format!("Assigned to @{}.", me.trim().trim_start_matches('@')),
            mine: false,
            trusted: true,
        },
    )
}

/// Asks the real providers, through the Inbox's own calls. GitHub's list
/// calls run on this machine's `gh`; a project on another machine is
/// watched for comments only, and only once its account is known.
pub struct LiveEvents {
    service: Service,
    /// Permissions already looked up, by forge, repository and username.
    access: HashMap<(String, String, String), String>,
}

impl LiveEvents {
    pub fn new(service: Service) -> Self {
        Self {
            service,
            access: HashMap::new(),
        }
    }
}

impl LiveEvents {
    /// Sets `comment.permission` from a lookup, once per author. A lookup
    /// that fails leaves it empty, so the comment is not trusted.
    fn mark_permission(&mut self, item: &Item, comment: &mut Comment) {
        let author = comment.author.trim().to_lowercase();
        if author.is_empty() {
            return;
        }
        let provider = item.provider_id().unwrap_or(&item.provider).to_owned();
        let key = (provider, item.repo.to_lowercase(), author.clone());
        if let Some(permission) = self.access.get(&key) {
            comment.permission = permission.clone();
            return;
        }
        let found = self
            .service
            .host_for(item)
            .and_then(|host| host.permission(item, &author));
        let permission = found.unwrap_or_else(|error| {
            tracing::warn!(%error, repo = %item.repo, "a comment author's permission was not found");
            String::new()
        });
        comment.permission = permission.clone();
        self.access.insert(key, permission);
    }
}

/// A GitLab access level as a permission: Developer (30) and above can push.
pub fn gitlab_permission(level: i64) -> String {
    match level {
        50.. => "admin",
        40..=49 => "maintain",
        30..=39 => "write",
        10..=29 => "read",
        _ => "none",
    }
    .into()
}

impl EventSource for LiveEvents {
    fn login(&mut self, provider: &str, project: &str) -> Result<String, String> {
        self.service
            .hosts()
            .require(provider)?
            .current_user(Path::new(project))
    }
    fn comments(&mut self, item: &Item) -> Result<Vec<Comment>, String> {
        let mut comments = self.service.thread(item)?.comments;
        // Each author's own permission on the repository is looked up: how
        // they relate to it (an organisation member, a read-only
        // collaborator) does not say whether they can push.
        for comment in &mut comments {
            self.mark_permission(item, comment);
            for reply in &mut comment.replies {
                self.mark_permission(item, reply);
            }
        }
        Ok(comments)
    }
    fn open_pull_requests(
        &mut self,
        provider: &str,
        project: &str,
        repo: &str,
        review_requested: bool,
    ) -> Result<Vec<(Item, Checks)>, String> {
        self.service.hosts().require(provider)?.open_pull_requests(
            Path::new(project),
            repo,
            review_requested,
            OPEN_LIMIT,
        )
    }
    fn merged_pull_requests(
        &mut self,
        provider: &str,
        project: &str,
        repo: &str,
    ) -> Result<Vec<(Item, String, String)>, String> {
        self.service
            .hosts()
            .require(provider)?
            .merged_pull_requests(Path::new(project), repo, MERGED_LIMIT)
    }
    fn assigned_issues(
        &mut self,
        provider: &str,
        project: &str,
        repo: &str,
    ) -> Result<Vec<Item>, String> {
        self.service.hosts().require(provider)?.assigned_issues(
            Path::new(project),
            repo,
            ASSIGNED_LIMIT,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::Check;

    fn pr(provider: &str, number: i64, updated: &str) -> Item {
        Item {
            provider: provider.into(),
            kind: "pr".into(),
            number,
            title: format!("PR {number}"),
            url: format!("https://example.com/acme/app/pull/{number}"),
            state: "open".into(),
            updated_at: updated.into(),
            repo: "acme/app".into(),
            project_path: "/repo".into(),
            ..Default::default()
        }
    }
    fn said(id: &str, kind: &str, author: &str, body: &str) -> Comment {
        Comment {
            id: id.into(),
            kind: kind.into(),
            author: author.into(),
            permission: "write".into(),
            body: body.into(),
            created_at: "2026-11-11T10:00:00Z".into(),
            url: format!("https://example.com/c/{id}"),
            ..Default::default()
        }
    }
    #[test]
    fn a_comment_item_is_timed_by_the_comment_not_the_pull_request() {
        // A reviewer's posting window compares this time with when its
        // review ran, so it must be when the comment was made, on either
        // forge, however recently the pull request itself changed.
        for provider in ["github", "gitlab"] {
            let pr = pr(provider, 7, "2026-11-28T17:00:00Z");
            let item = comment_items(&pr, &[said("c1", "comment", "alice", "x")], "").remove(0);
            assert_eq!(item.updated_at, "2026-11-11T10:00:00Z", "{provider}");
            assert_eq!(
                item.updated_ms(),
                crate::inbox::timestamp_ms("2026-11-11T10:00:00Z"),
                "{provider}"
            );
        }
    }
    fn watch(provider: &str, event: &str, since: i64) -> Watch {
        Watch {
            provider: provider.into(),
            event: event.into(),
            cwd: "/repo".into(),
            since,
        }
    }

    #[test]
    fn every_kind_of_comment_and_reply_is_its_own_event() {
        let mut thread = said("t1", "review_comment", "alice", "Rename this");
        thread.path = "src/login.rs".into();
        thread.line = Some(42);
        thread.replies = vec![said("t2", "review_comment", "bob", "Agreed")];
        let mut approved = said("r1", "review", "carol", "");
        approved.state = "APPROVED".into();
        let mut silent = said("r2", "review", "carol", "  ");
        silent.state = "COMMENTED".into();
        let mut stranger = said("c9", "comment", "mallory", "Hi");
        stranger.permission = "read".into();
        let comments = [
            said("c1", "comment", "alice", "Looks good"),
            thread,
            approved,
            silent,
            said("", "comment", "alice", "No id"),
            said("c2", "comment", "Gespan-Bot", "Pushed a fix"),
            stranger,
        ];
        let items = comment_items(&pr("github", 7, ""), &comments, "@gespan-bot");
        let seen: Vec<_> = items
            .iter()
            .map(|item| {
                let o = item.occurrence.as_ref().unwrap();
                (
                    o.id.as_str(),
                    o.author.as_str(),
                    o.body.as_str(),
                    o.mine,
                    o.trusted,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("c1", "alice", "Looks good", false, true),
                (
                    "t1",
                    "alice",
                    "On src/login.rs:42:\nRename this",
                    false,
                    true
                ),
                ("t2", "bob", "Agreed", false, true),
                ("r1", "carol", "Approved these changes.", false, true),
                ("c2", "Gespan-Bot", "Pushed a fix", true, true),
                ("c9", "mallory", "Hi", false, false),
            ]
        );
        let first = &items[0];
        assert_eq!(
            first.occurrence.as_ref().unwrap().event,
            GITHUB_COMMENT_EVENT
        );
        assert_eq!(first.kind, "pr");
        assert_eq!(first.url, "https://example.com/c/c1");
        assert_eq!(first.created_at, "2026-11-11T10:00:00Z");
        assert_eq!(first.project_path, "/repo");
        assert_eq!(first.key(), "github:acme/app:pr:7:pull_request_comment:c1");
        assert_ne!(first.key(), pr("github", 7, "").key());
        // On GitLab the same comment raises GitLab's event.
        let gitlab = comment_items(&pr("gitlab", 7, ""), &comments[..1], "");
        assert_eq!(
            gitlab[0].occurrence.as_ref().unwrap().event,
            GITLAB_COMMENT_EVENT
        );
        // A comment without a link points at the pull request; a huge one is cut.
        let mut long = said(
            "c3",
            "comment",
            "alice",
            &"x".repeat(MAX_OCCURRENCE_TEXT * 2),
        );
        long.url.clear();
        let item = comment_items(&pr("github", 7, ""), &[long], "").remove(0);
        assert_eq!(item.url, "https://example.com/acme/app/pull/7");
        assert_eq!(
            item.occurrence.unwrap().body.chars().count(),
            MAX_OCCURRENCE_TEXT
        );
        // Event items survive being saved for a retry; old ones have none.
        let saved: Item = serde_json::from_str(&serde_json::to_string(first).unwrap()).unwrap();
        assert_eq!(&saved, first);
        assert_eq!(serde_json::from_str::<Item>("{}").unwrap().occurrence, None);
        assert!(!serde_json::to_string(&pr("github", 7, ""))
            .unwrap()
            .contains("occurrence"));
    }

    #[test]
    fn only_failing_checks_raise_events_named_by_workflow_and_commit() {
        let checks = Checks {
            head_oid: "abc1234def".into(),
            checks: vec![
                Check {
                    name: "test".into(),
                    workflow: "CI".into(),
                    state: "fail".into(),
                    completed_at: Some("2026-11-11T09:05:00Z".into()),
                    ..Default::default()
                },
                Check {
                    name: "deploy/preview".into(),
                    state: "fail".into(),
                    started_at: Some("2026-11-11T09:02:00Z".into()),
                    url: Some("https://deploy.example/1".into()),
                    ..Default::default()
                },
                Check {
                    name: "lint".into(),
                    state: "pending".into(),
                    ..Default::default()
                },
                Check {
                    name: "build".into(),
                    state: "pass".into(),
                    ..Default::default()
                },
            ],
        };
        let items = check_failed_items(&pr("github", 7, "2026-11-11T08:00:00Z"), &checks);
        let seen: Vec<_> = items
            .iter()
            .map(|item| {
                let o = item.occurrence.as_ref().unwrap();
                (
                    o.id.as_str(),
                    o.body.as_str(),
                    item.created_at.as_str(),
                    item.url.as_str(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                (
                    "abc1234def:CI / test",
                    "Check \"CI / test\" failed on commit abc1234.",
                    "2026-11-11T09:05:00Z",
                    "https://example.com/acme/app/pull/7"
                ),
                (
                    "abc1234def:deploy/preview",
                    "Check \"deploy/preview\" failed on commit abc1234.",
                    "2026-11-11T09:02:00Z",
                    "https://deploy.example/1"
                ),
            ]
        );
    }

    #[test]
    fn a_review_command_comment_raises_the_command_event_on_both_forges() {
        for (provider, comment_event, command_event) in [
            ("github", GITHUB_COMMENT_EVENT, GITHUB_REVIEW_COMMAND_EVENT),
            ("gitlab", GITLAB_COMMENT_EVENT, GITLAB_REVIEW_COMMAND_EVENT),
        ] {
            let mut inline = said("c4", "review_comment", "alice", "/gespan review");
            inline.path = "src/a.rs".into();
            inline.line = Some(3);
            let comments = [
                said("c1", "comment", "alice", "/gespan review"),
                said(
                    "c2",
                    "comment",
                    "alice",
                    "\n  /GESPAN Review focus on auth\nthanks",
                ),
                said("c3", "comment", "alice", "Please /gespan review this"),
                said("c5", "comment", "alice", "/gespan reviewer"),
                said("c6", "comment", "alice", "/gespan"),
                said("c7", "comment", "alice", "/review"),
                inline,
            ];
            let items = comment_items(&pr(provider, 7, ""), &comments, "");
            let events: Vec<(&str, &str)> = items
                .iter()
                .map(|i| {
                    let o = i.occurrence.as_ref().unwrap();
                    (o.id.as_str(), o.event.as_str())
                })
                .collect();
            assert_eq!(
                events,
                [
                    ("c1", command_event),
                    ("c2", command_event),
                    ("c3", comment_event),
                    ("c5", comment_event),
                    ("c6", comment_event),
                    ("c7", comment_event),
                    ("c4", command_event),
                ],
                "{provider}"
            );
            // The asker's note stays in the body as data.
            assert!(items[1]
                .occurrence
                .as_ref()
                .unwrap()
                .body
                .contains("focus on auth"));
        }
    }

    #[test]
    fn comments_are_read_when_only_the_review_command_is_watched() {
        let since = crate::inbox::timestamp_ms("2026-11-11T09:00:00Z");
        let watches = [
            watch("github", GITHUB_REVIEW_COMMAND_EVENT, since),
            watch("gitlab", GITLAB_REVIEW_COMMAND_EVENT, since),
        ];
        let listed = vec![
            pr("github", 1, "2026-11-11T10:00:00Z"),
            pr("gitlab", 3, "2026-11-11T10:00:00Z"),
        ];
        let mut fake = Fake::default();
        fake.comments
            .insert(1, Ok(vec![said("a", "comment", "alice", "/gespan review")]));
        fake.comments
            .insert(3, Ok(vec![said("b", "comment", "alice", "/gespan review")]));
        let out = watch_events(&watches, &listed, &HashMap::new(), &mut fake);
        assert_eq!(
            out.items.iter().map(Item::key).collect::<Vec<_>>(),
            [
                "github:acme/app:pr:1:pull_request_review_command:a",
                "gitlab:acme/app:pr:3:merge_request_review_command:b"
            ]
        );
    }

    /// Answers from memory and records what it was asked.
    #[derive(Default)]
    struct Fake {
        comments: HashMap<i64, Result<Vec<Comment>, String>>,
        open: Vec<(Item, Checks)>,
        review: Vec<(Item, Checks)>,
        merged: Vec<(Item, String, String)>,
        assigned: Vec<Item>,
        asked: Vec<String>,
    }
    impl EventSource for Fake {
        fn login(&mut self, provider: &str, project: &str) -> Result<String, String> {
            self.asked.push(format!("login {provider} {project}"));
            Ok("gespan-bot".into())
        }
        fn comments(&mut self, item: &Item) -> Result<Vec<Comment>, String> {
            self.asked
                .push(format!("comments {} {}", item.provider, item.number));
            self.comments
                .get(&item.number)
                .cloned()
                .unwrap_or(Ok(Vec::new()))
        }
        fn open_pull_requests(
            &mut self,
            _provider: &str,
            project: &str,
            repo: &str,
            review_requested: bool,
        ) -> Result<Vec<(Item, Checks)>, String> {
            self.asked
                .push(format!("open {project} {repo} review={review_requested}"));
            Ok(if review_requested {
                self.review.clone()
            } else {
                self.open.clone()
            })
        }
        fn merged_pull_requests(
            &mut self,
            _provider: &str,
            project: &str,
            repo: &str,
        ) -> Result<Vec<(Item, String, String)>, String> {
            self.asked.push(format!("merged {project} {repo}"));
            Ok(self.merged.clone())
        }
        fn assigned_issues(
            &mut self,
            _provider: &str,
            project: &str,
            repo: &str,
        ) -> Result<Vec<Item>, String> {
            self.asked.push(format!("assigned {project} {repo}"));
            Ok(self.assigned.clone())
        }
    }

    #[test]
    fn comments_are_read_only_for_changed_open_pull_requests_and_failures_are_retried() {
        let since = crate::inbox::timestamp_ms("2026-11-11T09:00:00Z");
        let watches = [
            watch("github", GITHUB_COMMENT_EVENT, since),
            watch("gitlab", GITLAB_COMMENT_EVENT, since),
        ];
        let mut merged = pr("github", 4, "2026-11-11T10:00:00Z");
        merged.state = "merged".into();
        let mut elsewhere = pr("github", 5, "2026-11-11T10:00:00Z");
        elsewhere.project_path = "/other".into();
        let mut issue = pr("github", 6, "2026-11-11T10:00:00Z");
        issue.kind = "issue".into();
        let listed = vec![
            pr("github", 1, "2026-11-11T10:00:00Z"),
            pr("github", 2, "2026-11-11T10:00:00Z"),
            pr("gitlab", 3, "2026-11-11T10:00:00Z"),
            merged,
            elsewhere,
            issue,
            pr("github", 7, "2026-11-11T08:00:00Z"),
        ];
        let mut fake = Fake::default();
        fake.comments
            .insert(1, Ok(vec![said("a", "comment", "alice", "Hi")]));
        fake.comments.insert(2, Err("GitHub is unreachable".into()));
        fake.comments
            .insert(3, Ok(vec![said("b", "comment", "alice", "Hallo")]));
        let mut read = HashMap::new();
        let out = watch_events(&watches, &listed, &read, &mut fake);
        assert_eq!(
            out.items.iter().map(Item::key).collect::<Vec<_>>(),
            [
                "github:acme/app:pr:1:pull_request_comment:a",
                "gitlab:acme/app:pr:3:merge_request_comment:b"
            ]
        );
        assert_eq!(out.errors, ["GitHub is unreachable"]);
        assert_eq!(
            out.read
                .iter()
                .map(|(key, _)| key.as_str())
                .collect::<Vec<_>>(),
            [listed[0].key(), listed[2].key()]
        );
        assert_eq!(
            fake.asked,
            [
                "login github /repo",
                "comments github 1",
                "comments github 2",
                "login gitlab /repo",
                "comments gitlab 3"
            ],
            "the account is looked up once per forge and project"
        );
        // Nothing else is watched, so no list calls were made.
        read.extend(out.read);

        // Next refresh: only the one that failed is asked again, until
        // another one changes.
        let mut fake = Fake::default();
        watch_events(&watches, &listed, &read, &mut fake);
        assert_eq!(fake.asked, ["login github /repo", "comments github 2"]);
        let mut changed = listed.clone();
        changed[0] = pr("github", 1, "2026-11-11T11:00:00Z");
        let mut fake = Fake::default();
        watch_events(&watches, &changed, &read, &mut fake);
        assert_eq!(
            fake.asked,
            [
                "login github /repo",
                "comments github 1",
                "comments github 2"
            ]
        );
        // With nobody watching, nothing is asked at all.
        let mut fake = Fake::default();
        let out = watch_events(&[], &listed, &HashMap::new(), &mut fake);
        assert!(out.items.is_empty() && fake.asked.is_empty());
    }

    #[test]
    fn list_events_are_asked_once_per_watched_repository_and_land_in_its_project() {
        let watches = [
            watch("github", CHECK_FAILED_EVENT, 0),
            watch("github", REVIEW_REQUESTED_EVENT, 0),
            watch("github", MERGED_EVENT, 0),
            watch("github", ISSUE_ASSIGNED_EVENT, 0),
        ];
        // The list gives the repository (an old row's is GitHub); gh's items have no project.
        let bare = |number: i64, kind: &str| Item {
            kind: kind.into(),
            number,
            title: format!("Item {number}"),
            updated_at: "2026-11-11T10:00:00Z".into(),
            repo: "acme/app".into(),
            ..Default::default()
        };
        let failing = Checks {
            head_oid: "abc".into(),
            checks: vec![Check {
                name: "test".into(),
                state: "fail".into(),
                ..Default::default()
            }],
        };
        let mut fake = Fake {
            open: vec![(bare(1, "pr"), failing.clone())],
            review: vec![(bare(2, "pr"), failing)],
            merged: vec![(bare(3, "pr"), "2026-11-11T10:00:00Z".into(), "alice".into())],
            assigned: vec![bare(4, "issue")],
            ..Default::default()
        };
        let mut other = pr("gitlab", 9, "2026-11-11T10:00:00Z");
        other.repo = "acme/gl".into();
        let listed = vec![
            pr("", 10, "2026-11-11T10:00:00Z"),
            pr("github", 11, "2026-11-11T10:00:00Z"),
            other,
        ];
        let out = watch_events(&watches, &listed, &HashMap::new(), &mut fake);
        assert_eq!(
            fake.asked,
            [
                "open /repo acme/app review=false",
                "open /repo acme/app review=true",
                "merged /repo acme/app",
                "login github /repo",
                "assigned /repo acme/app"
            ],
            "one repository, asked once, however many of its items are listed"
        );
        let seen: Vec<_> = out
            .items
            .iter()
            .map(|item| {
                (
                    item.provider.as_str(),
                    item.project_path.as_str(),
                    item.number,
                    item.occurrence.as_ref().unwrap().event.as_str(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("github", "/repo", 1, CHECK_FAILED_EVENT),
                ("github", "/repo", 2, REVIEW_REQUESTED_EVENT),
                ("github", "/repo", 3, MERGED_EVENT),
                ("github", "/repo", 4, ISSUE_ASSIGNED_EVENT),
            ]
        );
        // A project nobody watches for these is not asked.
        let mut fake = Fake::default();
        let mut elsewhere = pr("github", 10, "2026-11-11T10:00:00Z");
        elsewhere.project_path = "/other".into();
        watch_events(&watches, &[elsewhere], &HashMap::new(), &mut fake);
        assert!(fake.asked.is_empty());
    }

    #[test]
    fn an_author_whose_permission_cannot_be_found_is_not_trusted_and_not_asked_again() {
        // An old row with no provider is GitHub, and shares GitHub's answers.
        for provider in ["github", ""] {
            let mut live = LiveEvents::new(Service {
                data_dir: std::env::temp_dir(),
                cwd: std::env::temp_dir(),
            });
            // A project on another machine cannot be asked through this machine's
            // gh, and a bot's login is not one GitHub's permission lookup takes.
            let item = Item {
                provider: provider.into(),
                repo: "acme/app".into(),
                project_path: "remote://box/work/app".into(),
                ..Default::default()
            };
            let mut comment = said("c1", "comment", "alice", "Hi");
            comment.permission.clear();
            comment.author_association = "OWNER".into();
            live.mark_permission(&item, &mut comment);
            assert_eq!(comment.permission, "");
            assert!(
                !comment_items(&pr("github", 7, ""), &[comment.clone()], "")[0]
                    .occurrence
                    .as_ref()
                    .unwrap()
                    .trusted
            );
            // The answer is kept for the refresh, so the next comment by the same
            // author is not looked up again.
            assert_eq!(
                live.access
                    .get(&("github".into(), "acme/app".into(), "alice".into())),
                Some(&String::new())
            );
        }
    }

    #[test]
    fn a_project_on_another_machine_is_not_asked_through_this_machines_gh() {
        let mut live = LiveEvents::new(Service {
            data_dir: std::env::temp_dir(),
            cwd: std::env::temp_dir(),
        });
        let error = live
            .open_pull_requests("github", "remote://box/work/app", "acme/app", false)
            .unwrap_err();
        assert!(error.contains("on another machine"), "{error}");
        assert!(live.login("github", "remote://box/work/app").is_err());
    }
}
