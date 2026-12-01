use super::HostFactory;
use std::path::PathBuf;

/// What a git host can do from Gespan, for the app to decide what to show.
/// Everything is off for a provider that isn't a git host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "older than the limit")]
pub struct HostFeatures {
    /// Pull requests, review threads to resolve, and reviews.
    pub git_host: bool,
    /// It calls them merge requests and numbers them `!7`.
    pub merge_requests: bool,
    /// A pull request's checks, for the Checks tab.
    pub checks: bool,
    /// Merging, closing, reopening and changing the draft state.
    pub actions: bool,
    /// Comments and review threads can be replied to on issues too.
    pub issue_threads: bool,
    /// Reviews and commits come with the comments, as one timeline.
    pub timeline: bool,
    /// A review comment names its side of the diff while it is on it.
    pub comment_sides: bool,
    /// Comments on its pull requests can start automations.
    pub comment_events: bool,
    /// Failed checks, review requests, merges and assigned issues can start
    /// automations.
    pub repo_events: bool,
    /// Gespan can run a code review on its pull requests.
    pub agent_reviews: bool,
    /// Agents can read it with a command line tool that is already signed in,
    /// and Gespan has no token to save.
    pub cli: bool,
    /// Each machine signs in with its own account.
    pub machine_accounts: bool,
}

impl HostFeatures {
    /// What a pull request is called.
    pub fn noun(&self) -> &'static str {
        if self.merge_requests {
            "Merge request"
        } else {
            "Pull request"
        }
    }

    /// What goes before its number.
    pub fn sign(&self) -> char {
        if self.merge_requests {
            '!'
        } else {
            '#'
        }
    }
}

/// What `provider` can do; nothing when it isn't a git host.
pub fn features(provider: &str) -> HostFeatures {
    HostFactory::new(PathBuf::new(), PathBuf::new())
        .host(provider)
        .map(|host| host.features())
        .unwrap_or_default()
}
