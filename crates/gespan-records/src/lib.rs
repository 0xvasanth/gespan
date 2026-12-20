//! Records the Gespan desktop and a team server both keep, on SQLite or
//! Postgres: task timelines and issue chat sessions, behind the [`Records`]
//! seam. Tasks themselves are board cards (`gespan-board-store`); these
//! records point at a card by its id.
//!
//! The database is opened through `gespan-orm`, on SQLite or Postgres.
mod kind;
mod local;
mod records;
pub mod sessions;
pub mod timeline;

pub use gespan_orm::Dialect;
pub use kind::RecordsKind;
pub use local::LocalRecords;
pub use records::{Error, Records};
