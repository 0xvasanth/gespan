//! GitHub Inbox models and parsers shared with the original implementation.
use super::review::{
    latest_reviews, CheckSummary, LineComment, Outcome, Review, Side, TtlCache, Verdict,
};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
const MAX_PR_DIFF_BYTES: usize = 2 * 1024 * 1024;
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubLabel {
    pub name: String,
    pub color: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubAssignee {
    pub login: String,
    pub avatar_url: String,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubWorkItem {
    pub kind: String,
    pub number: i64,
    pub title: String,
    pub url: String,
    pub state: String,
    pub state_reason: String,
    pub created_at: String,
    pub updated_at: String,
    pub labels: Vec<GitHubLabel>,
    pub assignees: Vec<GitHubAssignee>,
    pub draft: bool,
    pub repo: String,
    /// Who opened it, when the list says.
    pub author: String,
    /// Pull requests (see [`super::Item`]): the review and check fields the
    /// Pull requests page groups by.
    pub review_decision: String,
    pub reviews: Vec<Review>,
    pub requested_reviewers: Vec<String>,
    pub viewer: String,
    pub check_summary: CheckSummary,
    pub additions: i64,
    pub deletions: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubWorkItemDetails {
    pub body: String,
    pub author: String,
    pub author_avatar_url: String,
    pub base_ref_name: String,
    pub head_ref_name: String,
    pub review_decision: String,
    /// Who is asked to review: user logins, or team names.
    pub review_requests: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubWorkItemComment {
    pub id: String,
    pub kind: String,
    pub author: String,
    /// How the author relates to the repository, as GitHub says:
    /// `OWNER`, `MEMBER`, `COLLABORATOR`, `CONTRIBUTOR`, `NONE`...
    pub author_association: String,
    pub author_avatar_url: String,
    pub body: String,
    pub created_at: String,
    pub url: String,
    pub state: String,
    pub path: String,
    pub line: Option<i64>,
    /// `RIGHT` or `LEFT` while the comment's line is on the current diff.
    pub side: String,
    pub resolved: bool,
    pub thread_id: String,
    pub replies: Vec<GitHubWorkItemComment>,
    pub author_bot: bool,
    pub resolvable: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubWorkItemCommit {
    pub oid: String,
    pub message_headline: String,
    pub author: String,
    pub committed_date: String,
    pub url: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubWorkItemThread {
    pub comments: Vec<GitHubWorkItemComment>,
    pub commits: Vec<GitHubWorkItemCommit>,
    pub truncated: bool,
    pub review_decision: String,
    pub base_ref_name: String,
    pub head_ref_name: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubPrFile {
    pub path: String,
    pub additions: i64,
    pub deletions: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubPrDiff {
    pub additions: i64,
    pub deletions: i64,
    pub files: Vec<GitHubPrFile>,
    pub patch: String,
    pub truncated: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubPrCheck {
    pub name: String,
    pub workflow: String,
    pub state: String,
    pub url: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubPrChecks {
    pub head_oid: String,
    pub checks: Vec<GitHubPrCheck>,
}

pub(crate) fn git_github_repositories_for(root: &Path) -> Result<Vec<String>, String> {
    let json = gh_checked(root, &["repo", "view", "--json", "nameWithOwner,parent"])?;
    parse_github_repositories(&json)
}

fn parse_github_repositories(json: &str) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Owner {
        login: String,
    }
    #[derive(Deserialize)]
    struct Parent {
        name: String,
        owner: Owner,
    }
    #[derive(Deserialize)]
    struct View {
        #[serde(rename = "nameWithOwner")]
        name_with_owner: String,
        #[serde(default)]
        parent: Option<Parent>,
    }

    let view: View = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let (owner, name) = split_github_repo(&view.name_with_owner)?;
    let mut repos = vec![format!("{owner}/{name}")];
    if let Some(parent) = view.parent {
        let parent = format!("{}/{}", parent.owner.login, parent.name);
        let (owner, name) = split_github_repo(&parent)?;
        let parent = format!("{owner}/{name}");
        if !repos[0].eq_ignore_ascii_case(&parent) {
            repos.push(parent);
        }
    }
    Ok(repos)
}

pub(crate) fn git_github_work_items_for(
    root: &Path,
    repo: &str,
    kind: &str,
    assigned_to_me: bool,
    state: &str,
    search: &str,
    limit: u32,
) -> Result<Vec<GitHubWorkItem>, String> {
    let kind = kind.trim();
    if kind != "issue" && kind != "pr" {
        return Err("Unknown GitHub task kind".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let state = if state.trim().eq_ignore_ascii_case("all") {
        "all"
    } else {
        "open"
    };
    // The Pull requests page's poll: one light query, skipped when nothing
    // changed (see `github_poll`).
    if kind == "pr" && state == "open" && !assigned_to_me && search.trim().is_empty() {
        let mut items = super::github_poll::open_pull_requests(root, &repo, limit)?;
        let viewer = cached_github_login(root);
        for item in &mut items {
            item.viewer = viewer.clone();
            // Your own failing pull request says which check failed.
            if item.check_summary.failed > 0
                && !viewer.is_empty()
                && item.author.eq_ignore_ascii_case(&viewer)
            {
                item.check_summary.failed_names = super::github_poll::failed_check_names(
                    root,
                    &repo,
                    item.number,
                    &item.updated_at,
                );
            }
        }
        return Ok(items);
    }
    let limit = limit.clamp(1, 100).to_string();
    let fields = if kind == "pr" {
        GITHUB_PR_LIST_FIELDS
    } else {
        "number,title,url,state,stateReason,createdAt,updatedAt,labels,assignees,author"
    };
    let mut args = vec![
        kind.to_string(),
        "list".into(),
        "--state".into(),
        state.into(),
        "--limit".into(),
        limit,
        "--repo".into(),
        repo.clone(),
        "--json".into(),
        fields.into(),
    ];
    if assigned_to_me {
        args.push("--assignee".into());
        args.push("@me".into());
    }
    let search = search.trim();
    if !search.is_empty() {
        args.push("--search".into());
        args.push(search.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let json = gh_checked(root, &refs)?;
    let mut items = parse_github_work_items(&json, kind, &repo)?;
    if kind == "pr" && !items.is_empty() {
        // Who "you" are, so the Pull requests page can tell your reviews apart.
        let viewer = cached_github_login(root);
        for item in &mut items {
            item.viewer = viewer.clone();
        }
    }
    Ok(items)
}

/// What a pull request row carries in the list: enough for the Pull requests page to
/// group it by who is waiting, and show its size and checks.
/// No `statusCheckRollup`: every check of every row made the list time out
/// on large repositories. The Pull requests page's own poll reads check
/// counts instead (see `github_poll`).
const GITHUB_PR_LIST_FIELDS: &str = "number,title,url,state,createdAt,updatedAt,labels,assignees,isDraft,author,additions,deletions,reviewDecision,reviewRequests,latestReviews";

/// The signed-in login for `root`'s `gh`, asked at most every few minutes;
/// empty when `gh` can't say.
fn cached_github_login(root: &Path) -> String {
    static LOGINS: TtlCache<String> = TtlCache::new(
        std::time::Duration::from_secs(300),
        std::time::Duration::from_secs(60),
    );
    LOGINS
        .get(&root.to_string_lossy(), || git_github_login_for(root))
        .unwrap_or_default()
}

/// How one entry of `statusCheckRollup` counts. A CheckRun that is not
/// completed is pending; a completed one counts by its conclusion, where
/// skipped and neutral pass and cancelled fails. A StatusContext counts by
/// its state.
fn github_rollup_outcome(row: &GitHubStatusCheckRow) -> (String, Outcome) {
    let is_status_context = if row.typename.is_empty() {
        !row.context.is_empty()
    } else {
        row.typename.eq_ignore_ascii_case("StatusContext")
    };
    if is_status_context {
        let outcome = match row.state.trim().to_ascii_uppercase().as_str() {
            "SUCCESS" => Outcome::Passed,
            "FAILURE" | "ERROR" => Outcome::Failed,
            _ => Outcome::Pending,
        };
        return (row.context.clone(), outcome);
    }
    let status = row.status.trim().to_ascii_uppercase();
    let outcome = if status.is_empty() || status == "COMPLETED" {
        match row
            .conclusion
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase()
            .as_str()
        {
            "SUCCESS" | "NEUTRAL" | "SKIPPED" => Outcome::Passed,
            "FAILURE" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE"
            | "ERROR" => Outcome::Failed,
            // A newer run of the same check replaced it.
            "STALE" => Outcome::Ignored,
            _ => Outcome::Pending,
        }
    } else {
        Outcome::Pending
    };
    (row.name.clone(), outcome)
}

fn github_review_args(
    repo: &str,
    number: i64,
    verdict: Verdict,
    body_file: Option<&str>,
) -> Result<Vec<String>, String> {
    if number <= 0 {
        return Err("Invalid GitHub item number".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let mut args = vec![
        "pr".to_string(),
        "review".into(),
        number.to_string(),
        "--repo".into(),
        format!("{owner}/{name}"),
        match verdict {
            Verdict::Approve => "--approve",
            Verdict::RequestChanges => "--request-changes",
            Verdict::Comment => "--comment",
        }
        .into(),
    ];
    if let Some(path) = body_file {
        args.push("--body-file".into());
        args.push(path.into());
    }
    Ok(args)
}

/// `gh pr review`: approve, request changes or comment. GitHub turns down a
/// request for changes or a comment without a body.
/// The reviews API's body: the verdict, its summary and each line comment on
/// its file, line and side.
pub(crate) fn github_review_payload(
    verdict: Verdict,
    body: &str,
    comments: &[LineComment],
) -> serde_json::Value {
    let mut payload = serde_json::json!({
        "event": match verdict {
            Verdict::Approve => "APPROVE",
            Verdict::RequestChanges => "REQUEST_CHANGES",
            Verdict::Comment => "COMMENT",
        },
        "comments": comments
            .iter()
            .map(|c| {
                let side = |side: Side| if side == Side::Old { "LEFT" } else { "RIGHT" };
                let mut entry = serde_json::json!({
                    "path": c.path,
                    "line": c.end.line,
                    "side": side(c.end.side),
                    "body": c.body.trim(),
                });
                if let Some(start) = c.range_start() {
                    entry["start_line"] = start.line.into();
                    entry["start_side"] = side(start.side).into();
                }
                entry
            })
            .collect::<Vec<_>>(),
    });
    if !body.trim().is_empty() {
        payload["body"] = body.trim().into();
    }
    payload
}

pub(crate) fn git_github_pr_review_for(
    root: &Path,
    repo: &str,
    number: i64,
    verdict: Verdict,
    body: &str,
    comments: &[LineComment],
) -> Result<(), String> {
    let body = body.trim();
    if !comments.is_empty() {
        // `gh pr review` takes no line comments: the reviews API does.
        let (owner, name) = split_github_repo(repo)?;
        if number <= 0 {
            return Err("Invalid GitHub item number".into());
        }
        let payload = github_review_payload(verdict, body, comments).to_string();
        let endpoint = format!("repos/{owner}/{name}/pulls/{number}/reviews");
        return with_temp_markdown(&payload, |path| {
            gh_run(
                root,
                &["api", "--method", "POST", &endpoint, "--input", path],
                true,
            )
        })
        .map(drop);
    }
    if body.is_empty() {
        if verdict != Verdict::Approve {
            return Err("GitHub needs a message to request changes or comment".into());
        }
        let args = github_review_args(repo, number, verdict, None)?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        return gh_run(root, &refs, true).map(drop);
    }
    with_temp_markdown(body, |path| {
        let args = github_review_args(repo, number, verdict, Some(path))?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        gh_run(root, &refs, true)
    })
    .map(drop)
}

/// Open pull requests anywhere that ask for your review: one `gh search`.
pub(crate) fn git_github_review_requests_for(root: &Path) -> Result<Vec<GitHubWorkItem>, String> {
    let json = gh_checked(
        root,
        &[
            "search",
            "prs",
            "--review-requested=@me",
            "--state=open",
            "--limit",
            "50",
            "--json",
            "number,title,url,state,createdAt,updatedAt,labels,assignees,isDraft,author,repository",
        ],
    )?;
    let viewer = cached_github_login(root);
    let mut items = parse_github_work_items(&json, "pr", "")?;
    items.retain(|item| !item.repo.is_empty());
    for item in &mut items {
        item.viewer = viewer.clone();
        // The search says only that you are asked.
        if !viewer.is_empty() {
            item.requested_reviewers = vec![viewer.clone()];
        }
    }
    Ok(items)
}

/// Repositories you can reach whose name matches `query`: an `owner/name`
/// is looked up directly; anything else is searched among your own and
/// your organizations' repositories, at most 20.
pub(crate) fn git_github_search_repos_for(
    root: &Path,
    query: &str,
) -> Result<Vec<(String, String)>, String> {
    let query = query.trim();
    if let Ok((owner, name)) = split_github_repo(query) {
        if !name.is_empty() && !query.contains(char::is_whitespace) {
            let json = gh_checked(
                root,
                &[
                    "repo",
                    "view",
                    &format!("{owner}/{name}"),
                    "--json",
                    "nameWithOwner,description",
                ],
            );
            if let Ok(json) = json {
                return parse_github_repo_hits(&format!("[{json}]"));
            }
        }
    }
    let owners = github_owners(root)?;
    let mut args = vec![
        "search".to_string(),
        "repos".into(),
        query.into(),
        "--limit".into(),
        "20".into(),
        "--json".into(),
        "fullName,description".into(),
    ];
    for owner in owners.iter().take(30) {
        args.push("--owner".into());
        args.push(owner.clone());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    parse_github_repo_hits(&gh_checked(root, &refs)?)
}

/// You and your organizations, the owners "Add a repo" searches.
fn github_owners(root: &Path) -> Result<Vec<String>, String> {
    static OWNERS: TtlCache<Vec<String>> = TtlCache::new(
        std::time::Duration::from_secs(600),
        std::time::Duration::from_secs(60),
    );
    OWNERS.get(&root.to_string_lossy(), || {
        let login = git_github_login_for(root)?;
        let orgs = gh_run(
            root,
            &["api", "user/orgs", "--paginate", "--jq", ".[].login"],
            true,
        )
        .unwrap_or_default();
        let mut owners = vec![login];
        owners.extend(
            orgs.lines()
                .map(str::trim)
                .filter(|org| !org.is_empty())
                .map(str::to_string),
        );
        Ok(owners)
    })
}

fn parse_github_repo_hits(json: &str) -> Result<Vec<(String, String)>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        #[serde(default)]
        full_name: String,
        #[serde(default)]
        name_with_owner: String,
        #[serde(default)]
        description: Option<String>,
    }
    let rows: Vec<Row> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let repo = if row.full_name.is_empty() {
                row.name_with_owner
            } else {
                row.full_name
            };
            let (owner, name) = split_github_repo(&repo).ok()?;
            Some((
                format!("{owner}/{name}"),
                row.description.unwrap_or_default().trim().to_string(),
            ))
        })
        .collect())
}

pub(crate) fn git_github_work_item_for(
    root: &Path,
    repo: &str,
    kind: &str,
    number: i64,
) -> Result<GitHubWorkItem, String> {
    let kind = kind.trim();
    if kind != "issue" && kind != "pr" {
        return Err("Unknown GitHub task kind".into());
    }
    if number <= 0 {
        return Err("GitHub task number must be positive".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let number = number.to_string();
    let fields = if kind == "pr" {
        "number,title,url,state,createdAt,updatedAt,labels,assignees,isDraft,author"
    } else {
        "number,title,url,state,stateReason,createdAt,updatedAt,labels,assignees,author"
    };
    let json = gh_checked(
        root,
        &[kind, "view", &number, "--repo", &repo, "--json", fields],
    )?;
    parse_github_work_item(&json, kind, &repo)
}

fn github_pr_action_args(repo: &str, number: i64, action: &str) -> Result<Vec<String>, String> {
    if number <= 0 {
        return Err("GitHub pull request number must be positive".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let number = number.to_string();
    let args = match action.trim() {
        "merge" => vec!["pr", "merge", &number, "--repo", &repo, "--merge"],
        "squash" => vec!["pr", "merge", &number, "--repo", &repo, "--squash"],
        "rebase" => vec!["pr", "merge", &number, "--repo", &repo, "--rebase"],
        "draft" => vec!["pr", "ready", &number, "--repo", &repo, "--undo"],
        "ready" => vec!["pr", "ready", &number, "--repo", &repo],
        "close" => vec!["pr", "close", &number, "--repo", &repo],
        "reopen" => vec!["pr", "reopen", &number, "--repo", &repo],
        _ => return Err("Unknown GitHub pull request action".into()),
    };
    Ok(args.into_iter().map(str::to_string).collect())
}

pub(crate) fn git_github_pr_action_for(
    root: &Path,
    repo: &str,
    number: i64,
    action: &str,
) -> Result<GitHubWorkItem, String> {
    let args = github_pr_action_args(repo, number, action)?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    // Successful mutation commands do not always write to stdout. Their exit
    // status confirms the action ran; the follow-up view fetches the new state.
    gh_run(root, &refs, true)?;
    git_github_work_item_for(root, repo, "pr", number)
}

pub(crate) fn git_github_work_item_details_for(
    root: &Path,
    repo: &str,
    kind: &str,
    number: i64,
) -> Result<GitHubWorkItemDetails, String> {
    let kind = kind.trim();
    if kind != "issue" && kind != "pr" {
        return Err("Unknown GitHub task kind".into());
    }
    if number <= 0 {
        return Err("Invalid GitHub item number".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let number = number.to_string();
    let fields = if kind == "pr" {
        "body,author,baseRefName,headRefName,reviewDecision,reviewRequests"
    } else {
        "body,author"
    };
    let json = gh_checked(
        root,
        &[kind, "view", &number, "--repo", &repo, "--json", fields],
    )?;
    parse_github_work_item_details(&json)
}

fn parse_github_work_item_details(json: &str) -> Result<GitHubWorkItemDetails, String> {
    #[derive(Deserialize)]
    struct Author {
        #[serde(default)]
        login: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        #[serde(default)]
        body: String,
        #[serde(default)]
        author: Option<Author>,
        #[serde(default)]
        base_ref_name: String,
        #[serde(default)]
        head_ref_name: String,
        #[serde(default)]
        review_decision: Option<String>,
        #[serde(default)]
        review_requests: Vec<Reviewer>,
    }
    /// A user has a login; a team has a name (and a slug).
    #[derive(Deserialize)]
    struct Reviewer {
        #[serde(default)]
        login: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        slug: String,
    }
    let row: Row = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let review_requests = row
        .review_requests
        .into_iter()
        .filter_map(|reviewer| {
            [reviewer.login, reviewer.name, reviewer.slug]
                .into_iter()
                .find(|value| !value.trim().is_empty())
        })
        .collect();
    let author = row.author.map(|author| author.login).unwrap_or_default();
    let author_avatar_url = github_avatar_url(&author);
    Ok(GitHubWorkItemDetails {
        body: row.body,
        author,
        author_avatar_url,
        base_ref_name: row.base_ref_name,
        head_ref_name: row.head_ref_name,
        review_decision: row.review_decision.unwrap_or_default(),
        review_requests,
    })
}

const GITHUB_ISSUE_THREAD_QUERY: &str = r#"
query InboxIssueThread($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    issue(number: $number) {
      comments(last: 40) {
        totalCount
        nodes {
          id
          author { login __typename }
          authorAssociation
          body
          createdAt
          url
          isMinimized
        }
      }
    }
  }
}
"#;

const GITHUB_PR_THREAD_QUERY: &str = r#"
query InboxPullRequestThread($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      reviewDecision
      baseRefName
      headRefName
      commits(last: 40) {
        totalCount
        nodes {
          commit {
            oid
            messageHeadline
            committedDate
            url
            author {
              name
              user { login }
            }
          }
        }
      }
      comments(last: 40) {
        totalCount
        nodes {
          id
          author { login __typename }
          authorAssociation
          body
          createdAt
          url
          isMinimized
        }
      }
      reviews(last: 40) {
        totalCount
        nodes {
          id
          author { login __typename }
          authorAssociation
          body
          state
          submittedAt
          url
        }
      }
      reviewThreads(last: 20) {
        totalCount
        nodes {
          id
          isResolved
          path
          diffSide
          comments(first: 8) {
            totalCount
            nodes {
              id
              author { login __typename }
              authorAssociation
              body
              createdAt
              url
              path
              line
              originalLine
              isMinimized
            }
          }
        }
      }
    }
  }
}
"#;

const GITHUB_REVIEW_REPLY_MUTATION: &str = r#"
mutation InboxReviewReply($threadId: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: {
    pullRequestReviewThreadId: $threadId
    body: $body
  }) {
    comment { url }
  }
}
"#;

pub(crate) fn git_github_work_item_thread_for(
    root: &Path,
    repo: &str,
    kind: &str,
    number: i64,
) -> Result<GitHubWorkItemThread, String> {
    let kind = kind.trim();
    if kind != "issue" && kind != "pr" {
        return Err("Unknown GitHub task kind".into());
    }
    if number <= 0 {
        return Err("Invalid GitHub item number".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let query = if kind == "pr" {
        GITHUB_PR_THREAD_QUERY
    } else {
        GITHUB_ISSUE_THREAD_QUERY
    };
    let owner_field = format!("owner={owner}");
    let name_field = format!("name={name}");
    let number_field = format!("number={number}");
    let json = gh_checked(
        root,
        &[
            "api",
            "graphql",
            "-f",
            &format!("query={query}"),
            "-F",
            &owner_field,
            "-F",
            &name_field,
            "-F",
            &number_field,
        ],
    )?;
    parse_github_work_item_thread(&json, kind)
}

fn github_comment_input<'a>(
    kind: &'a str,
    number: i64,
    body: &'a str,
) -> Result<(&'a str, &'a str), String> {
    let kind = kind.trim();
    if kind != "issue" && kind != "pr" {
        return Err("Unknown GitHub task kind".into());
    }
    if number <= 0 {
        return Err("Invalid GitHub item number".into());
    }
    let body = body.trim();
    if body.is_empty() {
        return Err("Comment cannot be empty".into());
    }
    Ok((kind, body))
}

pub(crate) fn git_github_work_item_comment_for(
    root: &Path,
    repo: &str,
    kind: &str,
    number: i64,
    body: &str,
    in_reply_to: &str,
) -> Result<String, String> {
    let (kind, body) = github_comment_input(kind, number, body)?;
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let reply = in_reply_to.trim();
    if !reply.is_empty() {
        return git_github_review_reply_for(root, reply, body);
    }
    let number = number.to_string();
    with_temp_markdown(body, |path| {
        let output = gh_checked(
            root,
            &[
                kind,
                "comment",
                &number,
                "--repo",
                &repo,
                "--body-file",
                path,
            ],
        )?;
        github_url_from_output(&output, "GitHub did not return a comment URL")
    })
}

const GITHUB_RESOLVE_THREAD_MUTATION: &str = r#"
mutation InboxResolveThread($threadId: ID!) {
  resolveReviewThread(input: { threadId: $threadId }) { thread { isResolved } }
}
"#;

const GITHUB_UNRESOLVE_THREAD_MUTATION: &str = r#"
mutation InboxUnresolveThread($threadId: ID!) {
  unresolveReviewThread(input: { threadId: $threadId }) { thread { isResolved } }
}
"#;

/// The `gh api graphql` arguments that mark a review thread resolved, or
/// open again.
pub(super) fn github_resolve_args(thread_id: &str, resolved: bool) -> Result<Vec<String>, String> {
    if !valid_github_node_id(thread_id) {
        return Err("Invalid review thread".into());
    }
    let mutation = if resolved {
        GITHUB_RESOLVE_THREAD_MUTATION
    } else {
        GITHUB_UNRESOLVE_THREAD_MUTATION
    };
    Ok(vec![
        "api".into(),
        "graphql".into(),
        "-f".into(),
        format!("query={mutation}"),
        "-F".into(),
        format!("threadId={thread_id}"),
    ])
}

pub(crate) fn git_github_resolve_thread_for(
    root: &Path,
    thread_id: &str,
    resolved: bool,
) -> Result<(), String> {
    let args = github_resolve_args(thread_id, resolved)?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    gh_checked(root, &args)?;
    Ok(())
}

pub(crate) fn git_github_review_reply_for(
    root: &Path,
    thread_id: &str,
    body: &str,
) -> Result<String, String> {
    if !valid_github_node_id(thread_id) {
        return Err("Invalid review thread".into());
    }
    let thread_field = format!("threadId={thread_id}");
    with_temp_markdown(body, |path| {
        let body_field = format!("body=@{path}");
        let json = gh_checked(
            root,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={GITHUB_REVIEW_REPLY_MUTATION}"),
                "-F",
                &thread_field,
                "-F",
                &body_field,
            ],
        )?;
        parse_github_review_reply_url(&json)
    })
}

fn with_temp_markdown(
    body: &str,
    run: impl FnOnce(&str) -> Result<String, String>,
) -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("gespan-comment-{stamp}.md"));
    std::fs::write(&path, body).map_err(|error| error.to_string())?;
    let path_str = path.to_string_lossy().into_owned();
    let result = run(&path_str);
    let _ = std::fs::remove_file(&path);
    result
}

fn valid_github_node_id(id: &str) -> bool {
    let id = id.trim();
    !id.is_empty()
        && id.len() < 256
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '='))
}

fn github_url_from_output(output: &str, missing: &str) -> Result<String, String> {
    output
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("http://") || line.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| {
            if output.trim().is_empty() {
                missing.to_string()
            } else {
                output.trim().to_string()
            }
        })
}

fn parse_github_review_reply_url(json: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    if let Some(message) = value
        .get("errors")
        .and_then(|errors| errors.as_array())
        .and_then(|errors| errors.first())
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
        .map(str::trim)
        .filter(|message| !message.is_empty())
    {
        return Err(message.to_string());
    }
    let url = value
        .pointer("/data/addPullRequestReviewThreadReply/comment/url")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        return Ok(url.to_string());
    }
    Err("GitHub did not return a comment URL".into())
}

pub(crate) fn split_github_repo(slug: &str) -> Result<(String, String), String> {
    let slug = slug.trim();
    let Some((owner, name)) = slug.split_once('/') else {
        return Err("GitHub did not return a repository".into());
    };
    let owner = owner.trim();
    let name = name.trim();
    if owner.is_empty()
        || name.is_empty()
        || name.contains('/')
        || owner.chars().any(char::is_whitespace)
        || name.chars().any(char::is_whitespace)
    {
        return Err("GitHub did not return a repository".into());
    }
    Ok((owner.to_string(), name.to_string()))
}

#[derive(Deserialize)]
struct GithubGraphqlEnvelope {
    #[serde(default)]
    data: Option<GithubGraphqlData>,
    #[serde(default)]
    errors: Vec<GithubGraphqlError>,
}

#[derive(Deserialize)]
struct GithubGraphqlError {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct GithubGraphqlData {
    repository: Option<GithubGraphqlRepository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GithubGraphqlRepository {
    issue: Option<GithubGraphqlIssue>,
    pull_request: Option<GithubGraphqlPullRequest>,
}

#[derive(Deserialize)]
struct GithubGraphqlIssue {
    #[serde(default)]
    comments: GithubGraphqlNodes<GithubGraphqlComment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GithubGraphqlPullRequest {
    #[serde(default)]
    review_decision: Option<String>,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    head_ref_name: String,
    #[serde(default)]
    commits: GithubGraphqlNodes<GithubGraphqlCommitNode>,
    #[serde(default)]
    comments: GithubGraphqlNodes<GithubGraphqlComment>,
    #[serde(default)]
    reviews: GithubGraphqlNodes<GithubGraphqlReview>,
    #[serde(default)]
    review_threads: GithubGraphqlNodes<GithubGraphqlReviewThread>,
}

#[derive(Deserialize)]
struct GithubGraphqlCommitNode {
    commit: GithubGraphqlCommit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GithubGraphqlCommit {
    #[serde(default)]
    oid: String,
    #[serde(default)]
    message_headline: String,
    #[serde(default)]
    committed_date: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    author: Option<GithubGraphqlCommitAuthor>,
}

#[derive(Deserialize)]
struct GithubGraphqlCommitAuthor {
    #[serde(default)]
    name: String,
    #[serde(default)]
    user: Option<GithubGraphqlActor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GithubGraphqlNodes<T> {
    total_count: i64,
    nodes: Vec<T>,
}

impl<T> Default for GithubGraphqlNodes<T> {
    fn default() -> Self {
        Self {
            total_count: 0,
            nodes: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GithubGraphqlComment {
    #[serde(default)]
    id: String,
    #[serde(default)]
    author: Option<GithubGraphqlActor>,
    #[serde(default, rename = "authorAssociation")]
    author_association: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    is_minimized: bool,
    #[serde(default)]
    path: String,
    #[serde(default)]
    line: Option<i64>,
    #[serde(default)]
    original_line: Option<i64>,
}

#[derive(Deserialize)]
struct GithubGraphqlReview {
    #[serde(default)]
    id: String,
    #[serde(default)]
    author: Option<GithubGraphqlActor>,
    #[serde(default, rename = "authorAssociation")]
    author_association: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    state: String,
    #[serde(default, rename = "submittedAt")]
    submitted_at: Option<String>,
    #[serde(default)]
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GithubGraphqlReviewThread {
    #[serde(default)]
    id: String,
    #[serde(default)]
    is_resolved: bool,
    #[serde(default)]
    path: String,
    #[serde(default, rename = "diffSide")]
    diff_side: Option<String>,
    #[serde(default)]
    comments: GithubGraphqlNodes<GithubGraphqlComment>,
}

#[derive(Deserialize)]
struct GithubGraphqlActor {
    #[serde(default)]
    login: String,
    /// `User`, `Bot`, `Mannequin`… when the query asks for it.
    #[serde(default, rename = "__typename")]
    typename: String,
}

fn github_actor_is_bot(actor: &Option<GithubGraphqlActor>) -> bool {
    actor.as_ref().is_some_and(|a| a.typename == "Bot")
}

fn parse_github_work_item_thread(json: &str, kind: &str) -> Result<GitHubWorkItemThread, String> {
    let envelope: GithubGraphqlEnvelope =
        serde_json::from_str(json).map_err(|error| error.to_string())?;
    let graphql_error = envelope
        .errors
        .iter()
        .map(|error| error.message.trim())
        .find(|message| !message.is_empty())
        .map(str::to_string);
    let Some(repository) = envelope.data.and_then(|data| data.repository) else {
        return Err(graphql_error.unwrap_or_else(|| "GitHub item not found".into()));
    };

    let mut comments = Vec::new();
    let mut commits = Vec::new();
    let mut truncated = false;
    let mut review_decision = String::new();
    let mut base_ref_name = String::new();
    let mut head_ref_name = String::new();

    if kind == "pr" {
        let Some(pull) = repository.pull_request else {
            return Err(graphql_error.unwrap_or_else(|| "GitHub pull request not found".into()));
        };
        review_decision = pull.review_decision.unwrap_or_default();
        base_ref_name = pull.base_ref_name;
        head_ref_name = pull.head_ref_name;
        truncated |= github_nodes_truncated(&pull.commits);
        commits.extend(pull.commits.nodes.into_iter().filter_map(|node| {
            let commit = node.commit;
            if commit.oid.trim().is_empty() || commit.committed_date.trim().is_empty() {
                return None;
            }
            let author = commit
                .author
                .map(|author| {
                    author
                        .user
                        .map(|user| user.login)
                        .filter(|login| !login.trim().is_empty())
                        .unwrap_or(author.name)
                })
                .unwrap_or_default();
            Some(GitHubWorkItemCommit {
                oid: commit.oid,
                message_headline: commit.message_headline,
                author,
                committed_date: commit.committed_date,
                url: commit.url,
            })
        }));
        truncated |= github_nodes_truncated(&pull.comments);
        comments.extend(
            pull.comments
                .nodes
                .into_iter()
                .filter_map(github_issue_comment),
        );
        truncated |= github_nodes_truncated(&pull.reviews);
        comments.extend(
            pull.reviews
                .nodes
                .into_iter()
                .filter_map(github_review_comment),
        );
        truncated |= github_nodes_truncated(&pull.review_threads);
        comments.extend(
            pull.review_threads
                .nodes
                .into_iter()
                .filter_map(github_review_thread),
        );
    } else {
        let Some(issue) = repository.issue else {
            return Err(graphql_error.unwrap_or_else(|| "GitHub issue not found".into()));
        };
        truncated |= github_nodes_truncated(&issue.comments);
        comments.extend(
            issue
                .comments
                .nodes
                .into_iter()
                .filter_map(github_issue_comment),
        );
    }

    comments.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(GitHubWorkItemThread {
        comments,
        commits,
        truncated,
        review_decision,
        base_ref_name,
        head_ref_name,
    })
}

fn github_nodes_truncated<T>(nodes: &GithubGraphqlNodes<T>) -> bool {
    (nodes.nodes.len() as i64) < nodes.total_count
}

fn github_actor_login(author: Option<GithubGraphqlActor>) -> String {
    author
        .map(|author| author.login)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn github_comment_id(kind: &str, id: &str, author: &str, created_at: &str) -> String {
    let id = id.trim();
    if !id.is_empty() {
        return id.to_string();
    }
    format!("{kind}:{author}:{created_at}")
}

fn github_issue_comment(comment: GithubGraphqlComment) -> Option<GitHubWorkItemComment> {
    github_mapped_comment(comment, "comment", "", false)
}

fn github_mapped_comment(
    comment: GithubGraphqlComment,
    kind: &str,
    fallback_path: &str,
    resolved: bool,
) -> Option<GitHubWorkItemComment> {
    if comment.is_minimized {
        return None;
    }
    let author_bot = github_actor_is_bot(&comment.author);
    let author = github_actor_login(comment.author);
    let created_at = comment.created_at.trim().to_string();
    let path = if comment.path.trim().is_empty() {
        fallback_path.trim().to_string()
    } else {
        comment.path.trim().to_string()
    };
    Some(GitHubWorkItemComment {
        id: github_comment_id(kind, &comment.id, &author, &created_at),
        kind: kind.to_string(),
        author_association: comment.author_association.trim().to_uppercase(),
        author_avatar_url: github_avatar_url(&author),
        author,
        body: comment.body,
        created_at,
        url: comment.url,
        state: String::new(),
        path,
        line: comment.line.or(comment.original_line),
        side: String::new(),
        resolved,
        thread_id: String::new(),
        replies: Vec::new(),
        author_bot,
        resolvable: false,
    })
}

fn github_review_comment(review: GithubGraphqlReview) -> Option<GitHubWorkItemComment> {
    let state = review.state.trim().to_uppercase();
    if state.is_empty() || state == "PENDING" {
        return None;
    }
    let body = review.body.trim();
    if state == "COMMENTED" && body.is_empty() {
        return None;
    }
    let created_at = review
        .submitted_at
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if created_at.is_empty() {
        return None;
    }
    let author_bot = github_actor_is_bot(&review.author);
    let author = github_actor_login(review.author);
    Some(GitHubWorkItemComment {
        id: github_comment_id("review", &review.id, &author, &created_at),
        kind: "review".into(),
        author_association: review.author_association.trim().to_uppercase(),
        author_avatar_url: github_avatar_url(&author),
        author,
        body: review.body,
        created_at,
        url: review.url,
        state,
        path: String::new(),
        line: None,
        side: String::new(),
        resolved: false,
        thread_id: String::new(),
        replies: Vec::new(),
        author_bot,
        resolvable: false,
    })
}

fn github_review_thread(thread: GithubGraphqlReviewThread) -> Option<GitHubWorkItemComment> {
    let thread_id = thread.id.trim().to_string();
    let diff_side = thread.diff_side.unwrap_or_default().trim().to_uppercase();
    let mut mapped = thread.comments.nodes.into_iter().filter_map(|comment| {
        // Only a comment with a current line sits on the diff; an outdated
        // one keeps its original line for the discussion.
        let current = comment.line.is_some();
        github_mapped_comment(comment, "review_comment", &thread.path, thread.is_resolved).map(
            |mut mapped| {
                if current {
                    mapped.side = diff_side.clone();
                }
                mapped
            },
        )
    });
    let mut first = mapped.next()?;
    first.thread_id = thread_id.clone();
    first.resolvable = !thread_id.is_empty();
    first.replies = mapped
        .map(|mut reply| {
            reply.thread_id = thread_id.clone();
            reply
        })
        .collect();
    Some(first)
}

pub(crate) fn github_avatar_url(login: &str) -> String {
    let login = login.trim();
    if login.is_empty() {
        return String::new();
    }
    let mut encoded = String::with_capacity(login.len());
    for byte in login.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    format!("https://avatars.githubusercontent.com/{encoded}?s=64")
}

pub(crate) fn git_github_pr_diff_for(
    root: &Path,
    repo: &str,
    number: i64,
    full_context: bool,
) -> Result<GitHubPrDiff, String> {
    if number <= 0 {
        return Err("Invalid pull request number".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let number = number.to_string();
    let fields = if full_context {
        "files,additions,deletions,baseRefOid,headRefOid"
    } else {
        "files,additions,deletions"
    };
    let json = gh_run(
        root,
        &["pr", "view", &number, "--repo", &repo, "--json", fields],
        false,
    )?;
    let mut diff = parse_github_pr_diff_meta(&json)?;
    let (patch, truncated) = if full_context {
        let (base, head) = parse_github_pr_oids(&json)?;
        git_diff_full_context(root, &base, &head)?
    } else {
        github_pr_patch(&repo, &number, |args, allow_empty| {
            gh_run(root, args, allow_empty)
        })?
    };
    let (patch, cut) = cap_patch(patch, MAX_PR_DIFF_BYTES);
    diff.truncated = truncated || cut;
    diff.patch = patch;
    if diff.additions == 0 && diff.deletions == 0 {
        diff.additions = diff.files.iter().map(|file| file.additions).sum();
        diff.deletions = diff.files.iter().map(|file| file.deletions).sum();
    }
    Ok(diff)
}

fn parse_github_pr_oids(json: &str) -> Result<(String, String), String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        base_ref_oid: String,
        head_ref_oid: String,
    }
    let row: Row = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let base = row.base_ref_oid.trim();
    let head = row.head_ref_oid.trim();
    if base.is_empty() || head.is_empty() {
        return Err("Pull request is missing base or head commit".into());
    }
    Ok((base.to_string(), head.to_string()))
}

pub(crate) fn git_github_pr_checks_for(
    root: &Path,
    repo: &str,
    number: i64,
) -> Result<GitHubPrChecks, String> {
    let args = github_pr_checks_args(repo, number)?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let json = gh_checked(root, &refs)?;
    parse_github_pr_checks(&json)
}

fn github_pr_checks_args(repo: &str, number: i64) -> Result<Vec<String>, String> {
    if number <= 0 {
        return Err("GitHub pull request number must be positive".into());
    }
    let (owner, name) = split_github_repo(repo)?;
    let repo = format!("{owner}/{name}");
    let number = number.to_string();
    Ok(vec![
        "pr".into(),
        "view".into(),
        number,
        "--repo".into(),
        repo,
        "--json".into(),
        "headRefOid,statusCheckRollup".into(),
    ])
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GitHubStatusCheckRow {
    #[serde(default, rename = "__typename")]
    typename: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    context: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    workflow_name: String,
    #[serde(default)]
    details_url: Option<String>,
    #[serde(default)]
    target_url: Option<String>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    started_at: Option<String>,
    #[serde(default)]
    completed_at: Option<String>,
}

fn parse_github_pr_checks(json: &str) -> Result<GitHubPrChecks, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        #[serde(default)]
        head_ref_oid: String,
        #[serde(default)]
        status_check_rollup: Option<Vec<GitHubStatusCheckRow>>,
    }
    let row: Row = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let head_oid = row.head_ref_oid.trim().to_string();
    if head_oid.is_empty() {
        return Err("Pull request is missing head commit".into());
    }
    Ok(GitHubPrChecks {
        head_oid,
        checks: row
            .status_check_rollup
            .unwrap_or_default()
            .into_iter()
            .map(github_pr_check_from_row)
            .collect(),
    })
}

fn github_pr_check_from_row(row: GitHubStatusCheckRow) -> GitHubPrCheck {
    let is_status_context = if row.typename.is_empty() {
        !row.context.is_empty()
    } else {
        row.typename.eq_ignore_ascii_case("StatusContext")
    };
    if is_status_context {
        return GitHubPrCheck {
            name: row.context,
            workflow: String::new(),
            state: github_check_conclusion_state(&row.state),
            url: row.target_url.filter(|url| !url.trim().is_empty()),
            started_at: row.created_at,
            completed_at: None,
        };
    }
    GitHubPrCheck {
        name: row.name,
        workflow: row.workflow_name,
        state: github_check_state(&row.status, row.conclusion.as_deref().unwrap_or_default()),
        url: row.details_url.filter(|url| !url.trim().is_empty()),
        started_at: row.started_at,
        completed_at: row.completed_at,
    }
}

/// An unfinished CheckRun reports its execution state instead of a stale
/// conclusion. Only a completed or entirely missing status trusts the
/// conclusion; any other nonempty status stays unknown.
pub(super) fn github_check_state(status: &str, conclusion: &str) -> String {
    match status.trim().to_ascii_uppercase().as_str() {
        "QUEUED" | "IN_PROGRESS" | "PENDING" | "WAITING" | "REQUESTED" => {
            return "pending".into();
        }
        "COMPLETED" | "" => return github_check_conclusion_state(conclusion),
        _ => {}
    }
    "unknown".into()
}

fn github_check_conclusion_state(value: &str) -> String {
    match value.trim().to_ascii_uppercase().as_str() {
        "SUCCESS" => "pass".into(),
        "FAILURE" | "ERROR" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => "fail".into(),
        "QUEUED" | "IN_PROGRESS" | "PENDING" | "WAITING" | "REQUESTED" => "pending".into(),
        "NEUTRAL" | "SKIPPED" => "skipping".into(),
        "CANCELLED" => "cancel".into(),
        _ => "unknown".into(),
    }
}

fn parse_github_pr_diff_meta(json: &str) -> Result<GitHubPrDiff, String> {
    #[derive(Deserialize)]
    struct FileRow {
        path: String,
        #[serde(default)]
        additions: i64,
        #[serde(default)]
        deletions: i64,
    }
    #[derive(Deserialize)]
    struct Row {
        #[serde(default)]
        additions: i64,
        #[serde(default)]
        deletions: i64,
        #[serde(default)]
        files: Vec<FileRow>,
    }
    let row: Row = serde_json::from_str(json).map_err(|error| error.to_string())?;
    Ok(GitHubPrDiff {
        additions: row.additions,
        deletions: row.deletions,
        files: row
            .files
            .into_iter()
            .map(|file| GitHubPrFile {
                path: file.path,
                additions: file.additions,
                deletions: file.deletions,
            })
            .collect(),
        patch: String::new(),
        truncated: false,
    })
}

fn parse_github_work_items(
    json: &str,
    kind: &str,
    repo: &str,
) -> Result<Vec<GitHubWorkItem>, String> {
    #[derive(Deserialize)]
    struct RowLabel {
        name: String,
        #[serde(default)]
        color: String,
    }
    #[derive(Deserialize)]
    struct RowAssignee {
        login: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        number: i64,
        title: String,
        url: String,
        state: String,
        #[serde(default)]
        state_reason: String,
        #[serde(default)]
        created_at: String,
        #[serde(default)]
        updated_at: String,
        #[serde(default)]
        labels: Vec<RowLabel>,
        #[serde(default)]
        assignees: Vec<RowAssignee>,
        #[serde(default)]
        is_draft: bool,
        #[serde(default)]
        author: Option<RowAssignee>,
        #[serde(default)]
        additions: i64,
        #[serde(default)]
        deletions: i64,
        #[serde(default)]
        review_decision: Option<String>,
        #[serde(default)]
        review_requests: Vec<RowReviewer>,
        #[serde(default)]
        latest_reviews: Vec<RowReview>,
        #[serde(default)]
        status_check_rollup: Option<Vec<GitHubStatusCheckRow>>,
        /// Search rows name their repository.
        #[serde(default)]
        repository: Option<RowRepository>,
    }
    /// A user has a login; a team has a name.
    #[derive(Deserialize)]
    struct RowReviewer {
        #[serde(default)]
        login: String,
        #[serde(default)]
        name: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RowReview {
        #[serde(default)]
        author: Option<RowAssignee>,
        #[serde(default)]
        state: String,
        #[serde(default)]
        submitted_at: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RowRepository {
        #[serde(default)]
        name_with_owner: String,
    }
    let rows: Vec<Row> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    Ok(rows
        .into_iter()
        .map(|row| GitHubWorkItem {
            review_decision: row
                .review_decision
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase(),
            reviews: latest_reviews(row.latest_reviews.into_iter().map(|review| {
                (
                    review.author.map(|a| a.login).unwrap_or_default(),
                    review.state,
                    review.submitted_at.unwrap_or_default(),
                )
            })),
            requested_reviewers: row
                .review_requests
                .into_iter()
                .map(|r| {
                    if r.login.trim().is_empty() {
                        r.name
                    } else {
                        r.login
                    }
                })
                .map(|r| r.trim().to_string())
                .filter(|r| !r.is_empty())
                .collect(),
            viewer: String::new(),
            check_summary: CheckSummary::tally(
                row.status_check_rollup
                    .iter()
                    .flatten()
                    .map(github_rollup_outcome),
            ),
            additions: row.additions,
            deletions: row.deletions,
            kind: kind.to_string(),
            number: row.number,
            title: row.title,
            url: row.url,
            state: row.state.to_lowercase(),
            state_reason: row.state_reason.to_lowercase(),
            created_at: row.created_at,
            updated_at: row.updated_at,
            labels: row
                .labels
                .into_iter()
                .map(|label| GitHubLabel {
                    name: label.name,
                    color: label.color,
                })
                .collect(),
            assignees: row
                .assignees
                .into_iter()
                .map(|assignee| GitHubAssignee {
                    avatar_url: github_avatar_url(&assignee.login),
                    login: assignee.login,
                })
                .collect(),
            draft: row.is_draft,
            repo: row
                .repository
                .map(|r| r.name_with_owner)
                .filter(|r| !r.trim().is_empty())
                .unwrap_or_else(|| repo.to_string()),
            author: row.author.map(|author| author.login).unwrap_or_default(),
        })
        .collect())
}

fn parse_github_work_item(json: &str, kind: &str, repo: &str) -> Result<GitHubWorkItem, String> {
    let wrapped = format!("[{json}]");
    parse_github_work_items(&wrapped, kind, repo)?
        .into_iter()
        .next()
        .ok_or_else(|| "GitHub did not return a work item".into())
}

fn gh_checked(root: &Path, args: &[&str]) -> Result<String, String> {
    super::run_gh(root, args, false)
}
fn gh_run(root: &Path, args: &[&str], allow_empty: bool) -> Result<String, String> {
    super::run_gh(root, args, allow_empty)
}
fn git_diff_full_context(root: &Path, base: &str, head: &str) -> Result<(String, bool), String> {
    let output = super::run_git(
        root,
        &[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-U999999",
            &format!("{base}...{head}"),
        ],
    )?;
    Ok((output, false))
}

/// A pull request's patch, and whether files are missing from it. GitHub
/// refuses the whole diff past 20,000 lines; then it is put together file by
/// file from the pull request's files, where only a file whose own patch is
/// too big goes without.
pub(crate) fn github_pr_patch(
    repo: &str,
    number: &str,
    mut gh: impl FnMut(&[&str], bool) -> Result<String, String>,
) -> Result<(String, bool), String> {
    match gh(&["pr", "diff", number, "--repo", repo], true) {
        Ok(patch) => Ok((patch, false)),
        Err(error) if diff_too_large(&error) => {
            let path = format!("repos/{repo}/pulls/{number}/files?per_page=100");
            let lines = gh(
                &[
                    "api",
                    "--paginate",
                    &path,
                    "--jq",
                    ".[] | {filename, previous_filename, status, patch}",
                ],
                true,
            )?;
            patch_from_files(&lines)
        }
        Err(error) => Err(error),
    }
}

/// GitHub's answer when a pull request's diff is past what it will send.
fn diff_too_large(error: &str) -> bool {
    error.contains("too_large") || (error.contains("HTTP 406") && error.contains("exceeded"))
}

/// A unified patch from the files API, one JSON object per line. A file
/// GitHub sends no patch for (too big, or binary) is left out and counted as
/// missing.
fn patch_from_files(lines: &str) -> Result<(String, bool), String> {
    #[derive(Deserialize)]
    struct File {
        filename: String,
        #[serde(default)]
        previous_filename: Option<String>,
        #[serde(default)]
        status: String,
        #[serde(default)]
        patch: Option<String>,
    }
    let mut out = String::new();
    let mut missing = false;
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        let file: File = serde_json::from_str(line).map_err(|error| error.to_string())?;
        let Some(patch) = file.patch.filter(|p| !p.is_empty()) else {
            missing = true;
            continue;
        };
        let old = file.previous_filename.as_deref().unwrap_or(&file.filename);
        let new = &file.filename;
        out.push_str(&format!("diff --git a/{old} b/{new}\n"));
        match file.status.as_str() {
            "added" => out.push_str(&format!(
                "new file mode 100644\n--- /dev/null\n+++ b/{new}\n"
            )),
            "removed" => out.push_str(&format!(
                "deleted file mode 100644\n--- a/{old}\n+++ /dev/null\n"
            )),
            _ => out.push_str(&format!("--- a/{old}\n+++ b/{new}\n")),
        }
        out.push_str(&patch);
        if !patch.ends_with('\n') {
            out.push('\n');
        }
    }
    Ok((out, missing))
}

/// `patch` within `max` bytes, cut between files so every file it keeps is
/// whole, and whether any were cut.
fn cap_patch(patch: String, max: usize) -> (String, bool) {
    if patch.len() <= max {
        return (patch, false);
    }
    let mut end = 0;
    let mut at = 0;
    while let Some(next) = patch[at..].find("diff --git ").map(|i| at + i) {
        if next > max {
            break;
        }
        // A file starts at the top or right after a newline.
        if next == 0 || patch.as_bytes()[next - 1] == b'\n' {
            end = next;
        }
        at = next + 1;
    }
    (patch[..end].to_owned(), true)
}

/// `user`'s permission on `repo`: `admin`, `maintain`, `write`, `triage`,
/// `read` or `none`. Only a login GitHub could have issued is asked about.
pub(crate) fn git_github_permission_for(
    root: &Path,
    repo: &str,
    user: &str,
) -> Result<String, String> {
    let (owner, name) = split_github_repo(repo)?;
    let user = user.trim();
    if user.is_empty()
        || user.len() > 39
        || !user.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(format!(
            "{user:?} is not a GitHub account that can be looked up"
        ));
    }
    let path = format!("repos/{owner}/{name}/collaborators/{user}/permission");
    // `role_name` tells maintain and triage apart; `permission` folds them.
    let permission = gh_checked(root, &["api", &path, "--jq", ".role_name // .permission"])?;
    Ok(permission.trim().to_lowercase())
}

/// The login of the account `gh` is signed in with.
pub(crate) fn git_github_login_for(root: &Path) -> Result<String, String> {
    let login = gh_checked(root, &["api", "user", "--jq", ".login"])?;
    let login = login.trim();
    if login.is_empty() {
        return Err("GitHub did not say which account is signed in".into());
    }
    Ok(login.to_string())
}

/// A pull request with what automations need beyond the Inbox list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubPrState {
    pub item: GitHubWorkItem,
    pub head_oid: String,
    pub checks: Vec<GitHubPrCheck>,
    pub merged_at: String,
    pub merged_by: String,
}

/// Open pull requests with their head commit and checks, or (`state`
/// `merged`) merged ones with who merged them and when. `search` narrows
/// the list the way GitHub's search box does.
pub(crate) fn git_github_pr_states_for(
    root: &Path,
    repo: &str,
    state: &str,
    search: &str,
    limit: u32,
) -> Result<Vec<GitHubPrState>, String> {
    let (owner, name) = split_github_repo(repo)?;
    let args = github_pr_states_args(repo, state, search, limit)?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    parse_github_pr_states(&gh_checked(root, &refs)?, &format!("{owner}/{name}"))
}

fn github_pr_states_args(
    repo: &str,
    state: &str,
    search: &str,
    limit: u32,
) -> Result<Vec<String>, String> {
    let (owner, name) = split_github_repo(repo)?;
    let merged = state.trim().eq_ignore_ascii_case("merged");
    let fields = if merged {
        "number,title,url,state,createdAt,updatedAt,isDraft,mergedAt,mergedBy"
    } else {
        "number,title,url,state,createdAt,updatedAt,isDraft,headRefOid,statusCheckRollup"
    };
    let mut args: Vec<String> = [
        "pr",
        "list",
        "--state",
        if merged { "merged" } else { "open" },
        "--limit",
        &limit.clamp(1, 100).to_string(),
        "--repo",
        &format!("{owner}/{name}"),
        "--json",
        fields,
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    if !search.trim().is_empty() {
        args.push("--search".into());
        args.push(search.trim().into());
    }
    Ok(args)
}

fn parse_github_pr_states(json: &str, repo: &str) -> Result<Vec<GitHubPrState>, String> {
    #[derive(Deserialize)]
    struct Login {
        #[serde(default)]
        login: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        number: i64,
        #[serde(default)]
        title: String,
        #[serde(default)]
        url: String,
        #[serde(default)]
        state: String,
        #[serde(default)]
        created_at: String,
        #[serde(default)]
        updated_at: String,
        #[serde(default)]
        is_draft: bool,
        #[serde(default)]
        head_ref_oid: String,
        #[serde(default)]
        status_check_rollup: Option<Vec<GitHubStatusCheckRow>>,
        #[serde(default)]
        merged_at: Option<String>,
        #[serde(default)]
        merged_by: Option<Login>,
    }
    let rows: Vec<Row> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    Ok(rows
        .into_iter()
        .filter(|row| row.number > 0)
        .map(|row| GitHubPrState {
            item: GitHubWorkItem {
                kind: "pr".into(),
                number: row.number,
                title: row.title,
                url: row.url,
                state: row.state.to_lowercase(),
                state_reason: String::new(),
                created_at: row.created_at,
                updated_at: row.updated_at,
                labels: Vec::new(),
                assignees: Vec::new(),
                draft: row.is_draft,
                repo: repo.to_string(),
                ..Default::default()
            },
            head_oid: row.head_ref_oid.trim().to_string(),
            checks: row
                .status_check_rollup
                .unwrap_or_default()
                .into_iter()
                .map(github_pr_check_from_row)
                .collect(),
            merged_at: row.merged_at.unwrap_or_default().trim().to_string(),
            merged_by: row
                .merged_by
                .map(|by| by.login.trim().to_string())
                .unwrap_or_default(),
        })
        .collect())
}

#[cfg(test)]
mod automation_event_tests {
    use super::*;

    /// A thread on the current diff carries its side; an outdated one keeps
    /// its original line for the discussion but no side, so it isn't drawn on
    /// a line it no longer matches.
    #[test]
    fn review_threads_carry_their_diff_side_only_while_current() {
        let json = r#"{"data":{"repository":{"pullRequest":{
            "reviewDecision":"","baseRefName":"main","headRefName":"f",
            "commits":{"totalCount":0,"nodes":[]},
            "comments":{"totalCount":0,"nodes":[]},
            "reviews":{"totalCount":0,"nodes":[]},
            "reviewThreads":{"totalCount":2,"nodes":[
              {"id":"T1","isResolved":false,"path":"CHANGELOG.md","diffSide":"RIGHT","comments":{"totalCount":2,"nodes":[
                {"id":"C1","author":{"login":"cubic"},"body":"Missing index","createdAt":"2026-11-27T01:00:00Z","line":12,"originalLine":12},
                {"id":"C2","author":{"login":"me"},"body":"Fixed","createdAt":"2026-11-27T02:00:00Z","line":12,"originalLine":12}]}},
              {"id":"T2","isResolved":true,"path":"src/old.rs","diffSide":"LEFT","comments":{"totalCount":1,"nodes":[
                {"id":"C3","author":{"login":"mira"},"body":"Outdated","createdAt":"2026-11-26T01:00:00Z","line":null,"originalLine":7}]}}
            ]}
        }}}}"#;
        let thread = parse_github_work_item_thread(json, "pr").unwrap();
        let current = thread.comments.iter().find(|c| c.id == "C1").unwrap();
        assert_eq!((current.side.as_str(), current.line), ("RIGHT", Some(12)));
        assert_eq!(current.replies.len(), 1);
        assert_eq!(current.replies[0].side, "RIGHT");
        let outdated = thread.comments.iter().find(|c| c.id == "C3").unwrap();
        assert_eq!((outdated.side.as_str(), outdated.line), ("", Some(7)));
        assert!(outdated.resolved);
    }

    #[test]
    fn open_pull_requests_carry_their_head_commit_and_checks() {
        // The shape `gh pr list --json ...,headRefOid,statusCheckRollup` prints.
        let json = r#"[{"number":12,"title":"Add login","url":"https://github.com/acme/app/pull/12",
            "state":"OPEN","createdAt":"2026-11-10T09:00:00Z","updatedAt":"2026-11-11T09:00:00Z",
            "isDraft":false,"headRefOid":"abc1234def5678",
            "statusCheckRollup":[
              {"__typename":"CheckRun","name":"test","workflowName":"CI","status":"COMPLETED",
               "conclusion":"FAILURE","detailsUrl":"https://github.com/acme/app/actions/runs/1/job/2",
               "startedAt":"2026-11-11T09:01:00Z","completedAt":"2026-11-11T09:05:00Z"},
              {"__typename":"CheckRun","name":"lint","workflowName":"CI","status":"IN_PROGRESS","conclusion":""},
              {"__typename":"StatusContext","context":"deploy/preview","state":"ERROR",
               "targetUrl":"https://deploy.example/1","createdAt":"2026-11-11T09:02:00Z"}]}]"#;
        let states = parse_github_pr_states(json, "acme/app").unwrap();
        assert_eq!(states.len(), 1);
        let pr = &states[0];
        assert_eq!(pr.item.number, 12);
        assert_eq!(pr.item.state, "open");
        assert_eq!(pr.item.repo, "acme/app");
        assert_eq!(pr.head_oid, "abc1234def5678");
        let checks: Vec<_> = pr
            .checks
            .iter()
            .map(|check| (check.name.as_str(), check.state.as_str()))
            .collect();
        assert_eq!(
            checks,
            [
                ("test", "fail"),
                ("lint", "pending"),
                ("deploy/preview", "fail")
            ]
        );
        assert_eq!(
            pr.checks[0].completed_at.as_deref(),
            Some("2026-11-11T09:05:00Z")
        );
        assert_eq!(pr.merged_at, "");
    }

    #[test]
    fn merged_pull_requests_say_who_merged_them_and_when() {
        // The shape `gh pr list --state merged --json ...,mergedAt,mergedBy` prints.
        let json = r#"[{"number":9,"title":"Fix","url":"https://github.com/acme/app/pull/9",
            "state":"MERGED","createdAt":"2026-11-09T09:00:00Z","updatedAt":"2026-11-11T14:38:22Z",
            "isDraft":false,"mergedAt":"2026-11-11T14:38:22Z",
            "mergedBy":{"id":"U_1","is_bot":false,"login":"octocat","name":"Octo Cat"}},
            {"number":0,"title":"broken"}]"#;
        let states = parse_github_pr_states(json, "acme/app").unwrap();
        assert_eq!(states.len(), 1, "a row without a number is dropped");
        assert_eq!(states[0].merged_at, "2026-11-11T14:38:22Z");
        assert_eq!(states[0].merged_by, "octocat");
        assert_eq!(states[0].item.state, "merged");
        assert!(states[0].checks.is_empty() && states[0].head_oid.is_empty());
    }

    #[test]
    fn a_comments_author_association_comes_through_upper_cased() {
        let comment: GithubGraphqlComment = serde_json::from_str(
            r#"{"id":"IC_1","author":{"login":"alice"},"authorAssociation":"collaborator",
                "body":"Hi","createdAt":"2026-11-11T10:00:00Z","url":"u","isMinimized":false}"#,
        )
        .unwrap();
        assert_eq!(
            github_issue_comment(comment).unwrap().author_association,
            "COLLABORATOR"
        );
        let review: GithubGraphqlReview = serde_json::from_str(
            r#"{"id":"R_1","author":{"login":"bob"},"authorAssociation":"NONE","body":"",
                "state":"APPROVED","submittedAt":"2026-11-11T10:00:00Z","url":"u"}"#,
        )
        .unwrap();
        assert_eq!(
            github_review_comment(review).unwrap().author_association,
            "NONE"
        );
        // Every query that lists comments asks for it.
        for query in [GITHUB_PR_THREAD_QUERY, GITHUB_ISSUE_THREAD_QUERY] {
            assert_eq!(
                query.matches("author { login __typename }").count(),
                query.matches("authorAssociation").count()
            );
        }
    }

    #[test]
    fn only_a_real_github_login_is_looked_up_for_its_permission() {
        let root = std::env::temp_dir();
        for login in ["", "cubic-dev-ai[bot]", "../admin", "a b", &"x".repeat(40)] {
            let error = git_github_permission_for(&root, "acme/app", login).unwrap_err();
            assert!(error.contains("not a GitHub account"), "{login:?}: {error}");
        }
        assert!(git_github_permission_for(&root, "not a repo", "alice").is_err());
    }

    #[test]
    fn list_rows_carry_their_author_and_details_their_requested_reviewers() {
        let rows = parse_github_work_items(
            r#"[{"number":1,"title":"A","url":"u","state":"OPEN","author":{"login":"vasanth"}},
                {"number":2,"title":"B","url":"u","state":"OPEN"}]"#,
            "pr",
            "acme/app",
        )
        .unwrap();
        assert_eq!(rows[0].author, "vasanth");
        // Older or ghost rows have none, and the Inbox falls back.
        assert_eq!(rows[1].author, "");

        let details = parse_github_work_item_details(
            r#"{"body":"","author":{"login":"vasanth"},"reviewDecision":"REVIEW_REQUIRED",
                "reviewRequests":[{"__typename":"User","login":"cubic"},
                                  {"__typename":"Team","name":"Core","slug":"core"},
                                  {"__typename":"User","login":""}]}"#,
        )
        .unwrap();
        // A user by login, a team by name; an empty entry is dropped.
        assert_eq!(details.review_requests, ["cubic", "Core"]);
        assert_eq!(details.review_decision, "REVIEW_REQUIRED");
        let issue = parse_github_work_item_details(r#"{"body":"x","author":null}"#).unwrap();
        assert!(issue.review_requests.is_empty());
    }

    fn rollup(json: &str) -> CheckSummary {
        let rows: Vec<GitHubStatusCheckRow> = serde_json::from_str(json).unwrap();
        CheckSummary::tally(rows.iter().map(github_rollup_outcome))
    }

    #[test]
    fn a_rollup_counts_check_runs_and_status_contexts_together() {
        let summary = rollup(
            r#"[{"__typename":"CheckRun","name":"lint","status":"COMPLETED","conclusion":"SUCCESS"},
                {"__typename":"CheckRun","name":"Windows tests","status":"COMPLETED","conclusion":"FAILURE"},
                {"__typename":"CheckRun","name":"macOS","status":"COMPLETED","conclusion":"CANCELLED"},
                {"__typename":"CheckRun","name":"docs","status":"COMPLETED","conclusion":"SKIPPED"},
                {"__typename":"CheckRun","name":"e2e","status":"IN_PROGRESS","conclusion":""},
                {"__typename":"CheckRun","name":"queued","status":"QUEUED"},
                {"__typename":"CheckRun","name":"old","status":"COMPLETED","conclusion":"STALE"},
                {"__typename":"StatusContext","context":"cubic","state":"SUCCESS"},
                {"__typename":"StatusContext","context":"ci/legacy","state":"ERROR"},
                {"__typename":"StatusContext","context":"deploy","state":"EXPECTED"},
                {"context":"no-typename","state":"PENDING"}]"#,
        );
        assert_eq!(
            (
                summary.total,
                summary.passed,
                summary.failed,
                summary.pending
            ),
            (10, 3, 3, 4)
        );
        assert_eq!(
            summary.failed_names,
            ["Windows tests", "macOS", "ci/legacy"]
        );
    }

    #[test]
    fn no_checks_and_all_skipped_rollups() {
        assert!(rollup("[]").is_empty());
        let skipped = rollup(
            r#"[{"__typename":"CheckRun","name":"a","status":"COMPLETED","conclusion":"SKIPPED"},
                {"__typename":"CheckRun","name":"b","status":"COMPLETED","conclusion":"NEUTRAL"}]"#,
        );
        assert_eq!((skipped.total, skipped.passed, skipped.failed), (2, 2, 0));
        // A list row without the rollup (an older remote host) has none.
        let rows = parse_github_work_items(
            r#"[{"number":1,"title":"A","url":"u","state":"OPEN","statusCheckRollup":null}]"#,
            "pr",
            "acme/app",
        )
        .unwrap();
        assert!(rows[0].check_summary.is_empty());
    }

    #[test]
    fn pull_request_rows_carry_size_reviews_and_requests() {
        let rows = parse_github_work_items(
            r#"[{"number":5,"title":"A","url":"u","state":"OPEN","additions":318,"deletions":204,
                 "reviewDecision":"CHANGES_REQUESTED",
                 "reviewRequests":[{"__typename":"User","login":"vasanth"},
                                   {"__typename":"Team","name":"Core","slug":"core"}],
                 "latestReviews":[
                   {"author":{"login":"mira"},"state":"CHANGES_REQUESTED","submittedAt":"2026-11-02T00:00:00Z"},
                   {"author":{"login":"cubic"},"state":"APPROVED","submittedAt":"2026-11-01T00:00:00Z"},
                   {"author":{"login":"old"},"state":"DISMISSED","submittedAt":"2026-11-01T00:00:00Z"},
                   {"author":null,"state":"APPROVED"}],
                 "statusCheckRollup":[{"__typename":"CheckRun","name":"Windows tests","status":"COMPLETED","conclusion":"FAILURE"}]}]"#,
            "pr",
            "acme/app",
        )
        .unwrap();
        let row = &rows[0];
        assert_eq!((row.additions, row.deletions), (318, 204));
        assert_eq!(row.review_decision, "changes_requested");
        assert_eq!(row.requested_reviewers, ["vasanth", "Core"]);
        let reviews: Vec<(&str, &str)> = row
            .reviews
            .iter()
            .map(|r| (r.login.as_str(), r.state.as_str()))
            .collect();
        assert_eq!(
            reviews,
            [
                ("cubic", "approved"),
                ("old", "dismissed"),
                ("mira", "changes_requested")
            ]
        );
        assert_eq!(row.check_summary.failed_names, ["Windows tests"]);
        assert_eq!(row.repo, "acme/app");
        assert!(GITHUB_PR_LIST_FIELDS.ends_with("reviewDecision,reviewRequests,latestReviews"));
        // Every check of every row timed the list out on large repositories.
        assert!(!GITHUB_PR_LIST_FIELDS.contains("statusCheckRollup"));
    }

    #[test]
    fn search_rows_name_their_own_repository() {
        let rows = parse_github_work_items(
            r#"[{"number":9,"title":"A","url":"u","state":"OPEN","repository":{"name":"web","nameWithOwner":"else/web"}},
                {"number":10,"title":"B","url":"u","state":"OPEN"}]"#,
            "pr",
            "",
        )
        .unwrap();
        assert_eq!(rows[0].repo, "else/web");
        assert_eq!(
            rows[1].repo, "",
            "dropped by the search, which needs a repo"
        );
    }

    #[test]
    fn reviews_ask_gh_for_the_verdict_and_need_a_body_to_object() {
        assert_eq!(
            github_review_args("acme/app", 5, Verdict::Approve, None).unwrap(),
            ["pr", "review", "5", "--repo", "acme/app", "--approve"]
        );
        assert_eq!(
            github_review_args("acme/app", 5, Verdict::RequestChanges, Some("/tmp/b.md")).unwrap()
                [5..],
            ["--request-changes", "--body-file", "/tmp/b.md"]
        );
        assert_eq!(
            github_review_args("acme/app", 5, Verdict::Comment, Some("/tmp/b.md")).unwrap()[5],
            "--comment"
        );
        assert!(github_review_args("acme/app", 0, Verdict::Approve, None).is_err());
        assert!(github_review_args("not a repo", 5, Verdict::Approve, None).is_err());
        let root = std::env::temp_dir();
        for verdict in [Verdict::RequestChanges, Verdict::Comment] {
            let error =
                git_github_pr_review_for(&root, "acme/app", 5, verdict, "  ", &[]).unwrap_err();
            assert!(error.contains("needs a message"), "{error}");
        }
    }

    #[test]
    fn repo_hits_read_search_and_view_shapes() {
        let hits = parse_github_repo_hits(
            r#"[{"fullName":"acme/app","description":"The app"},
                {"nameWithOwner":"acme/lib","description":null},
                {"fullName":"broken"}]"#,
        )
        .unwrap();
        assert_eq!(
            hits,
            [
                ("acme/app".to_string(), "The app".to_string()),
                ("acme/lib".to_string(), String::new())
            ]
        );
    }

    #[test]
    fn the_lists_ask_gh_for_only_what_each_event_needs() {
        assert_eq!(
            github_pr_states_args("acme/app", "open", "review-requested:@me", 500).unwrap(),
            [
                "pr",
                "list",
                "--state",
                "open",
                "--limit",
                "100",
                "--repo",
                "acme/app",
                "--json",
                "number,title,url,state,createdAt,updatedAt,isDraft,headRefOid,statusCheckRollup",
                "--search",
                "review-requested:@me"
            ]
        );
        let merged = github_pr_states_args("acme/app", "merged", " ", 20).unwrap();
        assert_eq!(&merged[2..6], ["--state", "merged", "--limit", "20"]);
        assert!(merged[9].ends_with("mergedAt,mergedBy"));
        assert_eq!(merged.len(), 10, "a blank search is left out");
        assert!(github_pr_states_args("not a repo", "open", "", 20).is_err());
    }
}

