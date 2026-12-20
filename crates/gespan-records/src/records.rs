//! The storage seam: what the desktop and a team server both ask of task
//! records. [`crate::LocalRecords`] keeps them in a database; a client of a
//! team server implements the same trait over its API. A layer boundary with
//! two implementations, so a trait.
use crate::sessions::Session;
use crate::timeline::{Entry, NewEntry};

/// Why a records call failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database: {0}")]
    Database(#[from] toasty::Error),
    #[error(transparent)]
    Open(#[from] gespan_orm::OrmError),
    #[error("{0} not found")]
    NotFound(String),
    #[error("the card {0} already has a chat session")]
    SessionExists(String),
    /// A write named a revision that is no longer current.
    #[error("changed since revision {expected}; now {actual}")]
    Conflict { expected: i64, actual: i64 },
    #[error("stored data is corrupt: {0}")]
    Corrupt(String),
}

#[async_trait::async_trait]
pub trait Records: Send + Sync {
    /// Appends an entry to a task's timeline. Entries are never edited.
    async fn append(&self, entry: NewEntry) -> Result<Entry, Error>;

    /// A task's timeline, oldest first.
    async fn timeline(&self, card: &str) -> Result<Vec<Entry>, Error>;

    /// Opens the chat session for a task, with `admin` as its one admin.
    /// A task has at most one session.
    async fn open_session(&self, card: &str, admin: &str, at: i64) -> Result<Session, Error>;

    /// The task's chat session, if it has one.
    async fn session_for(&self, card: &str) -> Result<Option<Session>, Error>;

    /// Gives `user` access to read and reply. Adding a member twice is a no-op.
    async fn add_member(&self, session: &str, user: &str) -> Result<(), Error>;

    /// The members given access, sorted, not counting the admin.
    async fn members(&self, session: &str) -> Result<Vec<String>, Error>;

    /// Makes `admin` the session's one admin, if the session is still at
    /// `base_revision`.
    async fn set_admin(
        &self,
        session: &str,
        admin: &str,
        base_revision: i64,
    ) -> Result<Session, Error>;
}
