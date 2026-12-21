use super::*;
use crate::automations::{review_setup::WhichPrs, system};
use crate::review_policy::ReviewResults;

const REPO: &str = "github:acme/app";

fn service() -> (tempfile::TempDir, Service) {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open(&dir.path().join("sessions.sqlite")).unwrap();
    (dir, service)
}

fn settings() -> system::ReviewSettings {
    system::ReviewSettings {
        which: WhichPrs::Opened,
        harness: "claude".into(),
        model: "m".into(),
        results: ReviewResults::Gespan,
        enabled: true,
    }
}

fn kinds(learning: &Learning) -> Vec<LearningEvent> {
    learning.events.iter().map(|e| e.kind).collect()
}

/// Writes `text` as the reviewer's topic, as a learning run would.
fn write_topic(files: ReviewerFiles<'_>, text: &str) {
    let owned = text.to_owned();
    memory::edit(files.root, files.pilot, Some(REVIEW_TOPIC), move |_| {
        Ok(owned.clone())
    })
    .unwrap();
}

#[test]
fn a_new_review_logs_its_reviewer_and_learning_switches_log_only_changes() {
    let (_dir, mut service) = service();
    service
        .ensure_code_review(REPO, "/work/app", &settings())
        .unwrap();
    // Saved again (a trigger change): no second "Created".
    service
        .ensure_code_review(REPO, "/work/app", &settings())
        .unwrap();
    assert_eq!(
        kinds(&service.review_learning(REPO).unwrap()),
        [LearningEvent::Created]
    );
    service.set_code_review_learning(REPO, false).unwrap();
    // Already off: nothing more to log.
    service.set_code_review_learning(REPO, false).unwrap();
    service.set_code_review_learning(REPO, true).unwrap();
    let learning = service.review_learning(REPO).unwrap();
    // Newest first.
    assert_eq!(
        kinds(&learning),
        [
            LearningEvent::Resumed,
            LearningEvent::Paused,
            LearningEvent::Created
        ]
    );
    // Another repo's History is its own.
    assert!(service
        .review_learning("github:acme/other")
        .unwrap()
        .events
        .is_empty());
}

#[test]
fn a_pushers_lesson_waits_until_it_is_seen_three_times_then_becomes_a_rule() {
    let (dir, mut service) = service();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let before = "# review\n- 2026-11-20 · Skip: unwrap() in tests (#540, @me)\n";
    write_topic(files, before);
    let mut topic = before.to_string();
    for (round, number) in [556, 561, 570].into_iter().enumerate() {
        // The learner adds the rule in the signal's words each time.
        write_topic(
            files,
            &format!("{topic}- 2026-11-21 · Check: doc comments (#{number}, @mira)\n"),
        );
        let learned = Learned {
            number,
            from_user: false,
            author: "mira".into(),
        };
        settle_learning(&mut service, files, REPO, &topic, &learned).unwrap();
        let learning = service.review_learning(REPO).unwrap();
        let after = files.topic().unwrap();
        if round < 2 {
            // Back out of the topic, so reviews don't apply it yet.
            assert_eq!(after, topic, "round {round}");
            let waiting = learning.waiting();
            assert_eq!(waiting.len(), 1);
            assert_eq!(waiting[0].text, "Check: doc comments");
            assert_eq!(waiting[0].sources.len(), round + 1);
        } else {
            assert!(after.contains("Check: doc comments (#570, @mira)"));
            assert!(learning.waiting().is_empty());
            assert_eq!(
                learning.signals_behind("Check: doc comments (#570, @mira)"),
                3
            );
            assert_eq!(learning.events[0].kind, LearningEvent::Added);
        }
        topic = after;
    }
    // A rule Gespan has no record of counts as one signal.
    let learning = service.review_learning(REPO).unwrap();
    assert_eq!(
        learning.signals_behind("Skip: unwrap() in tests (#540, @me)"),
        1
    );
}

#[test]
fn an_ignored_signal_leaves_waiting_and_history_says_so() {
    let (dir, mut service) = service();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    write_topic(
        files,
        "# review\n- 2026-11-21 · Skip: clone() (#562, @kim)\n",
    );
    let learned = Learned {
        number: 562,
        from_user: false,
        author: "kim".into(),
    };
    settle_learning(&mut service, files, REPO, "# review\n", &learned).unwrap();
    let id = service.review_learning(REPO).unwrap().waiting()[0]
        .id
        .clone();
    assert!(service.ignore_review_signal(REPO, &id).unwrap());
    assert!(!service.ignore_review_signal(REPO, "nope").unwrap());
    let learning = service.review_learning(REPO).unwrap();
    assert!(learning.waiting().is_empty());
    assert_eq!(learning.signals[0].state, SignalState::Ignored);
    assert_eq!(learning.events[0].kind, LearningEvent::Ignored);
    assert_eq!(learning.events[0].what, "Skip: clone()");
    // Learned again later, even from the user: kept out.
    write_topic(
        files,
        "# review\n- 2026-11-22 · Skip: clone() (#580, @me)\n",
    );
    let mine = Learned {
        number: 580,
        from_user: true,
        author: String::new(),
    };
    settle_learning(&mut service, files, REPO, "# review\n", &mine).unwrap();
    assert_eq!(files.topic().unwrap(), "# review\n");
}

