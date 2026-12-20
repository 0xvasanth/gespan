//! Migration files on disk, per kind and dialect:
//! `migrations/<kind>/<dialect>/history.toml`, the SQL in `migrations/`, and
//! the schema snapshot each migration leaves in `snapshots/`. Both dialects
//! are generated from the same models, so they cannot drift apart. Each
//! owning crate's migration tool and drift test use this; a running program
//! only uses the embedded copies ([`DatabaseKind::migrations`]).
use crate::{DatabaseKind, Dialect};
use std::path::PathBuf;
use toasty::migration::{History, HistoryEntry, Snapshot};
use toasty::schema::{db, diff};

/// `migrations/<kind>/<dialect>/`.
pub fn dir<K: DatabaseKind>(kind: K, dialect: Dialect) -> PathBuf {
    kind.migrations_dir().join(dialect.name())
}

fn history_path<K: DatabaseKind>(kind: K, dialect: Dialect) -> PathBuf {
    dir(kind, dialect).join("history.toml")
}

pub fn history<K: DatabaseKind>(kind: K, dialect: Dialect) -> Result<History, String> {
    History::load_or_default(history_path(kind, dialect)).map_err(|e| e.to_string())
}

/// The schema the last migration leaves, or an empty one before the first.
pub fn last_snapshot<K: DatabaseKind>(kind: K, dialect: Dialect) -> Result<db::Schema, String> {
    let history = history(kind, dialect)?;
    let Some(last) = history.entries().last() else {
        return Ok(db::Schema::default());
    };
    let path = dir(kind, dialect)
        .join("snapshots")
        .join(&last.snapshot_name);
    Snapshot::load(&path)
        .map(|snapshot| snapshot.schema)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))
}

/// The schema `kind`'s models make on `dialect` today.
pub fn model_schema<K: DatabaseKind>(kind: K, dialect: Dialect) -> Result<db::Schema, String> {
    crate::open::schema(kind, dialect)
        .map(|schema| schema.db)
        .map_err(|e| format!("The {} models do not build: {e}", kind.name()))
}

/// The SQL that would take the last snapshot to the models, if they differ.
pub fn pending_sql<K: DatabaseKind>(kind: K, dialect: Dialect) -> Result<Option<String>, String> {
    Ok(diff_models(kind, dialect)?.map(|(sql, _)| sql))
}

fn diff_models<K: DatabaseKind>(
    kind: K,
    dialect: Dialect,
) -> Result<Option<(String, Snapshot)>, String> {
    let previous = last_snapshot(kind, dialect)?;
    let next = model_schema(kind, dialect)?;
    Ok(toasty::migration::generate(
        dialect.capability(),
        &previous,
        &next,
        &diff::RenameHints::new(),
    )
    .map(|generated| {
        let db::Migration::Sql(sql) = generated.migration;
        (sql, generated.snapshot)
    }))
}

/// Writes the next migration of `kind` for every dialect, named
/// `NNNN_<name>.sql`, with its snapshot and history entry. Returns the SQL
/// files written; empty when the models match the last snapshots. With
/// `reset`, earlier migrations are removed first and the new ones start from
/// an empty schema: only for a kind whose migrations have never shipped.
pub fn generate<K: DatabaseKind>(kind: K, name: &str, reset: bool) -> Result<Vec<PathBuf>, String> {
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !valid {
        return Err(format!(
            "Migration names use lowercase letters, digits and _: {name}"
        ));
    }
    let mut written = Vec::new();
    for dialect in Dialect::ALL {
        if reset {
            remove_all(kind, dialect)?;
        }
        if let Some(path) = generate_one(kind, dialect, name)? {
            written.push(path);
        }
    }
    Ok(written)
}

fn remove_all<K: DatabaseKind>(kind: K, dialect: Dialect) -> Result<(), String> {
    let dir = dir(kind, dialect);
    for entry in history(kind, dialect)?.entries() {
        for file in [
            dir.join("migrations").join(&entry.name),
            dir.join("snapshots").join(&entry.snapshot_name),
        ] {
            if file.exists() {
                std::fs::remove_file(file).map_err(|e| e.to_string())?;
            }
        }
    }
    History::new()
        .save(history_path(kind, dialect))
        .map_err(|e| e.to_string())
}

fn generate_one<K: DatabaseKind>(
    kind: K,
    dialect: Dialect,
    name: &str,
) -> Result<Option<PathBuf>, String> {
    let Some((sql, snapshot)) = diff_models(kind, dialect)? else {
        return Ok(None);
    };
    let dir = dir(kind, dialect);
    let io = |e: std::io::Error| e.to_string();
    let mut history = history(kind, dialect)?;
    let number = history.next_migration_number();
    let file_name = format!("{number:04}_{name}.sql");
    let snapshot_name = format!("{number:04}_snapshot.toml");
    std::fs::create_dir_all(dir.join("migrations")).map_err(io)?;
    std::fs::create_dir_all(dir.join("snapshots")).map_err(io)?;
    let sql_path = dir.join("migrations").join(&file_name);
    std::fs::write(&sql_path, format!("{sql}\n")).map_err(io)?;
    snapshot
        .save(dir.join("snapshots").join(&snapshot_name))
        .map_err(|e| e.to_string())?;
    history.add_entry(HistoryEntry {
        // Both databases keep the id as a signed 64-bit integer.
        id: rand::random::<u64>() >> 1,
        name: file_name,
        snapshot_name,
        checksum: None,
    });
    history
        .save(history_path(kind, dialect))
        .map_err(|e| e.to_string())?;
    Ok(Some(sql_path))
}
