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

/// The repositories the other-repos row can add, each with the git host its
/// rows are on. A repository with no row on a known git host is left out
/// rather than guessed to be on GitHub.
pub fn repos_to_add(rows: &[&Item], repos: Vec<String>) -> Vec<(String, String)> {
    repos
        .into_iter()
        .filter_map(|repo| {
            let provider = rows
                .iter()
                .filter(|item| item.repo.eq_ignore_ascii_case(&repo))
                .find_map(|item| item.provider_id().ok())?;
            Some((provider.to_owned(), repo))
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
        ];
        let rows: Vec<&Item> = rows.iter().collect();
        let repos = ["acme/web", "acme/old", "acme/elsewhere", "acme/api"];
        let added = repos_to_add(&rows, repos.map(String::from).to_vec());
        let want = [
            ("gitlab", "acme/web"),
            ("github", "acme/old"),
            ("azuredevops", "acme/api"),
        ];
        assert_eq!(
            added,
            want.map(|(p, r)| (p.to_owned(), r.to_owned())).to_vec(),
            "an unknown host is skipped, never added as GitHub"
        );
    }
}
