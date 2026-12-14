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
        // An old row's empty provider is GitHub's: name it before matching.
        let Ok(provider) = item.provider_id() else {
            continue;
        };
        let item = &Item {
            provider: provider.into(),
            ..item.clone()
        };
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
mod tests;
