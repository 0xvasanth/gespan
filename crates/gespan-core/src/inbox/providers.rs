//! The providers the Inbox reads, and which git host a row belongs to.
use super::Item;
use crate::pull_requests::{features, HostFeatures, GIT_HOSTS};

pub const PROVIDERS: [&str; 5] = ["github", "linear", "jira", "gitlab", "azuredevops"];

pub fn provider_label(provider: &str) -> &'static str {
    match provider {
        "linear" => "Linear",
        "jira" => "Jira",
        "plane" => "Plane",
        "gitlab" => "GitLab",
        "azuredevops" => "ADO",
        _ => "GitHub",
    }
}

pub fn is_tracker(provider: &str) -> bool {
    matches!(provider, "linear" | "jira")
}

impl Item {
    /// The git host this row is on. Rows saved before the provider was
    /// stored have it empty, and those were all GitHub.
    pub fn provider_id(&self) -> Result<&str, String> {
        match self.provider.as_str() {
            "" => Ok("github"),
            known if GIT_HOSTS.contains(&known) => Ok(known),
            other => Err(format!("{other} is not a git host")),
        }
    }

    /// What this row's git host can do; nothing when it isn't on one.
    pub fn host_features(&self) -> HostFeatures {
        self.provider_id().map(features).unwrap_or_default()
    }
}

/// A repository the other-repos row can add, on the git host its rows are on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoToAdd {
    pub provider: String,
    pub repo: String,
    /// The repository, and its host when the same name is on another host too.
    pub label: String,
}

/// The repositories the other-repos row can add: one per host and
/// repository, in the rows' order. A row on no known git host is left out
/// rather than guessed to be on GitHub.
pub fn repos_to_add(rows: &[&Item]) -> Vec<RepoToAdd> {
    let mut found: Vec<(&str, &str)> = Vec::new();
    for item in rows {
        let Ok(provider) = item.provider_id() else {
            continue;
        };
        let same = |(p, r): &(&str, &str)| *p == provider && r.eq_ignore_ascii_case(&item.repo);
        if !found.iter().any(same) {
            found.push((provider, item.repo.as_str()));
        }
    }
    let hosts = |repo: &str| {
        found
            .iter()
            .filter(|(_, r)| r.eq_ignore_ascii_case(repo))
            .count()
    };
    found
        .iter()
        .map(|(provider, repo)| RepoToAdd {
            provider: (*provider).to_owned(),
            repo: (*repo).to_owned(),
            label: if hosts(repo) > 1 {
                format!("{repo} · {}", provider_label(provider))
            } else {
                (*repo).to_owned()
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(provider: &str, repo: &str) -> Item {
        Item {
            provider: provider.into(),
            repo: repo.into(),
            ..Default::default()
        }
    }

    #[test]
    fn add_repo_names_each_repositorys_own_host() {
        let rows = [
            row("gitlab", "acme/web"),
            row("", "acme/old"),
            row("bitbucket", "acme/elsewhere"),
            row("azuredevops", "Acme/Api"),
            row("azuredevops", "acme/api"),
            row("github", "acme/web"),
        ];
        let rows: Vec<&Item> = rows.iter().collect();
        let added: Vec<(String, String, String)> = repos_to_add(&rows)
            .into_iter()
            .map(|r| (r.provider, r.repo, r.label))
            .collect();
        let want = [
            ("gitlab", "acme/web", "acme/web · GitLab"),
            ("github", "acme/old", "acme/old"),
            ("azuredevops", "Acme/Api", "Acme/Api"),
            ("github", "acme/web", "acme/web · GitHub"),
        ];
        assert_eq!(
            added,
            want.map(|(p, r, l)| (p.to_owned(), r.to_owned(), l.to_owned()))
                .to_vec(),
            "an unknown host is skipped, never added as GitHub; the same name \
             on two hosts is offered on each"
        );
    }
}