#[cfg(test)]
mod reply_tests {
    use super::*;

    #[test]
    fn bots_are_flagged_and_only_review_threads_can_be_resolved() {
        let json = r#"{"data":{"repository":{"pullRequest":{
            "reviewDecision":"","baseRefName":"main","headRefName":"x",
            "commits":{"totalCount":0,"nodes":[]},
            "comments":{"totalCount":2,"nodes":[
              {"id":"IC_1","author":{"login":"github-actions","__typename":"Bot"},"body":"Preview pushed","createdAt":"2026-11-20T10:00:00Z","url":"u1"},
              {"id":"IC_2","author":{"login":"lee","__typename":"User"},"body":"Looks good","createdAt":"2026-11-20T11:00:00Z","url":"u2"}
            ]},
            "reviews":{"totalCount":0,"nodes":[]},
            "reviewThreads":{"totalCount":1,"nodes":[
              {"id":"PRRT_kwDO1","isResolved":false,"path":"src/a.rs","diffSide":"RIGHT","comments":{"totalCount":2,"nodes":[
                {"id":"PRRC_1","author":{"login":"marko","__typename":"User"},"body":"Index this?","createdAt":"2026-11-20T12:00:00Z","url":"u3","line":4},
                {"id":"PRRC_2","author":{"login":"dana","__typename":"User"},"body":"Done","createdAt":"2026-11-20T13:00:00Z","url":"u4","line":4}
              ]}}
            ]}
        }}}}"#;
        let thread = parse_github_work_item_thread(json, "pr").unwrap();
        let by_author = |login: &str| {
            thread
                .comments
                .iter()
                .find(|c| c.author == login)
                .unwrap_or_else(|| panic!("{login} missing: {:?}", thread.comments))
        };
        assert!(by_author("github-actions").author_bot);
        assert!(!by_author("lee").author_bot);
        // A general comment has no thread on GitHub: a reply quotes it.
        assert!(by_author("lee").thread_id.is_empty());
        assert!(!by_author("lee").resolvable);
        let review = by_author("marko");
        assert_eq!(review.thread_id, "PRRT_kwDO1");
        assert!(review.resolvable);
        assert_eq!(review.replies.len(), 1);
        assert!(
            !review.replies[0].resolvable,
            "the thread resolves, not each reply"
        );
    }

    #[test]
    fn the_thread_queries_ask_who_wrote_each_comment() {
        for query in [GITHUB_ISSUE_THREAD_QUERY, GITHUB_PR_THREAD_QUERY] {
            assert!(!query.contains("author { login }\n"), "{query}");
            assert!(query.contains("author { login __typename }"));
        }
    }

    #[test]
    fn resolving_and_reopening_send_their_own_mutation_for_a_real_thread_only() {
        let resolve = github_resolve_args("PRRT_kwDO1", true).unwrap();
        assert!(resolve[3].contains("resolveReviewThread(") && !resolve[3].contains("unresolve"));
        assert_eq!(resolve[5], "threadId=PRRT_kwDO1");
        let reopen = github_resolve_args("PRRT_kwDO1", false).unwrap();
        assert!(reopen[3].contains("unresolveReviewThread("));
        assert!(github_resolve_args("", true).is_err());
        assert!(github_resolve_args("x; rm -rf /", true).is_err());
    }
}

