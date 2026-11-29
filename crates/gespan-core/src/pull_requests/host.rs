use super::HostFeatures;
use crate::inbox::{
    ci_repair::CheckDetails, Checks, Details, Diff, Filters, Item, LineComment, Status, Thread,
    Verdict,
};
use crate::review_draft::{DraftReview, Findings};
use crate::review_policy::ReviewTarget;
use crate::scm::Pr;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// An open pull request with its head commit's checks.
pub type OpenPullRequest = (Item, Checks);
/// A merged pull request, when it merged and who merged it.
pub type MergedPullRequest = (Item, String, String);

/// A pull request as a reviewer reads it: its text and its changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewContext {
    pub title: String,
    pub author: String,
    pub base: String,
    pub head: String,
    pub body: String,
    pub patch: String,
    /// The patch leaves something out.
    pub truncated: bool,
}

/// What a pull request card in a Pilot shows, as the host words it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PullRequestCard {
    pub title: String,
    pub state: String,
    pub url: String,
    pub is_draft: bool,
    pub additions: i64,
    pub deletions: i64,
}

/// One git host's pull requests and issues. Rows come back with their
/// `provider` set; a call a host can't make fails with a sentence the app can
/// show.
pub trait PullRequestHost {
    /// `github`, `gitlab` or `azuredevops`.
    fn provider(&self) -> &'static str;

    /// What the host can do from Gespan.
    fn features(&self) -> HostFeatures;

    /// Whether the host is set up and signed in.
    fn status(&self) -> Result<Status, String>;
    /// Saves `url` and `token` for the host after checking them.
    fn connect(&self, url: String, token: String) -> Result<Status, String>;
    /// The signed-in account's login, as seen from `project`.
    fn current_user(&self, project: &Path) -> Result<String, String>;
    /// What `author` may do in `item`'s repository: `admin`, `maintain`,
    /// `write`, `read` or `none`.
    fn permission(&self, item: &Item, author: &str) -> Result<String, String>;

    /// The repositories `project`'s checkout points at, its own first.
    fn repositories(&self, project: &Path) -> Result<Vec<String>, String>;
    /// Repositories the account can reach whose name matches `query`, with
    /// their descriptions.
    fn search_repos(&self, query: &str) -> Result<Vec<(String, String)>, String>;

    /// `kind` (`issue` or `pr`) rows of `repo`, as `project` sees them.
    fn work_items(
        &self,
        project: &Path,
        repo: &str,
        kind: &str,
        filters: &Filters,
        state: &str,
        limit: u32,
    ) -> Result<Vec<Item>, String>;
    /// `kind` rows assigned to you anywhere, or `None` when the host lists
    /// them per repository instead.
    fn assigned(&self, kind: &str, limit: u32) -> Option<Result<Vec<Item>, String>>;
    /// The open pull requests of a repository no project points at.
    fn repo_pull_requests(&self, repo: &str) -> Result<Vec<Item>, String>;
    /// Open pull requests anywhere that ask for your review.
    fn review_requests(&self) -> Result<Vec<Item>, String>;

    /// The body, branches and review state.
    fn details(&self, item: &Item) -> Result<Details, String>;
    /// Comments, reviews, review threads and commits.
    fn thread(&self, item: &Item) -> Result<Thread, String>;
    /// Posts `body`, as a reply to `reply_to` when it isn't empty, and
    /// returns the new comment's URL.
    fn comment(&self, item: &Item, body: String, reply_to: String) -> Result<String, String>;
    /// Marks a review thread resolved, or open again.
    fn resolve_thread(&self, item: &Item, thread_id: &str, resolved: bool) -> Result<(), String>;

    /// The pull request's files and patch; `full_context` asks for whole
    /// files where the host can.
    fn diff(&self, item: &Item, full_context: bool) -> Result<Diff, String>;
    /// The head commit's checks.
    fn checks(&self, item: &Item) -> Result<Checks, String> {
        let _ = item;
        Err("Checks are not available for this host".into())
    }
    /// Merges, closes, reopens or changes a pull request's draft state.
    fn action(&self, item: &Item, action: &str) -> Result<Item, String> {
        let _ = (item, action);
        Err("This host can't do that from Gespan yet".into())
    }
    /// Sends a review: a verdict, a body, and comments on lines.
    fn submit_review(
        &self,
        item: &Item,
        verdict: Verdict,
        body: &str,
        comments: &[LineComment],
    ) -> Result<(), String>;
    /// Reruns a pull request's failed jobs, and says what started. `runs` are
    /// the workflow runs its checks name, on a host that reruns by run.
    fn rerun_failed(&self, item: &Item, runs: &[String]) -> Result<String, String>;
    /// What the job `job_id` behind a check reported: its steps and errors.
    fn check_details(&self, item: &Item, job_id: &str) -> Result<CheckDetails, String> {
        let _ = (item, job_id);
        Err("Check details are not available for this host".into())
    }