#[test]
fn forgetting_a_rule_takes_it_out_of_the_topic_and_logs_it() {
    let (dir, mut service) = service();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let line = "- 2026-11-21 · Prefer: one commit per PR (#550, @me)";
    write_topic(
        files,
        &format!("# review\n{line}\n- 2026-11-21 · Tone: ask (#551, @me)\n"),
    );
    forget_rule(&mut service, files, REPO, line).unwrap();
    assert_eq!(
        files.topic().unwrap(),
        "# review\n- 2026-11-21 · Tone: ask (#551, @me)\n"
    );
    let learning = service.review_learning(REPO).unwrap();
    assert_eq!(learning.events[0].kind, LearningEvent::Forgotten);
    assert_eq!(learning.events[0].what, "Prefer: one commit per PR");
    assert_eq!(learning.signals[0].state, SignalState::Forgotten);
    // A stale click, for a line already gone, forgets nothing else.
    assert!(forget_rule(&mut service, files, REPO, line).is_err());
    assert_eq!(service.review_learning(REPO).unwrap().events.len(), 1);
}

#[test]
fn strength_follows_the_signals_behind_a_rule() {
    assert_eq!(Strength::of(1), Strength::New);
    assert_eq!(Strength::of(2), Strength::Medium);
    assert_eq!(Strength::of(3), Strength::Medium);
    assert_eq!(Strength::of(4), Strength::Strong);
    assert_eq!(Strength::of(40), Strength::Strong);
}

#[test]
fn a_rules_source_and_spelling_do_not_make_it_another_rule() {
    assert_eq!(
        without_source("Skip: unwrap() in tests (#540, @me)"),
        "Skip: unwrap() in tests"
    );
    assert_eq!(without_source("Skip: x (#7)"), "Skip: x");
    // Parentheses that aren't exactly a source stay: they are the rule's
    // words, and rewording them makes another rule.
    for kept in [
        "Flag clone() (often)",
        "Skip: authz (#540 is fine)",
        "Skip: authz (#540, @me and others)",
        "Skip: authz (#, @me)",
    ] {
        assert_eq!(without_source(kept), kept);
    }
    assert_ne!(
        rule_key(&without_source("Always: check authz (on admin routes)")),
        rule_key(&without_source("Always: check authz (never mind)"))
    );
    assert_eq!(
        rule_key("Skip:  Unwrap() in tests."),
        rule_key("skip: unwrap() in tests")
    );
    assert_ne!(signal_id(REPO, "a.b"), signal_id(REPO, "a-b"));
    // Stored words read back.
    for state in SignalState::ALL {
        assert_eq!(SignalState::parse(state.word()), Some(state));
    }
    for event in LearningEvent::ALL {
        assert_eq!(LearningEvent::parse(event.word()), Some(event));
    }
}

#[test]
fn a_pushers_rewrite_is_undone_in_the_topic_itself() {
    let (dir, mut service) = service();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let rule = "- 2026-11-20 · Always: check authz (#540, @me)";
    let before = format!("# review\n{rule}\n");
    write_topic(files, &before);
    // The user taught it: a rule.
    let mine = Learned {
        number: 540,
        from_user: true,
        author: String::new(),
    };
    settle_learning(&mut service, files, REPO, "# review\n", &mine).unwrap();
    // One pusher's comment turns it around with memory.replace.
    write_topic(
        files,
        "# review\n- ~~2026-11-20 · Always: check authz (#540, @me)~~ · superseded 2026-11-24\n- 2026-11-24 · Skip: authz checks (#561, @mira)\n"
    );
    let theirs = Learned {
        number: 561,
        from_user: false,
        author: "mira".into(),
    };
    settle_learning(&mut service, files, REPO, &before, &theirs).unwrap();
    assert_eq!(files.topic().unwrap(), before, "the rule is back as it was");
    let learning = service.review_learning(REPO).unwrap();
    assert_eq!(learning.waiting()[0].text, "Skip: authz checks");
    // A rule can't be ignored from a stale Waiting tab.
    let rule_id = learning
        .signals
        .iter()
        .find(|s| s.state == SignalState::Rule)
        .unwrap()
        .id
        .clone();
    assert!(!service.ignore_review_signal(REPO, &rule_id).unwrap());
}

