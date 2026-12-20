//! The records database: task timelines and issue chat sessions.
use gespan_orm::{DatabaseKind, Dialect};
use std::path::{Path, PathBuf};
use toasty::migration::MigrationSet;
use toasty::ModelSet;

/// The one database this crate owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordsKind;

impl DatabaseKind for RecordsKind {
    fn name(self) -> &'static str {
        "records"
    }

    fn models(self) -> ModelSet {
        use crate::sessions::{MemberRow, SessionRow};
        use crate::timeline::TimelineRow;
        toasty::models!(TimelineRow, SessionRow, MemberRow)
    }

    fn migrations_dir(self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("migrations")
            .join(self.name())
    }

    fn migrations(self, dialect: Dialect) -> MigrationSet {
        match dialect {
            Dialect::Sqlite => toasty::embed_migrations!("migrations/records/sqlite"),
            Dialect::Postgres => toasty::embed_migrations!("migrations/records/postgres"),
        }
    }
}
