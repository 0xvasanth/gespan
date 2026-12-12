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
        save_error: Option<&str>,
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
        match (history_loaded, result, save_error) {
            (false, Err(error), _) => Self::Rejected(error.clone()),
            (false, Ok(_), _) => Self::Rejected("Conversation was not loaded".into()),
            (true, Err(error), _) => Self::Failed(error.clone()),
            (true, Ok(_), Some(error)) => Self::Failed(error.to_owned()),
            (true, Ok(_), None) => Self::Succeeded,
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
    /// What a remote host's final state means: it reports only its status.
    pub(crate) fn from_remote_status(status: &str) -> Self {
        if status == "Ready" {
            Self::Succeeded
        } else {
            Self::Failed(status.to_owned())
        }
    }
    pub(crate) fn succeeded(&self) -> bool {
        matches!(self, Self::Succeeded)
    }
    /// It went wrong: not a success, and not the user's stop or hold.
    pub(crate) fn failed(&self) -> bool {
        matches!(self, Self::Failed(_) | Self::Rejected(_))
    }
}

#[cfg(test)]
mod tests {
    use super::TurnOutcome::{self, *};

    fn decide(
        loaded: bool,
        cancelled: bool,
        result: Result<(), &str>,
        save: Option<&str>,
    ) -> TurnOutcome {
        TurnOutcome::decide(loaded, cancelled, &result.map_err(str::to_owned), save)
    }

    #[test]
    fn each_way_a_turn_ends_has_one_outcome() {
        assert_eq!(decide(true, false, Ok(()), None), Succeeded);
        assert_eq!(
            decide(true, false, Err("boom"), None),
            Failed("boom".into())
        );
        assert_eq!(decide(true, true, Err("Stopped"), None), Stopped);
        assert_eq!(decide(true, true, Ok(()), None), Stopped);
        assert_eq!(decide(true, false, Err("Held"), None), Held);
        // A hold also sets the cancel flag in some paths: still held, not stopped.
        assert_eq!(decide(true, true, Err("Held"), None), Held);
        assert_eq!(
            decide(false, false, Err("Conversation was not loaded"), None),
            Rejected("Conversation was not loaded".into())
        );
        assert_eq!(
            decide(false, false, Ok(()), None),
            Rejected("Conversation was not loaded".into())
        );
        // Stopped before history loaded is still the user's stop.
        assert_eq!(decide(false, true, Err("Stopped"), None), Stopped);
    }

    #[test]
    fn a_turn_whose_save_fails_is_not_a_success() {
        assert_eq!(
            decide(true, false, Ok(()), Some("Saving failed: disk full")),
            Failed("Saving failed: disk full".into())
        );
        // The agent's own error comes first; the save error is part of the status.
        assert_eq!(
            decide(true, false, Err("boom"), Some("Saving failed: disk full")),
            Failed("boom".into())
        );
        // A stop or hold stays one even if saving failed.
        assert_eq!(
            decide(true, true, Ok(()), Some("Saving failed: disk full")),
            Stopped
        );
        assert_eq!(
            decide(true, false, Err("Held"), Some("Saving failed: disk full")),
            Held
        );
    }

    #[test]
    fn a_save_error_found_after_deciding_fails_only_a_success() {
        let saved = |o: TurnOutcome| o.with_save_error(Some("Saving failed: x".into()));
        assert_eq!(saved(Succeeded), Failed("Saving failed: x".into()));
        assert_eq!(saved(Stopped), Stopped);
        assert_eq!(saved(Held), Held);
        assert_eq!(saved(Failed("boom".into())), Failed("boom".into()));
        assert_eq!(Succeeded.with_save_error(None), Succeeded);
    }

    #[test]
    fn a_remote_turn_is_judged_by_its_hosts_status() {
        assert_eq!(TurnOutcome::from_remote_status("Ready"), Succeeded);
        assert_eq!(
            TurnOutcome::from_remote_status("Host offline"),
            Failed("Host offline".into())
        );
    }

    #[test]
    fn only_a_success_counts_as_one() {
        assert!(Succeeded.succeeded());
        for other in [Failed("x".into()), Stopped, Held, Rejected("x".into())] {
            assert!(!other.succeeded(), "{other:?}");
        }
        assert!(Failed("x".into()).failed() && Rejected("x".into()).failed());
        assert!(![Succeeded, Stopped, Held].iter().any(TurnOutcome::failed));
    }
}