#[cfg(test)]
mod large_diff_tests {
    use super::{cap_patch, github_pr_patch, patch_from_files};

    const TOO_LARGE: &str = "could not find pull request diff: HTTP 406: Sorry, the diff exceeded the maximum number of lines (20000) (https://api.github.com/repos/acme/app/pulls/32)\nPullRequest.diff too_large";

    fn files() -> String {
        [
            r#"{"filename":"src/lib.rs","previous_filename":null,"status":"modified","patch":"@@ -1,2 +1,2 @@\n fn a() {}\n-let x = 1;\n+let x = 2;"}"#,
            r#"{"filename":"src/new.rs","status":"added","patch":"@@ -0,0 +1 @@\n+fn new() {}"}"#,
            r#"{"filename":"src/gone.rs","status":"removed","patch":"@@ -1 +0,0 @@\n-fn gone() {}"}"#,
            r#"{"filename":"src/moved.rs","previous_filename":"src/old.rs","status":"renamed","patch":"@@ -1 +1 @@\n-a\n+b"}"#,
            r#"{"filename":"Cargo.lock","status":"modified"}"#,
            r#"{"filename":"logo.png","status":"added","patch":null}"#,
        ]
        .join("\n")
    }

    #[test]
    fn a_diff_github_calls_too_large_loads_file_by_file() {
        let mut asked = vec![];
        let (patch, missing) = github_pr_patch("acme/app", "32", |args, _| {
            asked.push(args.join(" "));
            match args {
                ["pr", "diff", ..] => Err(TOO_LARGE.into()),
                ["api", "--paginate", path, ..] => {
                    assert_eq!(*path, "repos/acme/app/pulls/32/files?per_page=100");
                    Ok(files())
                }
                other => panic!("unexpected gh {other:?}"),
            }
        })
        .unwrap();
        assert_eq!(asked.len(), 2, "the whole diff, then its files: {asked:?}");
        assert!(
            missing,
            "the lock file and the picture came without a patch"
        );
        assert!(patch.contains("diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,2 +1,2 @@\n fn a() {}\n-let x = 1;\n+let x = 2;\n"));
        assert!(patch.contains("--- /dev/null\n+++ b/src/new.rs\n"), "added");
        assert!(
            patch.contains("--- a/src/gone.rs\n+++ /dev/null\n"),
            "removed"
        );
        assert!(
            patch.contains(
                "diff --git a/src/old.rs b/src/moved.rs\n--- a/src/old.rs\n+++ b/src/moved.rs\n"
            ),
            "renamed"
        );
        assert!(!patch.contains("Cargo.lock") && !patch.contains("logo.png"));
        assert_eq!(patch.matches("diff --git ").count(), 4);
    }

