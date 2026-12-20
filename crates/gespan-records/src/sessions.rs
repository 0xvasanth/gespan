//! Issue chat sessions: one session per task (one customer issue), with
//! exactly one admin and the members given access, who read and reply.
//!
//! The admin is one column on the session, so "exactly one" holds by
//! construction rather than by a flag that could be set twice.

/// A stored chat session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    /// The board card (task) the session belongs to. One session per card.
    pub card: String,
    pub admin: String,
    /// Bumped on every change; a write names the revision it read.
    pub revision: i64,
    pub created_at: i64,
}

#[derive(Debug, toasty::Model)]
#[table = "chat_sessions"]
pub(crate) struct SessionRow {
    #[key]
    pub(crate) id: String,
    #[unique]
    pub(crate) card: String,
    pub(crate) admin: String,
    pub(crate) revision: i64,
    pub(crate) created_at: i64,
}

impl From<SessionRow> for Session {
    fn from(row: SessionRow) -> Self {
        Session {
            id: row.id,
            card: row.card,
            admin: row.admin,
            revision: row.revision,
            created_at: row.created_at,
        }
    }
}

/// A member of a session, other than its admin.
#[derive(Debug, toasty::Model)]
#[table = "chat_session_members"]
#[unique(name = "chat_session_members_session_user_idx", session, user)]
pub(crate) struct MemberRow {
    #[key]
    #[auto]
    pub(crate) id: i64,
    #[index]
    pub(crate) session: String,
    pub(crate) user: String,
}
