//! A checkout's own pull request on GitHub, through `gh`: its repository,
//! its branch's pull request, and opening one.
use super::PullRequestCard;
use crate::inbox::{github::split_github_repo, run_gh};
use crate::scm::Pr;
use serde::Deserialize;
use std::path::Path;

pub(super) fn pull_request(root: &Path) -> Option<Pr> {
    let branch = crate::scm::git_branch(root)?;
    let repo = repository(root).ok()?;
    let head = head_filter(&repo, &branch)?;
    let json = run_gh(
        root,
        &[
            "pr",
            "list",
            "--head",
            &head,
            "--json",
            "number,title,url,state",
            "--limit",
            "20",
            "--state",
            "all",
        ],
        false,
    )
    .ok()?;
    parse_list(&json)
}

fn head_filter(repo: &str, branch: &str) -> Option<String> {
    let (owner, _) = split_github_repo(repo).ok()?;
    Some(format!("{owner}:{branch}"))
}

pub(super) fn repository(root: &Path) -> Result<String, String> {
    let json = run_gh(root, &["repo", "view", "--json", "nameWithOwner"], false)?;
    #[derive(Deserialize)]
    struct View {
        #[serde(rename = "nameWithOwner")]
        name_with_owner: String,
    }
    let view: View = serde_json::from_str(&json).map_err(|error| error.to_string())?;
    let slug = view.name_with_owner.trim();
    if slug.is_empty() || !slug.contains('/') {
        return Err("GitHub did not return a repository".into());
    }
    Ok(slug.to_string())
}

fn parse_list(json: &str) -> Option<Pr> {
    #[derive(Deserialize)]
    struct Row {
        number: i64,
        title: String,
        url: String,
        state: String,
    }
    let rows: Vec<Row> = serde_json::from_str(json).ok()?;
    let mut best: Option<Pr> = None;
    for row in rows {
        let pr = Pr {
            number: row.number,
            title: row.title,
            url: row.url,
            state: row.state.to_lowercase(),
        };
        if pr.state == "open" {
            return Some(pr);
        }
        if best.is_none() {
            best = Some(pr);
        }
    }
    best
}

pub(super) fn create(
    root: &Path,
    title: &str,
    body: &str,
    base: &str,
    head: &str,
) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Pull request title cannot be empty".into());
    }
    let file = tempfile::Builder::new()
        .prefix("gespan-pr-")
        .suffix(".md")
        .tempfile()
        .map_err(|e| e.to_string())?;
    std::fs::write(file.path(), body.trim()).map_err(|e| e.to_string())?;
    let output = run_gh(
        root,
        &[
            "pr",
            "create",
            "--title",
            title,
            "--body-file",
            &file.path().to_string_lossy(),
            "--base",
            base.trim(),
            "--head",
            head.trim(),
        ],
        false,
    )?;
    created_url(output)
}

/// The pull request's URL in what `gh pr create` printed.
fn created_url(output: String) -> Result<String, String> {
    output
        .lines()
        .rev()
        .find(|line| line.starts_with("http://") || line.starts_with("https://"))
        .map(|line| line.trim().to_string())
        .ok_or(output)
}

pub(super) fn card(cwd: &Path, repo: Option<&str>, number: u64) -> Result<PullRequestCard, String> {
    let number = number.to_string();
    let mut args = vec![
        "pr",
        "view",
        &number,
        "--json",
        "title,state,url,isDraft,additions,deletions",
    ];
    if let Some(repo) = repo {
        args.extend(["--repo", repo]);
    }
    let json =
        run_gh(cwd, &args, false).map_err(|error| error.chars().take(1000).collect::<String>())?;
    serde_json::from_str(&json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_branch_list_prefers_an_open_pull_request() {
        let json = r#"[{"number":2,"title":"Old","url":"https://example.com/2","state":"MERGED"},{"number":3,"title":"Now","url":"https://example.com/3","state":"OPEN"}]"#;
        let pr = parse_list(json).unwrap();
        assert_eq!(pr.number, 3);
        assert_eq!(pr.state, "open");
        let pr = parse_list(
            r#"[{"number":2,"title":"Old","url":"u","state":"MERGED"},{"number":1,"title":"Older","url":"u","state":"CLOSED"}]"#,
        )
        .unwrap();
        assert_eq!((pr.number, pr.state.as_str()), (2, "merged"));
        assert_eq!(parse_list("[]"), None);
    }

    #[test]
    fn pr_head_filter_qualifies_branch_with_repo_owner() {
        assert_eq!(
            head_filter("acme/widget", "feature/x").as_deref(),
            Some("acme:feature/x")
        );
        assert_eq!(head_filter("bad", "feature"), None);
    }

    #[test]
    fn split_github_repo_reads_owner_and_name() {
        assert_eq!(
            split_github_repo(" acme/widget ").unwrap(),
            ("acme".into(), "widget".into())
        );
        assert!(split_github_repo("acme").is_err());
        assert!(split_github_repo("acme/a/b").is_err());
        assert!(split_github_repo("ac me/widget").is_err());
    }

    #[test]
    fn the_new_pull_requests_url_is_the_last_one_printed() {
        assert_eq!(
            created_url("Warning: 1 uncommitted change\nhttps://github.com/a/b/pull/9".into()),
            Ok("https://github.com/a/b/pull/9".into())
        );
        assert_eq!(
            created_url("a pull request already exists".into()),
            Err("a pull request already exists".into())
        );
    }

    #[test]
    fn a_card_reads_what_gh_answers() {
        let card: PullRequestCard = serde_json::from_str(
            r#"{"title":"Fix","state":"OPEN","url":"u","isDraft":true,"additions":3,"deletions":1}"#,
        )
        .unwrap();
        assert!(card.is_draft);
        // The keys a saved card already has.
        assert_eq!(
            serde_json::to_value(&card).unwrap(),
            serde_json::json!({"title":"Fix","state":"OPEN","url":"u","isDraft":true,"additions":3,"deletions":1})
        );
    }
}
