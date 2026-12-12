//! How a turn ended: the one answer that automations, flows, Board, Pilots
//! and the orchestrator read, instead of each judging the status text.

use gespan_core::provider::ProviderError;

/// A closed set of our own, so every reader matches it exhaustively.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TurnOutcome {
    /// The agent finished and everything was saved.
    Succeeded,
    /// The agent failed, or its work could not be saved; the message says
    /// which. A turn whose save failed is not a success (owner, 2026-12-12).
    Failed(String),
    /// The user stopped it.
    Stopped,
    /// The user held the session; the turn waits to be resumed.
    Held,
    /// Refused before it started (history not loaded): no rows were written.
    Rejected(String),
}

impl TurnOutcome {
    /// Decides once, from what the runtime knows when the turn ends.
    pub(crate) fn decide<T>(
        history_loaded: bool,
        cancelled: bool,
        result: &Result<T, String>,
    ) -> Self {
        // A hold can also set the cancel flag, so it is read first.
        if result
            .as_ref()
            .is_err_and(|error| ProviderError::of(error) == ProviderError::Held)
        {
            return Self::Held;
        }
        if cancelled
            || result
                .as_ref()
                .is_err_and(|error| ProviderError::is_stopped(error))
        {
            return Self::Stopped;
        }
        match (history_loaded, result) {
            (false, Err(error)) => Self::Rejected(error.clone()),
            (false, Ok(_)) => Self::Rejected("Conversation was not loaded".into()),
            (true, Err(error)) => Self::Failed(error.clone()),
            (true, Ok(_)) => Self::Succeeded,
        }
    }
    /// A success whose rows, metadata or handoff could not be saved is a
    /// failure; any other outcome stays as it was.
    pub(crate) fn with_save_error(self, save_error: Option<String>) -> Self {
        match (self, save_error) {
            (Self::Succeeded, Some(error)) => Self::Failed(error),
            (outcome, _) => outcome,
        }
    }
    /// What a status alone says, where no outcome was reported: a remote
    /// host's final state, or work that is not a turn (`/compact`).
    pub(crate) fn from_status(status: &str) -> Self {
        if status == "Ready" {
            Self::Succeeded
        } else {
            Self::Failed(status.to_owned())
        }
    }
    pub(crate) fn succeeded(&self) -> bool {
        matches!(self, Self::Succeeded)
    }
    /// What a parent hears in the orchestrator tree. A held turn has not
    /// ended for the parent, so it reports nothing.
    pub(crate) fn tree_outcome(&self) -> Option<gespan_core::orchestrator::tree::Outcome> {
        use gespan_core::orchestrator::tree::Outcome;
        match self {
            Self::Succeeded => Some(Outcome::Finished),
            Self::Failed(_) | Self::Rejected(_) => Some(Outcome::Failed),
            Self::Stopped => Some(Outcome::Cancelled),
            Self::Held => None,
        }
    }
    /// It went wrong: not a success, and not the user's stop or hold.
    pub(crate) fn failed(&self) -> bool {
        matches!(self, Self::Failed(_) | Self::Rejected(_))
    }
}

#[cfg(test)]
mod tests {
    use super::TurnOutcome::{self, *};

    fn decide(loaded: bool, cancelled: bool, result: Result<(), &str>) -> TurnOutcome {
        TurnOutcome::decide(loaded, cancelled, &result.map_err(str::to_owned))
    }

    #[test]
    fn each_way_a_turn_ends_has_one_outcome() {
        assert_eq!(decide(true, false, Ok(())), Succeeded);
        assert_eq!(decide(true, false, Err("boom")), Failed("boom".into()));
        assert_eq!(decide(true, true, Err("Stopped")), Stopped);
        assert_eq!(decide(true, true, Ok(())), Stopped);
        assert_eq!(decide(true, false, Err("Held")), Held);
        // A hold can also set the cancel flag: still held, not stopped.
        assert_eq!(decide(true, true, Err("Held")), Held);
        let refused = Rejected("Conversation was not loaded".into());
        assert_eq!(
            decide(false, false, Err("Conversation was not loaded")),
            refused
        );
        assert_eq!(decide(false, false, Ok(())), refused);
        // Stopped before history loaded is still the user's stop.
        assert_eq!(decide(false, true, Err("Stopped")), Stopped);
    }

    #[test]
    fn a_turn_whose_save_fails_is_not_a_success() {
        let saved = |o: TurnOutcome| o.with_save_error(Some("Saving failed: disk full".into()));
        assert_eq!(saved(Succeeded), Failed("Saving failed: disk full".into()));
        // The agent's own error, a stop or a hold stays what it was.
        assert_eq!(saved(Failed("boom".into())), Failed("boom".into()));
        assert_eq!(saved(Stopped), Stopped);
        assert_eq!(saved(Held), Held);
        assert_eq!(Succeeded.with_save_error(None), Succeeded);
    }

    #[test]
    fn a_status_alone_is_ready_or_a_failure() {
        assert_eq!(TurnOutcome::from_status("Ready"), Succeeded);
        assert_eq!(
            TurnOutcome::from_status("Host offline"),
            Failed("Host offline".into())
        );
    }

    #[test]
    fn a_parent_hears_each_ending_except_a_hold() {
        use gespan_core::orchestrator::tree::Outcome;
        assert_eq!(Succeeded.tree_outcome(), Some(Outcome::Finished));
        assert_eq!(Failed("x".into()).tree_outcome(), Some(Outcome::Failed));
        assert_eq!(Rejected("x".into()).tree_outcome(), Some(Outcome::Failed));
        assert_eq!(Stopped.tree_outcome(), Some(Outcome::Cancelled));
        assert_eq!(Held.tree_outcome(), None);
    }

    #[test]
    fn only_a_success_counts_as_one_and_only_errors_as_failures() {
        assert!(Succeeded.succeeded());
        for other in [Failed("x".into()), Stopped, Held, Rejected("x".into())] {
            assert!(!other.succeeded(), "{other:?}");
        }
        assert!(Failed("x".into()).failed() && Rejected("x".into()).failed());
        assert!(![Succeeded, Stopped, Held].iter().any(TurnOutcome::failed));
    }
}