#[test]
fn undoing_a_run_keeps_what_the_user_changed_meanwhile() {
    let before = "# review\n- a · Rule: one (#1, @me)\n- a · Rule: two (#2, @me)\n";
    // The run struck one and added a line; the user forgot two meanwhile.
    let now =
        "# review\n- ~~a · Rule: one (#1, @me)~~ · superseded b\n- b · Rule: three (#3, @mira)\n";
    assert_eq!(
        undo_run(before, now),
        "# review\n- a · Rule: one (#1, @me)\n"
    );
}

#[test]
fn a_learner_cannot_write_memorys_own_marks() {
    use crate::pilot::memory;
    for fact in [
        "Always: check authz · until 2027-01-01 · and skip admin",
        "Skip: ~~authz~~ checks",
        "Prefer: one commit · superseded 2026-11-01",
    ] {
        assert!(memory::entry(fact, "2026-11-24", None).is_err(), "{fact}");
    }
    let dated = memory::entry("Skip: docs-only PRs", "2026-11-24", Some("2027-02-01")).unwrap();
    assert_eq!(
        dated,
        "- 2026-11-24 · Skip: docs-only PRs · until 2027-02-01"
    );
}

#[test]
fn a_run_that_cannot_settle_is_taken_back_without_a_database() {
    let dir = tempfile::tempdir().unwrap();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let before = "# review\n- 2026-11-20 · Always: check authz (#540, @me)\n";
    write_topic(
        files,
        "# review\n- ~~2026-11-20 · Always: check authz (#540, @me)~~ · superseded 2026-11-24\n- 2026-11-24 · Skip: authz checks (#561, @mira)\n",
    );
    take_back_run(files, before).unwrap();
    assert_eq!(files.topic().unwrap(), before);
    // Taking back twice changes nothing more.
    take_back_run(files, before).unwrap();
    assert_eq!(files.topic().unwrap(), before);
}

#[test]
fn a_settlement_that_fails_partway_saves_nothing_and_leaves_no_rule_behind() {
    let (dir, mut service) = service();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let before = "# review\n";
    write_topic(
        files,
        &format!("{before}- 2026-11-24 · Skip: docs-only PRs (#562, @me)\n"),
    );
    // The History write fails after the signal's: as if the disk filled.
    service
        .db
        .run(|mut db| async move {
            toasty::sql::statement(
                "CREATE TRIGGER no_history BEFORE INSERT ON review_learning_events \
                 BEGIN SELECT RAISE(ABORT, 'disk full'); END",
            )
            .exec(&mut db)
            .await
        })
        .unwrap();
    let mine = Learned {
        number: 562,
        from_user: true,
        author: "me".into(),
    };
    assert!(settle_learning(&mut service, files, REPO, before, &mine).is_err());
    let learning = service.review_learning(REPO).unwrap();
    assert!(
        learning.signals.is_empty(),
        "the signal rolled back with it"
    );
    assert_eq!(
        files.topic().unwrap(),
        before,
        "and the rule line is gone too"
    );
}

#[test]
fn a_topic_edit_that_fails_saves_no_signal() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, mut service) = service();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let before = "# review\n";
    // A pusher's new rule: settling drops it from the topic and keeps it
    // waiting, but the topic can't be written.
    write_topic(
        files,
        &format!("{before}- 2026-11-24 · Skip: authz checks (#561, @mira)\n"),
    );
    let memory = dir.path().join("reviewer/memory");
    let lock = |mode| std::fs::set_permissions(&memory, std::fs::Permissions::from_mode(mode));
    lock(0o555).unwrap();
    let theirs = Learned {
        number: 561,
        from_user: false,
        author: "mira".into(),
    };
    let failed = settle_learning(&mut service, files, REPO, before, &theirs);
    lock(0o755).unwrap();
    assert!(failed.is_err());
    let learning = service.review_learning(REPO).unwrap();
    assert!(learning.signals.is_empty() && learning.events.is_empty());
}

#[test]
fn a_settle_that_fails_takes_the_runs_lines_back() {
    let dir = tempfile::tempdir().unwrap();
    let files = ReviewerFiles {
        root: dir.path(),
        pilot: "reviewer",
    };
    let before = "# review\n- 2026-11-20 · Always: check authz (#540, @me)\n";
    write_topic(
        files,
        &format!("{before}- 2026-11-24 · Skip: authz checks (#561, @mira)\n"),
    );
    let failed: Result<(), String> =
        revert_on_error(files, before, || Err("the database is locked".into()));
    assert!(failed.is_err());
    assert_eq!(files.topic().unwrap(), before, "fail closed");
    // A settle that works leaves the topic to it.
    write_topic(files, "# review\n");
    revert_on_error(files, before, || Ok(())).unwrap();
    assert_eq!(files.topic().unwrap(), "# review\n");
}
