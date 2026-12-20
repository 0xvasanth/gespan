//! The records models and their migrations agree, for every dialect.
use gespan_orm::{migrations, DatabaseKind};
use gespan_records::{Dialect, RecordsKind};

#[test]
fn models_match_the_last_migration_in_every_dialect() {
    for dialect in Dialect::ALL {
        let pending = migrations::pending_sql(RecordsKind, dialect).unwrap();
        assert!(
            pending.is_none(),
            "The records models changed with no {} migration. Run \
             `cargo run -p gespan-records --bin records-migrate -- <name>`. Pending:\n{}",
            dialect.name(),
            pending.unwrap_or_default()
        );
        let on_disk: Vec<_> = migrations::history(RecordsKind, dialect)
            .unwrap()
            .entries()
            .iter()
            .map(|e| (e.id, e.name.clone()))
            .collect();
        let embedded: Vec<_> = RecordsKind
            .migrations(dialect)
            .migrations()
            .iter()
            .map(|m| (m.id(), m.name().to_owned()))
            .collect();
        assert_eq!(
            embedded,
            on_disk,
            "{} migrations are embedded",
            dialect.name()
        );
    }
}

#[test]
fn both_dialects_have_the_same_migrations() {
    let names = |dialect| -> Vec<String> {
        migrations::history(RecordsKind, dialect)
            .unwrap()
            .entries()
            .iter()
            .map(|e| e.name.clone())
            .collect()
    };
    assert_eq!(names(Dialect::Sqlite), names(Dialect::Postgres));
}
