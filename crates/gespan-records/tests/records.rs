//! `LocalRecords` behaves the same on SQLite and on Postgres.
//!
//! SQLite always runs. Postgres runs when `GESPAN_TEST_PG` names a server
//! the test may create databases on, such as
//! `postgresql://postgres:postgres@localhost/postgres`.
use gespan_records::timeline::{EntryKind, NewEntry};
use gespan_records::{Error, LocalRecords, Records};

async fn each_database() -> Vec<(String, LocalRecords)> {
    let mut all = vec![(
        "sqlite".to_string(),
        LocalRecords::open("sqlite::memory:").await.unwrap(),
    )];
    if let Ok(admin) = std::env::var("GESPAN_TEST_PG") {
        all.push(("postgres".into(), fresh_postgres(&admin).await));
    }
    all
}

/// A new, empty Postgres database for one test.
async fn fresh_postgres(admin: &str) -> LocalRecords {
    let name = format!("records_test_{}", uuid_suffix());
    let mut db = toasty::Db::builder().connect(admin).await.unwrap();
    // Creating a database is not a statement on any Gespan table.
    toasty::sql::statement(format!("CREATE DATABASE {name}"))
        .exec(&mut db)
        .await
        .unwrap();
    let base = admin.rsplit_once('/').unwrap().0;
    LocalRecords::open(&format!("{base}/{name}")).await.unwrap()
}

fn uuid_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{nanos}_{}", std::process::id())
}

fn entry(card: &str, kind: EntryKind, body: &str, at: i64) -> NewEntry {
    NewEntry {
        card: card.into(),
        kind,
        author: "asha".into(),
        body: body.into(),
        at,
    }
}

#[tokio::test]
async fn a_timeline_reads_back_oldest_first_and_only_its_card() {
    for (name, records) in each_database().await {
        records
            .append(entry("c1", EntryKind::Note, "second", 20))
            .await
            .unwrap();
        records
            .append(entry("c1", EntryKind::Chat, "first", 10))
            .await
            .unwrap();
        records
            .append(entry("c2", EntryKind::Decision, "other", 15))
            .await
            .unwrap();
        let timeline = records.timeline("c1").await.unwrap();
        let bodies: Vec<_> = timeline.iter().map(|e| e.body.as_str()).collect();
        assert_eq!(bodies, ["first", "second"], "{name}");
        assert_eq!(timeline[0].kind, EntryKind::Chat, "{name}");
    }
}

#[tokio::test]
async fn a_card_has_one_session_with_one_admin() {
    for (name, records) in each_database().await {
        let session = records.open_session("c1", "asha", 5).await.unwrap();
        assert_eq!(session.admin, "asha", "{name}");
        assert_eq!(session.revision, 1, "{name}");
        let again = records.open_session("c1", "ben", 6).await;
        assert!(matches!(again, Err(Error::SessionExists(_))), "{name}");
        let found = records.session_for("c1").await.unwrap();
        assert_eq!(found, Some(session), "{name}");
        assert_eq!(records.session_for("c9").await.unwrap(), None, "{name}");
    }
}

#[tokio::test]
async fn members_are_added_once_and_listed_sorted() {
    for (name, records) in each_database().await {
        let session = records.open_session("c1", "asha", 5).await.unwrap();
        records.add_member(&session.id, "ben").await.unwrap();
        records.add_member(&session.id, "ava").await.unwrap();
        records.add_member(&session.id, "ben").await.unwrap();
        let members = records.members(&session.id).await.unwrap();
        assert_eq!(members, ["ava", "ben"], "{name}");
        let missing = records.add_member("no-such-session", "ben").await;
        assert!(matches!(missing, Err(Error::NotFound(_))), "{name}");
    }
}

#[tokio::test]
async fn changing_the_admin_needs_the_current_revision() {
    for (name, records) in each_database().await {
        let session = records.open_session("c1", "asha", 5).await.unwrap();
        let moved = records.set_admin(&session.id, "ben", 1).await.unwrap();
        assert_eq!((moved.admin.as_str(), moved.revision), ("ben", 2), "{name}");
        let stale = records.set_admin(&session.id, "ava", 1).await;
        assert!(
            matches!(
                stale,
                Err(Error::Conflict {
                    expected: 1,
                    actual: 2
                })
            ),
            "{name}: {stale:?}"
        );
        let now = records.session_for("c1").await.unwrap().unwrap();
        assert_eq!(now.admin, "ben", "{name}");
    }
}