    /// The repository `cwd`'s checkout belongs to.
    fn checkout_repository(&self, cwd: &Path) -> Result<String, String> {
        self.repositories(cwd)?
            .into_iter()
            .next()
            .ok_or_else(|| "This folder has no repository on this host".into())
    }
    /// The latest pull request of `cwd`'s branch, an open one first.
    fn branch_pull_request(&self, cwd: &Path) -> Result<Option<Pr>, String> {
        let _ = cwd;
        Err("This host's pull requests can't be found by branch yet".into())
    }
    /// Opens a pull request from `cwd`'s checkout and returns its URL.
    fn create_pull_request(
        &self,
        cwd: &Path,
        title: &str,
        body: &str,
        base: &str,
        head: &str,
    ) -> Result<String, String> {
        let _ = (cwd, title, body, base, head);
        Err("This host's pull requests can't be opened from Gespan yet".into())
    }
    /// What a Pilot's card shows for a pull request: of `repo`, or of `cwd`'s
    /// repository.
    fn pull_request_card(
        &self,
        cwd: &Path,
        repo: Option<&str>,
        number: u64,
    ) -> Result<PullRequestCard, String> {
        let _ = (cwd, repo, number);
        Err("This host's pull requests have no cards yet".into())
    }

    /// What a reviewer reads before reviewing `target`.
    fn review_context(&self, target: &ReviewTarget) -> Result<ReviewContext, String> {
        let pr = target.item()?;
        let details = self.details(&pr)?;
        let diff = self.diff(&pr, false)?;
        Ok(ReviewContext {
            title: String::new(),
            author: details.author,
            base: details.base_ref_name,
            head: details.head_ref_name,
            body: details.body,
            patch: diff.patch,
            truncated: diff.truncated,
        })
    }
    /// Leaves `findings` on `target`, each on its line, as a draft only you
    /// see. With `submit`, a host that can submits it as it is made; the
    /// draft says whether it did.
    fn create_draft_review(
        &self,
        target: &ReviewTarget,
        findings: Findings,
        submit: bool,
    ) -> Result<DraftReview, String> {
        let _ = (target, findings, submit);
        Err("This host can't hold a draft review yet".into())
    }
    /// Submits a draft [`Self::create_draft_review`] left.
    fn submit_draft_review(&self, draft: &DraftReview) -> Result<(), String> {
        let _ = draft;
        Err("This host can't hold a draft review yet".into())
    }

    /// The issue or pull request a link in a session points at, read from
    /// `cwd` (any folder, when the session's is gone).
    fn linked_item(&self, cwd: &Path, repo: &str, kind: &str, number: i64) -> Result<Item, String> {
        let _ = (cwd, repo, kind, number);
        Err("This host's links can't be previewed yet".into())
    }
    /// The body, branches and review state behind [`Self::linked_item`].
    fn linked_details(
        &self,
        cwd: &Path,
        repo: &str,
        kind: &str,
        number: i64,
    ) -> Result<Details, String> {
        let _ = (cwd, repo, kind, number);
        Err("This host's links can't be previewed yet".into())
    }

    /// Open pull requests of `repo` with their checks, for automations.
    fn open_pull_requests(
        &self,
        project: &Path,
        repo: &str,
        review_requested: bool,
        limit: u32,
    ) -> Result<Vec<OpenPullRequest>, String> {
        let _ = (project, repo, review_requested, limit);
        Err("This host's pull requests can't start automations yet".into())
    }
    /// Recently merged pull requests of `repo`, for automations.
    fn merged_pull_requests(
        &self,
        project: &Path,
        repo: &str,
        limit: u32,
    ) -> Result<Vec<MergedPullRequest>, String> {
        let _ = (project, repo, limit);
        Err("This host's pull requests can't start automations yet".into())
    }
    /// Open issues of `repo` assigned to you, for automations.
    fn assigned_issues(&self, project: &Path, repo: &str, limit: u32) -> Result<Vec<Item>, String> {
        let _ = (project, repo, limit);
        Err("This host's issues can't start automations yet".into())
    }
}
