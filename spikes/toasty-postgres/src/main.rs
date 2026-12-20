//! F2 spike: do gespan-core's Toasty models open on Postgres?
//!
//! For every database kind it builds the models' schema for Postgres,
//! renders the migration Toasty would write from an empty database, applies
//! it to a fresh Postgres database, then runs each kind's SQLite-only
//! constraints there to see which carry over. A small model shaped like
//! core's (text keys, auto ids, optional columns, i64 times, indexes) then
//! does a typed round trip on Postgres.
//!
//! Needs a Postgres it may create databases in:
//! `GESPAN_SPIKE_PG=postgresql://postgres:postgres@localhost/postgres`.
use gespan_core::orm::Kind;
use std::fmt::Write as _;
use toasty::schema::{db, diff};

#[tokio::main]
async fn main() {
    let admin = std::env::var("GESPAN_SPIKE_PG")
        .unwrap_or_else(|_| "postgresql://postgres:postgres@localhost/postgres".into());
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("results");
    std::fs::create_dir_all(&out).unwrap();
    let mut report = String::from("# Kinds on Postgres\n\n");
    report.push_str("| Kind | Tables | DDL statements | Applied | Constraints | Constraints that ran |\n");
    report.push_str("| --- | --- | --- | --- | --- | --- |\n");
    let mut failures = String::new();
    for kind in Kind::ALL {
        let sql = postgres_ddl(kind);
        std::fs::write(out.join(format!("{}.sql", kind.name())), &sql).unwrap();
        let url = fresh_database(&admin, &format!("spike_{}", kind.name())).await;
        let (client, conn) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
            .await
            .unwrap();
        tokio::spawn(conn);
        let statements = split(&sql);
        let mut applied = 0;
        for statement in &statements {
            match client.batch_execute(statement).await {
                Ok(()) => applied += 1,
                Err(e) => writeln!(failures, "- {} DDL: `{}`: {e}", kind.name(), first_line(statement)).unwrap(),
            }
        }
        let constraints = kind.constraints();
        let mut ran = 0;
        for statement in constraints {
            match client.batch_execute(statement).await {
                Ok(()) => ran += 1,
                Err(e) => writeln!(
                    failures,
                    "- {} constraint `{}`: {}",
                    kind.name(),
                    first_line(statement),
                    e.as_db_error().map(|d| d.message().to_string()).unwrap_or(e.to_string())
                )
                .unwrap(),
            }
        }
        let tables = schema(kind).tables.len();
        writeln!(
            report,
            "| {} | {tables} | {} | {applied} | {} | {ran} |",
            kind.name(),
            statements.len(),
            constraints.len()
        )
        .unwrap();
    }
    report.push_str("\n## Failures\n\n");
    report.push_str(if failures.is_empty() { "None.\n" } else { &failures });
    report.push_str("\n## Typed round trip\n\n");
    let url = fresh_database(&admin, "spike_round_trip").await;
    report.push_str(&round_trip::run(&url).await);
    std::fs::write(out.join("report.md"), &report).unwrap();
    println!("{report}");
}

fn schema(kind: Kind) -> db::Schema {
    let app = toasty_core::schema::app::Schema::from_macro(kind.models()).unwrap();
    toasty_core::schema::Builder::default()
        .build(app, &toasty::db::Capability::POSTGRESQL)
        .unwrap()
        .db
}

/// The SQL Toasty's migration generator writes for `kind` on Postgres,
/// from an empty database.
fn postgres_ddl(kind: Kind) -> String {
    let generated = toasty::migration::generate(
        &toasty::db::Capability::POSTGRESQL,
        &db::Schema::default(),
        &schema(kind),
        &diff::RenameHints::new(),
    )
    .expect("a kind with models makes a migration");
    let db::Migration::Sql(sql) = generated.migration;
    sql
}

/// Toasty separates migration statements with a breakpoint comment.
fn split(sql: &str) -> Vec<String> {
    sql.split("-- #[toasty::breakpoint]")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn first_line(sql: &str) -> String {
    let line = sql.trim().lines().next().unwrap_or_default();
    line.chars().take(90).collect()
}

/// Drops and recreates `name`, returning its URL.
async fn fresh_database(admin: &str, name: &str) -> String {
    let (client, conn) = tokio_postgres::connect(admin, tokio_postgres::NoTls)
        .await
        .expect("the admin database is reachable");
    tokio::spawn(conn);
    client
        .batch_execute(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
        .await
        .unwrap();
    client
        .batch_execute(&format!("CREATE DATABASE {name}"))
        .await
        .unwrap();
    let base = admin.rsplit_once('/').unwrap().0;
    format!("{base}/{name}")
}

mod round_trip;
