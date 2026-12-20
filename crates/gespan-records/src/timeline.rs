//! A task's timeline: an append-only record of what happened on it, each
//! entry with its author. History is closed, never edited or deleted.
use crate::Error;

/// What a timeline entry records. Stored as its [`EntryKind::as_str`] text,
/// which never changes once shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A message in the task's chat session.
    Chat,
    /// An agent session started, settled or failed on the task.
    AgentSession,
    /// A decision was made or changed.
    Decision,
    /// The task moved to another stage.
    StageChange,
    /// A note someone left.
    Note,
}

impl EntryKind {
    pub const ALL: [EntryKind; 5] = [
        EntryKind::Chat,
        EntryKind::AgentSession,
        EntryKind::Decision,
        EntryKind::StageChange,
        EntryKind::Note,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Chat => "chat",
            EntryKind::AgentSession => "agent_session",
            EntryKind::Decision => "decision",
            EntryKind::StageChange => "stage_change",
            EntryKind::Note => "note",
        }
    }

    pub fn parse(text: &str) -> Result<EntryKind, Error> {
        EntryKind::ALL
            .into_iter()
            .find(|kind| kind.as_str() == text)
            .ok_or_else(|| Error::Corrupt(format!("unknown timeline entry kind {text:?}")))
    }
}

/// An entry to append. `card` is the board card the task is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEntry {
    pub card: String,
    pub kind: EntryKind,
    pub author: String,
    pub body: String,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
}

/// A stored entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: i64,
    pub card: String,
    pub kind: EntryKind,
    pub author: String,
    pub body: String,
    pub at: i64,
}

#[derive(Debug, toasty::Model)]
#[table = "timeline_entries"]
#[index(name = "timeline_entries_card_at_idx", card, at)]
pub(crate) struct TimelineRow {
    #[key]
    #[auto]
    pub(crate) id: i64,
    pub(crate) card: String,
    pub(crate) kind: String,
    pub(crate) author: String,
    pub(crate) body: String,
    pub(crate) at: i64,
}

impl TimelineRow {
    pub(crate) fn entry(self) -> Result<Entry, Error> {
        Ok(Entry {
            kind: EntryKind::parse(&self.kind)?,
            id: self.id,
            card: self.card,
            author: self.author,
            body: self.body,
            at: self.at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::EntryKind;

    #[test]
    fn kinds_round_trip_through_their_stored_text() {
        for kind in EntryKind::ALL {
            assert_eq!(EntryKind::parse(kind.as_str()).unwrap(), kind);
        }
        assert!(EntryKind::parse("handoff").is_err());
    }
}
