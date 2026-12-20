//! What a crate implements for each database it owns. Each crate brings its
//! own kinds, so this crate boundary is a trait.
use crate::Dialect;
use std::path::PathBuf;
use toasty::migration::MigrationSet;
use toasty::ModelSet;

/// One database's models and migrations.
pub trait DatabaseKind: Copy + Send + Sync + 'static {
    /// The kind's name, as the owning crate's migration tool takes it.
    fn name(self) -> &'static str;

    /// Registration point: every model stored in this database.
    fn models(self) -> ModelSet;

    /// `migrations/<name>/` in the owning crate's sources. Each dialect has a
    /// folder under it.
    fn migrations_dir(self) -> PathBuf;

    /// The migrations embedded for `dialect`, from
    /// `migrations_dir()/<dialect>/`.
    fn migrations(self, dialect: Dialect) -> MigrationSet;

    /// SQL Toasty's DDL cannot express, run on every open after the
    /// migrations. Each statement must be idempotent.
    fn constraints(self, dialect: Dialect) -> &'static [&'static str] {
        let _ = dialect;
        &[]
    }
}
