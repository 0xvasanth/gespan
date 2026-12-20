//! A typed round trip on Postgres with models shaped like gespan-core's:
//! a text key, an auto id, optional columns, i64 times, bools, composite
//! indexes and a unique field (core uses no Toasty relations). Core's own models are
//! crate-private, so these mirror `MyTask` and `TaskDecision`.
use std::fmt::Write as _;
use toasty::Db;

#[derive(Debug, toasty::Model)]
#[table = "my_tasks"]
#[index(name = "my_tasks_closed_idx", status, closed_at)]
struct MyTask {
    #[key]
    key: String,
    project: String,
    headline: String,
    request_json: String,
    asked_at: i64,
    status: String,
    answer: Option<String>,
    closed_at: Option<i64>,
    #[index]
    decision_id: Option<i64>,
}

#[derive(Debug, toasty::Model)]
#[table = "task_decisions"]
#[index(name = "task_decisions_scope_status_idx", scope, status)]
struct TaskDecision {
    #[key]
    #[auto]
    id: i64,
    project: String,
    statement: String,
    scope: String,
    status: String,
    pinned: bool,
    created_at: i64,
    archived_at: Option<i64>,
}

#[derive(Debug, toasty::Model)]
#[table = "decision_flags"]
struct DecisionFlag {
    #[key]
    #[auto]
    id: i64,
    #[index]
    decision_id: i64,
    #[unique]
    fingerprint: String,
    reason: String,
}

pub async fn run(url: &str) -> String {
    let mut out = String::new();
    match steps(url, &mut out).await {
        Ok(()) => out.push_str("\nAll steps passed.\n"),
        Err(e) => writeln!(out, "\nFailed: {e}").unwrap(),
    }
    out
}

async fn steps(url: &str, out: &mut String) -> toasty::Result<()> {
    let driver = toasty_driver_postgresql::PostgreSQL::new(url)?;
    let mut db: Db = Db::builder()
        .models(toasty::models!(MyTask, TaskDecision, DecisionFlag))
        .build(driver)
        .await?;
    db.push_schema().await?;
    out.push_str("- push_schema created 3 tables\n");

    let decision = TaskDecision::create()
        .project("gespan")
        .statement("Use Toasty for every table")
        .scope("repo:gespan")
        .status("active")
        .pinned(true)
        .created_at(1_766_000_000_000)
        .exec(&mut db)
        .await?;
    writeln!(out, "- create with an auto id gave id {}", decision.id).unwrap();

    MyTask::create()
        .key("t1")
        .project("gespan")
        .headline("Pick a server language")
        .request_json(r#"{"q":"Rust or Node?"}"#)
        .asked_at(1_766_000_000_001)
        .status("open")
        .exec(&mut db)
        .await?;
    let mut task = MyTask::get_by_key(&mut db, "t1").await?;
    task.update()
        .status("answered")
        .answer(Some("Rust".to_string()))
        .closed_at(Some(1_766_000_000_002))
        .decision_id(Some(decision.id))
        .exec(&mut db)
        .await?;
    let answered = MyTask::filter_by_decision_id(Some(decision.id))
        .exec(&mut db)
        .await?;
    writeln!(out, "- update + filter on an optional indexed column: {} row", answered.len()).unwrap();

    DecisionFlag::create()
        .decision_id(decision.id)
        .fingerprint("abc")
        .reason("anchor moved")
        .exec(&mut db)
        .await?;
    let duplicate = DecisionFlag::create()
        .decision_id(decision.id)
        .fingerprint("abc")
        .reason("again")
        .exec(&mut db)
        .await;
    writeln!(out, "- unique field refuses a duplicate: {}", duplicate.is_err()).unwrap();
    let flags = DecisionFlag::filter_by_decision_id(decision.id).exec(&mut db).await?;
    writeln!(out, "- indexed filter read back {} flag", flags.len()).unwrap();

    let in_scope = TaskDecision::filter_by_scope_and_status("repo:gespan", "active")
        .exec(&mut db)
        .await?;
    writeln!(out, "- composite index filter: {} decision", in_scope.len()).unwrap();

    let tx_result: toasty::Result<()> = async {
        let mut tx = db.transaction().await?;
        MyTask::create()
            .key("t2")
            .project("gespan")
            .headline("rolled back")
            .request_json("{}")
            .asked_at(1)
            .status("open")
            .exec(&mut tx)
            .await?;
        tx.rollback().await?;
        Ok(())
    }
    .await;
    tx_result?;
    let gone = MyTask::filter_by_key("t2").exec(&mut db).await?.is_empty();
    writeln!(out, "- a rolled-back transaction left no row: {gone}").unwrap();

    let count = toasty::sql::statement("SELECT count(*) FROM my_tasks WHERE status = $1")
        .bind("answered")
        .exec(&mut db)
        .await;
    writeln!(out, "- raw toasty::sql with $1 placeholders: {}", match count {
        Ok(_) => "ran".to_string(),
        Err(e) => format!("failed ({e})"),
    })
    .unwrap();
    let qmark = toasty::sql::statement("SELECT count(*) FROM my_tasks WHERE status = ?1")
        .bind("answered")
        .exec(&mut db)
        .await;
    writeln!(out, "- raw toasty::sql with ?1 placeholders (core's style): {}", match qmark {
        Ok(_) => "ran".to_string(),
        Err(e) => format!("failed ({e})"),
    })
    .unwrap();
    Ok(())
}
