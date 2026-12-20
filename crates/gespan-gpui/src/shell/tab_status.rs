//! What a chat tab is doing: waiting on you, working or resting. The page
//! head names it beside the chat's title.
use super::*;

/// What a tab's chat is doing, as the page head says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabStatus {
    NeedsYou,
    Working,
    Idle,
}

impl TabStatus {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::NeedsYou => "needs you",
            Self::Working => "working",
            Self::Idle => "idle",
        }
    }
}

impl Shell {
    /// Whether tab `id` waits on the user, works or rests, as the Agents
    /// panel decides it for its chats: a chat waiting on another machine
    /// needs you too.
    pub(super) fn tab_status(&self, id: i64, cx: &App) -> TabStatus {
        let waits = self
            .workspace
            .layout(id)
            .leaf_ids()
            .into_iter()
            .filter(|pane| {
                self.sessions.contains_key(pane) || self.session_summaries.contains_key(pane)
            })
            .any(|pane| self.session_metadata(pane, cx).needs_approval());
        if waits {
            TabStatus::NeedsYou
        } else if self.background_tab_running(id, cx) {
            TabStatus::Working
        } else {
            TabStatus::Idle
        }
    }
}