    #[test]
    fn a_diff_github_sends_is_used_as_it_is() {
        let (patch, missing) = github_pr_patch("acme/app", "7", |args, _| match args {
            ["pr", "diff", "7", "--repo", "acme/app"] => Ok("diff --git a/x b/x\n+hi".into()),
            other => panic!("unexpected gh {other:?}"),
        })
        .unwrap();
        assert_eq!(
            (patch.as_str(), missing),
            ("diff --git a/x b/x\n+hi", false)
        );
    }

    #[test]
    fn any_other_failure_is_reported_not_papered_over() {
        let error = github_pr_patch("acme/app", "7", |args, _| match args {
            ["pr", "diff", ..] => Err("HTTP 404: Not Found".into()),
            other => panic!("the files aren't asked for: {other:?}"),
        })
        .unwrap_err();
        assert_eq!(error, "HTTP 404: Not Found");
    }

    #[test]
    fn a_patch_past_the_cap_keeps_whole_files_only() {
        let file = |name: &str, body: usize| {
            format!(
                "diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n@@ -1 +1 @@\n+{}\n",
                "x".repeat(body)
            )
        };
        let patch = [file("a", 100), file("b", 100), file("c", 100)].concat();
        let (kept, cut) = cap_patch(patch.clone(), patch.len());
        assert_eq!(
            (kept.len(), cut),
            (patch.len(), false),
            "at the cap: all of it"
        );

        let two = file("a", 100).len() + file("b", 100).len();
        let (kept, cut) = cap_patch(patch.clone(), two + 10);
        assert!(cut);
        assert_eq!(kept, [file("a", 100), file("b", 100)].concat());

        // A line inside a file that reads like a header doesn't split it.
        let tricky = format!(
            "{}{}",
            file("a", 10).replace("+xx", "+ diff --git a/z b/z"),
            file("b", 400)
        );
        let (kept, _) = cap_patch(tricky.clone(), 200);
        assert_eq!(kept.matches("\ndiff --git ").count() + 1, 1);
        assert!(kept.starts_with("diff --git a/a b/a"));

        let (kept, cut) = cap_patch(file("huge", 500), 100);
        assert_eq!(
            (kept.as_str(), cut),
            ("", true),
            "one file past the cap: none"
        );
    }

    #[test]
    fn a_file_without_a_patch_is_missing_not_empty() {
        let (patch, missing) =
            patch_from_files(r#"{"filename":"a.bin","status":"added","patch":""}"#).unwrap();
        assert_eq!((patch.as_str(), missing), ("", true));
        let (_, missing) = patch_from_files("").unwrap();
        assert!(!missing, "no files: nothing missing");
    }
}
