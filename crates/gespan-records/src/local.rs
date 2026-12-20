//! [`Records`] kept in a database through Toasty's typed API: the desktop's
//! SQLite file, or a team server's Postgres. The same code runs on both.
use crate::records::{Error, Records};
use crate::sessions::{MemberRow, Session, SessionRow};
use crate::timeline::{Entry, NewEntry, TimelineRow};
use crate::RecordsKind;

/// Records in a database opened through `gespan_orm::open`.
#[derive(Clone)]
pub struct LocalRecords {
    db: toasty::Db,
}

impl std::fmt::Debug for LocalRecords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalRecords").finish_non_exhaustive()
    }
}

impl LocalRecords {
    /// Opens (and migrates) the records database at `url`: `sqlite::memory:`,
    /// `sqlite:<path>` or `postgres://...`.
    pub async fn open(url: &str) -> Result<LocalRecords, Error> {
        Ok(LocalRecords {
            db: gespan_orm::open(RecordsKind, url).await?,
        })
    }

    fn db(&self) -> toasty::Db {
        self.db.clone()
    }
}

#[async_trait::async_trait]
impl Records for LocalRecords {
    async fn append(&self, entry: NewEntry) -> Result<Entry, Error> {
        let row = TimelineRow::create()
            .card(entry.card)
            .kind(entry.kind.as_str())
            .author(entry.author)
            .body(entry.body)
            .at(entry.at)
            .exec(&mut self.db())
            .await?;
        row.entry()
    }

    async fn timeline(&self, card: &str) -> Result<Vec<Entry>, Error> {
        let row = TimelineRow::fields();
        TimelineRow::filter_by_card(card)
            .order_by((row.at().asc(), row.id().asc()))
            .exec(&mut self.db())
            .await?
            .into_iter()
            .map(TimelineRow::entry)
            .collect()
    }

    async fn open_session(&self, card: &str, admin: &str, at: i64) -> Result<Session, Error> {
        if self.session_for(card).await?.is_some() {
            return Err(Error::SessionExists(card.into()));
        }
        let row = SessionRow::create()
            .id(uuid::Uuid::new_v4().to_string())
            .card(card)
            .admin(admin)
            .revision(1)
            .created_at(at)
            .exec(&mut self.db())
            // A second open that raced past the check above fails on the
            // unique card column.
            .await?;
        Ok(row.into())
    }

    async fn session_for(&self, card: &str) -> Result<Option<Session>, Error> {
        Ok(SessionRow::filter_by_card(card)
            .first()
            .exec(&mut self.db())
            .await?
            .map(Session::from))
    }

    async fn add_member(&self, session: &str, user: &str) -> Result<(), Error> {
        let mut db = self.db();
        SessionRow::filter_by_id(session)
            .first()
            .exec(&mut db)
            .await?
            .ok_or_else(|| Error::NotFound(format!("chat session {session}")))?;
        let existing = MemberRow::filter_by_session_and_user(session, user)
            .first()
            .exec(&mut db)
            .await?;
        if existing.is_none() {
            MemberRow::create()
                .session(session)
                .user(user)
                .exec(&mut db)
                .await?;
        }
        Ok(())
    }

    async fn members(&self, session: &str) -> Result<Vec<String>, Error> {
        let mut users: Vec<String> = MemberRow::filter_by_session(session)
            .exec(&mut self.db())
            .await?
            .into_iter()
            .map(|row| row.user)
            .collect();
        users.sort();
        Ok(users)
    }

    async fn set_admin(
        &self,
        session: &str,
        admin: &str,
        base_revision: i64,
    ) -> Result<Session, Error> {
        let mut db = self.db();
        let mut tx = db.transaction().await?;
        let mut row = SessionRow::filter_by_id(session)
            .first()
            .exec(&mut tx)
            .await?
            .ok_or_else(|| Error::NotFound(format!("chat session {session}")))?;
        if row.revision != base_revision {
            return Err(Error::Conflict {
                expected: base_revision,
                actual: row.revision,
            });
        }
        row.update()
            .admin(admin)
            .revision(base_revision + 1)
            .exec(&mut tx)
            .await?;
        tx.commit().await?;
        Ok(row.into())
    }
}
