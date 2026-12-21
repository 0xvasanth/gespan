//! What Home reads from the Pull requests page: the counts on its tile and
//! timeline, and each followed project's open pull requests.
use super::*;
use crate::home::{InboxCounts, PrTally};
use gespan_core::files::path_key;
use gespan_core::inbox::ProjectRepo;
use std::collections::BTreeMap;

impl Inbox {
    /// Home's Inbox tile, timeline and project rows: what the last load
    /// holds. `None` while the first load is still running.
    pub(crate) fn home_counts(&self) -> Option<InboxCounts> {
        if self.loading && self.snapshot.items.is_empty() {
            return None;
        }
        let items: Vec<&Item> = self
            .snapshot
            .items
            .iter()
            .filter(|item| queue::listed(item))
            .collect();
        let asked = |item: &&&Item| queue::review_requested_from_me(item) && !queue::is_mine(item);
        Some(InboxCounts {
            total: items.len(),
            unread: self.unread_count(),
            review: items.iter().filter(asked).count(),
            blocked: items
                .iter()
                .filter(|item| {
                    queue::is_mine(item) && queue::waiting(item).group == queue::Group::You
                })
                .count(),
            reviews: items
                .iter()
                .filter(asked)
                .filter_map(|item| {
                    let at = chrono::DateTime::parse_from_rfc3339(&item.updated_at).ok()?;
                    Some((crate::home::item_reference(item), at.timestamp_millis()))
                })
                .collect(),
            projects: project_prs(&self.snapshot.repos, &items),
        })
    }
}

/// Each project the last load followed, by [`path_key`], with its listed
/// pull requests and how many fail their checks. A followed project with
/// none open is there with zeros, so "0 PRs" is only ever said of a
/// project whose repositories were actually read; one the load did not
/// follow (no forge, or its repository already read for another project)
/// has no entry.
pub(crate) fn project_prs(repos: &[ProjectRepo], listed: &[&Item]) -> BTreeMap<String, PrTally> {
    let mut projects: BTreeMap<String, PrTally> = repos
        .iter()
        .filter(|repo| !repo.project_path.is_empty())
        .map(|repo| (path_key(&repo.project_path), PrTally::default()))
        .collect();
    for item in listed {
        if item.project_path.is_empty() {
            continue;
        }
        let tally = projects.entry(path_key(&item.project_path)).or_default();
        tally.open += 1;
        if item.check_summary.failed > 0 {
            tally.failing += 1;
        }
    }
    projects
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::inbox::CheckSummary;

    fn repo(project: &str) -> ProjectRepo {
        ProjectRepo {
            provider: "github".into(),
            repo: "acme/app".into(),
            project_path: project.into(),
        }
    }

    fn pr(project: &str, failed: u32) -> Item {
        Item {
            kind: "pr".into(),
            project_path: project.into(),
            check_summary: CheckSummary {
                total: 3,
                failed,
                passed: 3 - failed,
                ..CheckSummary::default()
            },
            ..Item::default()
        }
    }

    #[test]
    fn each_followed_project_counts_its_open_and_failing_pull_requests() {
        let items = [
            pr("/w/gespan", 0),
            pr("/w/gespan/", 1),
            pr("/w/gespan", 2),
            pr("/w/ae", 0),
        ];
        let listed: Vec<&Item> = items.iter().collect();
        let repos = [repo("/w/gespan"), repo("/w/ae"), repo("/w/website")];
        let prs = project_prs(&repos, &listed);
        let tally = |path: &str| prs.get(&path_key(path)).copied();
        assert_eq!(
            tally("/w/gespan"),
            Some(PrTally {
                open: 3,
                failing: 2
            }),
            "a trailing slash is the same project"
        );
        assert_eq!(
            tally("/w/ae"),
            Some(PrTally {
                open: 1,
                failing: 0
            })
        );
        assert_eq!(
            tally("/w/website"),
            Some(PrTally::default()),
            "followed with nothing open"
        );
        assert_eq!(tally("/w/notes"), None, "never followed, so no figure");
    }

    #[test]
    fn hand_added_repositories_and_their_items_belong_to_no_project() {
        let items = [pr("", 1)];
        let listed: Vec<&Item> = items.iter().collect();
        let prs = project_prs(&[repo("")], &listed);
        assert!(prs.is_empty(), "{prs:?}");
    }
}
