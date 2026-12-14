use super::*;
use gespan_core::orchestration::Task;
use gespan_core::orchestration::run::Status;
use gpui::TestAppContext;
use serde_json::json;
#[gpui::test]
fn the_sidebar_lists_each_tasks_own_harness_and_model(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&lead].update(cx, |v, cx| {
                v.install_transfer(
                    Settings {
                        model: Some("lead-model".into()),
                        ..Settings::default()
                    },
                    None,
                    cx,
                )
            });
            let task = |id: &str, file: &str| Task {
                id: id.into(),
                title: id.into(),
                prompt: "Work".into(),
                files: vec![file.into()],
                depends_on: Vec::new(),
                harness: None,
                model: None,
                model_settings: Default::default(),
            };
            let mut own = task("own", "src");
            own.harness = Some("codex".into());
            own.model = Some("gpt-6".into());
            shell.start_orchestration(
                lead,
                Plan {
                    title: "Review".into(),
                    summary: String::new(),
                    tasks: vec![own, task("inherits", "docs")],
                    max_workers: orchestration::MAX_WORKERS,
                },
                cx,
            );
            let provider = shell.sessions[&lead].read(cx).summary.provider.clone();
            let tasks = &shell.orchestration_summaries[&lead].tasks;
            assert_eq!(tasks[0].provider, "codex");
            assert_eq!(tasks[0].model.as_deref(), Some("gpt-6"));
            assert_eq!(tasks[1].provider, provider);
            assert_eq!(tasks[1].model.as_deref(), Some("lead-model"));
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
}
fn control(
    lead: i64,
    request: &str,
    action: &str,
    input: Value,
) -> (Call, std::sync::mpsc::Receiver<Result<Value, String>>) {
    let (reply, result) = std::sync::mpsc::channel();
    (
        Call {
            session: lead,
            request_id: request.into(),
            action: action.into(),
            input,
            reply,
        },
        result,
    )
}
fn start_one(shell: &mut Shell, lead: i64, cx: &mut Context<Shell>) {
    shell.sessions[&lead].update(cx, |v, cx| {
        v.install_transfer(Settings::default(), None, cx)
    });
    shell.start_orchestration(
        lead,
        Plan {
            title: "Review".into(),
            summary: String::new(),
            tasks: vec![Task {
                id: "a".into(),
                title: "A".into(),
                prompt: "Work".into(),
                files: vec!["src".into()],
                depends_on: Vec::new(),
                harness: None,
                model: None,
                model_settings: Default::default(),
            }],
            max_workers: 1,
        },
        cx,
    );
}
fn repository() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .current_dir(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-b", "main"]);
    git(&["config", "user.email", "fixture@example.invalid"]);
    git(&["config", "user.name", "Fixture"]);
    // A machine's global signing setup must not break the fixture commit.
    git(&["config", "commit.gpgsign", "false"]);
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/a.txt"), "a\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "Initial"]);
    let root = dir.path().to_string_lossy().into_owned();
    (dir, root)
}
/// A run in `root` whose one task finished in `workspace`.
fn completed_run(shell: &mut Shell, lead: i64, root: &str, workspace: &Workspace, task: &str) {
    let mut run = Run::new(
        Plan {
            title: "Review".into(),
            summary: String::new(),
            tasks: vec![Task {
                id: "a".into(),
                title: "A".into(),
                prompt: "Work".into(),
                files: vec!["src".into()],
                depends_on: Vec::new(),
                harness: None,
                model: None,
                model_settings: Default::default(),
            }],
            max_workers: 1,
        },
        root.to_owned(),
        "claude".into(),
        Vec::new(),
    );
    run.tasks[0].id = task.to_owned();
    run.dispatch();
    run.set_workspace(task, Some(workspace.clone()));
    run.settle(task, Outcome::Completed, "Done", None);
    shell
        .orchestrations
        .insert(lead, Live::new(run, Settings::default()));
}
#[gpui::test]
fn review_merges_the_workers_changes_and_removes_its_worktree(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    let (_dir, root) = repository();
    let workspace = worktree::prepare(std::path::Path::new(&root), "t1")
        .unwrap()
        .unwrap();
    std::fs::write(
        std::path::Path::new(&workspace.path).join("src/a.txt"),
        "worker\n",
    )
    .unwrap();
    let result = window
        .update(cx, |shell, _, cx| {
            completed_run(shell, lead, &root, &workspace, "t1");
            let (call, result) = control(lead, "r1", "review", json!({"taskId":"t1"}));
            shell.handle_control_call(call, cx);
            result
        })
        .unwrap();
    cx.run_until_parked();
    let reply = result.try_recv().unwrap().unwrap();
    assert_eq!(reply["integrated"], true, "{reply}");
    assert_eq!(reply["cleaned"], true, "{reply}");
    assert_eq!(
        // Git may check this out with CRLF on Windows.
        std::fs::read_to_string(std::path::Path::new(&root).join("src/a.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "worker\n"
    );
    assert!(!std::path::Path::new(&workspace.path).exists());
    window
        .update(cx, |shell, _, _| {
            let task = &shell.orchestrations[&lead].run.tasks[0];
            assert!(task.accepted);
            assert_eq!(task.workspace, None);
        })
        .unwrap();
}
#[gpui::test]
fn a_review_that_cannot_merge_keeps_the_worktree_and_stays_reviewable(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    let (_dir, root) = repository();
    let workspace = worktree::prepare(std::path::Path::new(&root), "t1")
        .unwrap()
        .unwrap();
    std::fs::write(
        std::path::Path::new(&workspace.path).join("src/a.txt"),
        "worker\n",
    )
    .unwrap();
    std::fs::write(std::path::Path::new(&root).join("src/a.txt"), "lead\n").unwrap();
    let result = window
        .update(cx, |shell, _, cx| {
            completed_run(shell, lead, &root, &workspace, "t1");
            let (call, result) = control(lead, "r1", "review", json!({"taskId":"t1"}));
            shell.handle_control_call(call, cx);
            result
        })
        .unwrap();
    cx.run_until_parked();
    let error = result.try_recv().unwrap().unwrap_err();
    assert!(error.contains("the lead checkout changed"), "{error}");
    assert!(std::path::Path::new(&workspace.path).exists());
    window
        .update(cx, |shell, _, _| {
            let live = &shell.orchestrations[&lead];
            assert!(!live.run.tasks[0].accepted);
            assert!(live.integrating.is_empty(), "a retry may try again");
            assert!(live.run.requests.is_empty());
        })
        .unwrap();
}
#[gpui::test]
fn stopping_keeps_a_changed_worktree_and_removes_a_clean_one(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    let (_dir, root) = repository();
    let project = std::path::Path::new(&root);
    let changed = worktree::prepare(project, "t1").unwrap().unwrap();
    let clean = worktree::prepare(project, "t2").unwrap().unwrap();
    std::fs::write(std::path::Path::new(&changed.path).join("src/a.txt"), "w\n").unwrap();
    window
        .update(cx, |shell, _, cx| {
            completed_run(shell, lead, &root, &changed, "t1");
            let live = shell.orchestrations.get_mut(&lead).unwrap();
            let mut second = live.run.tasks[0].clone();
            second.id = "t2".into();
            second.workspace = Some(clean.clone());
            live.run.tasks.push(second);
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
    assert!(
        std::path::Path::new(&changed.path).exists(),
        "Nobody reviewed these changes"
    );
    assert!(!std::path::Path::new(&clean.path).exists());
    window
        .update(cx, |shell, _, _| {
            let tasks = &shell.orchestrations[&lead].run.tasks;
            assert!(tasks[0].workspace.is_some());
            assert_eq!(tasks[1].workspace, None);
        })
        .unwrap();
}
#[gpui::test]
fn a_saved_run_pauses_on_restart_and_resumes_on_the_users_word(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            start_one(shell, lead, cx);
            let live = shell.orchestrations.get_mut(&lead).unwrap();
            let state = serde_json::to_string(&live.run).unwrap();
            shell.orchestrations.clear();
            locked(&shell.store)
                .unwrap()
                .save_orchestration_run(lead, &state)
                .unwrap();
            shell.restore_orchestrations(cx);
            let run = &shell.orchestrations[&lead].run;
            assert_eq!(run.status, RunStatus::Paused);
            assert_eq!(run.tasks[0].status, Status::Interrupted);
            assert!(shell.orchestration_summaries[&lead].paused);
            assert!(
                shell.in_live_orchestration(lead),
                "the lead must not continue on its own after the restart"
            );
            assert!(!shell.in_live_orchestration(lead + 1000));
            let view = shell.sessions[&lead].read(cx);
            assert!(
                view.orchestration_progress
                    .as_deref()
                    .unwrap()
                    .contains("Resume")
            );
            shell.sessions[&lead].update(cx, |v, _| v.busy = false);
            shell.resume_orchestration(lead, cx);
            let run = &shell.orchestrations[&lead].run;
            assert_eq!(run.status, RunStatus::Active);
            assert_eq!(run.tasks[0].status, Status::Running, "nothing else held it");
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
}
#[gpui::test]
fn an_ended_run_is_not_restored(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            start_one(shell, lead, cx);
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            shell.orchestrations.clear();
            shell.restore_orchestrations(cx);
            assert!(shell.orchestrations.is_empty());
        })
        .unwrap();
}
#[gpui::test]
fn a_session_without_a_run_has_no_control(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            let (call, result) = control(lead, "r1", "list", json!({}));
            shell.handle_control_call(call, cx);
            let error = result.try_recv().unwrap().unwrap_err();
            assert!(error.contains("No orchestration run"), "{error}");
        })
        .unwrap();
}
#[gpui::test]
fn the_lead_lists_and_cancels_through_control(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            start_one(shell, lead, cx);
            let (call, result) = control(lead, "r1", "list", json!({}));
            shell.handle_control_call(call, cx);
            let listed = result.try_recv().unwrap().unwrap();
            assert_eq!(listed["run"]["tasks"][0]["status"], "running");
            let task = listed["run"]["tasks"][0]["id"].clone();
            let (call, result) = control(lead, "r2", "cancel", json!({"taskId":task}));
            shell.handle_control_call(call, cx);
            assert_eq!(result.try_recv().unwrap().unwrap()["cancelled"], true);
            let (call, result) = control(lead, "bad/id", "list", json!({}));
            shell.handle_control_call(call, cx);
            assert!(result.try_recv().unwrap().is_err());
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
}
#[gpui::test]
fn wait_parks_until_the_run_changes(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    let result = window
        .update(cx, |shell, _, cx| {
            start_one(shell, lead, cx);
            let (call, result) = control(lead, "r1", "wait", json!({"timeoutSeconds":20}));
            shell.handle_control_call(call, cx);
            assert!(result.try_recv().is_err(), "nothing changed yet");
            let needs = shell.orchestration_needs(lead, cx);
            let live = shell.orchestrations.get_mut(&lead).unwrap();
            let task = live.run.view(&needs)["tasks"][0]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            live.run.settle(&task, Outcome::Completed, "Done", None);
            shell.schedule_orchestration(lead, cx);
            result
        })
        .unwrap();
    let view = result.try_recv().unwrap().unwrap();
    assert_eq!(view["tasks"][0]["status"], "completed");
    window
        .update(cx, |shell, _, cx| {
            // Nothing left to wait for, so the next call returns at once.
            let (call, result) = control(lead, "r2", "wait", json!({"timeoutSeconds":20}));
            shell.handle_control_call(call, cx);
            assert!(result.try_recv().unwrap().is_ok());
            let (call, result) = control(lead, "r3", "wait", json!({"timeoutSeconds":99}));
            shell.handle_control_call(call, cx);
            assert!(result.try_recv().unwrap().is_err());
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
}
#[gpui::test]
fn a_finished_run_clears_the_card_and_answers_parked_waits(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            start_one(shell, lead, cx);
            shell.sessions[&lead].update(cx, |v, _| {
                v.set_control_environment(HashMap::from([(
                    gespan_core::pilot::bridge::CONTROL_MARKER.to_owned(),
                    "7".to_owned(),
                )]))
            });
            let (call, parked) = control(lead, "r1", "wait", json!({"timeoutSeconds":20}));
            shell.handle_control_call(call, cx);
            shell.stop_orchestration(lead, cx);
            assert!(parked.try_recv().unwrap().is_ok());
            let view = shell.sessions[&lead].read(cx);
            assert!(view.orchestration_progress.is_none());
            assert!(!view.has_control_environment());
            assert!(shell.orchestration_summaries[&lead].tasks.len() == 1);
            assert!(!shell.orchestration_summaries[&lead].live);
        })
        .unwrap();
    cx.run_until_parked();
}
#[gpui::test]
fn a_plan_started_on_hold_locks_its_card_and_dispatches_nothing(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&lead].update(cx, |v, cx| {
                v.install_transfer(Settings::default(), None, cx)
            });
            cx.set_global(crate::hold::Hold(Some(gespan_core::hold::HoldState::new(
                1,
            ))));
            shell.start_orchestration(
                lead,
                Plan {
                    title: "Review".into(),
                    summary: String::new(),
                    tasks: vec![Task {
                        id: "a".into(),
                        title: "A".into(),
                        prompt: "Work".into(),
                        files: vec!["src".into()],
                        depends_on: Vec::new(),
                        harness: None,
                        model: None,
                        model_settings: Default::default(),
                    }],
                    max_workers: 1,
                },
                cx,
            );
            let run = &shell.orchestrations.get(&lead).unwrap().run;
            assert!(run.tasks[0].status == Status::Queued);
            assert_eq!(
                shell.sessions[&lead]
                    .read(cx)
                    .orchestration_progress
                    .as_deref(),
                Some("Waiting for Resume"),
                "Edits after this point would not reach the run"
            );
            cx.set_global(crate::hold::Hold(None));
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
}
#[gpui::test]
fn the_worker_count_chosen_on_the_card_limits_dispatch(cx: &mut TestAppContext) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&lead].update(cx, |v, cx| {
                v.install_transfer(Settings::default(), None, cx)
            });
            let tasks = ["src", "tests", "docs"]
                .into_iter()
                .map(|file| Task {
                    id: file.into(),
                    title: file.into(),
                    prompt: "Work".into(),
                    files: vec![file.into()],
                    depends_on: Vec::new(),
                    harness: None,
                    model: None,
                    model_settings: Default::default(),
                })
                .collect();
            shell.start_orchestration(
                lead,
                Plan {
                    title: "Review".into(),
                    summary: String::new(),
                    tasks,
                    max_workers: 2,
                },
                cx,
            );
            let run = &shell.orchestrations.get(&lead).unwrap().run;
            let starting = run
                .tasks
                .iter()
                .filter(|t| t.status == Status::Running)
                .count();
            assert_eq!(starting, 2);
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
}
#[gpui::test]
fn a_leads_workers_join_the_session_tree_under_it(cx: &mut TestAppContext) {
    use gespan_core::orchestrator::tree::{Origin, Wake};
    let (window, _, lead) = crate::shell::tests::window(cx);
    let (_dir, root) = repository();
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&lead].update(cx, |v, cx| {
                v.summary.cwd = root.clone();
                v.install_transfer(Settings::default(), None, cx)
            });
            shell.start_orchestration(
                lead,
                Plan {
                    title: "One".into(),
                    summary: String::new(),
                    tasks: vec![Task {
                        id: "only".into(),
                        title: "Only".into(),
                        prompt: "Work".into(),
                        files: vec!["src".into()],
                        depends_on: Vec::new(),
                        harness: None,
                        model: None,
                        model_settings: Default::default(),
                    }],
                    max_workers: 1,
                },
                cx,
            );
            // Stopped before the worker exists: it is made and linked,
            // but never starts an agent.
            shell.stop_orchestration(lead, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            let worker = shell.orchestrations[&lead].run.tasks[0]
                .session
                .expect("the worker was made");
            let link = shell.session_tree.link(worker).copied().expect("linked");
            assert_eq!((link.parent, link.depth), (lead, 1));
            assert_eq!(
                (link.origin, link.wake),
                (Origin::Orchestration, Wake::Never)
            );
            let stored = locked(&shell.store).unwrap().session_links().unwrap();
            assert_eq!(stored.link(worker), Some(&link));
            assert!(
                shell.orchestration_worker(worker),
                "still a worker in the UI"
            );
        })
        .unwrap();
}
#[gpui::test]
fn reviewed_dispatch_caps_workers_serializes_scopes_and_stops_before_launch(
    cx: &mut TestAppContext,
) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            shell.sessions[&lead].update(cx, |v, cx| {
                v.install_transfer(Settings::default(), None, cx)
            });
            let tasks = ["src", "src/main.rs", "tests", "docs", "examples", "scripts"]
                .into_iter()
                .enumerate()
                .map(|(ix, file)| Task {
                    id: format!("task-{ix}"),
                    title: format!("Assignment {ix}"),
                    prompt: "Inspect and report".into(),
                    files: vec![file.into()],
                    depends_on: Vec::new(),
                    harness: None,
                    model: None,
                    model_settings: Default::default(),
                })
                .collect();
            shell.start_orchestration(
                lead,
                Plan {
                    title: "Review".into(),
                    summary: String::new(),
                    tasks,
                    max_workers: orchestration::MAX_WORKERS,
                },
                cx,
            );
            let run = &shell.orchestrations.get(&lead).unwrap().run;
            assert_eq!(
                run.tasks
                    .iter()
                    .filter(|t| t.status == Status::Running)
                    .count(),
                4
            );
            assert!(
                run.tasks[1].status == Status::Queued,
                "overlapping src/main.rs waits for src"
            );
            shell.stop_orchestration(lead, cx);
            assert!(!shell.orchestrations[&lead].run.live());
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            assert!(shell.sessions.values().all(|v| !v.read(cx).busy))
        })
        .unwrap();
}

/// A two-task run whose first worker's turn ended with `outcome`: the
/// worker's task status and the dependent task's.
fn worker_ended(
    outcome: crate::runtime::outcome::TurnOutcome,
    status: &str,
    cx: &mut TestAppContext,
) -> (Status, Status) {
    let (window, _, lead) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            let task = |id: &str, depends_on: Vec<String>| Task {
                id: id.into(),
                title: id.into(),
                prompt: "Work".into(),
                files: vec![id.into()],
                depends_on,
                harness: None,
                model: None,
                model_settings: Default::default(),
            };
            let mut run = Run::new(
                Plan {
                    title: "Review".into(),
                    summary: String::new(),
                    tasks: vec![task("a", Vec::new()), task("b", vec!["a".into()])],
                    max_workers: 1,
                },
                "/missing/orchestration".into(),
                "claude".into(),
                Vec::new(),
            );
            run.dispatch();
            let summary = locked(&shell.store)
                .unwrap()
                .create("claude", "/missing/orchestration")
                .unwrap();
            let worker = summary.id;
            shell.add(summary, cx);
            // Run::new names tasks itself.
            let first = run.tasks[0].id.clone();
            run.set_session(&first, worker);
            shell
                .orchestrations
                .insert(lead, Live::new(run, Settings::default()));
            shell.sessions[&worker].update(cx, |view, _| {
                view.busy = false;
                view.set_loaded_for_test();
                view.set_status_for_test(status);
                view.last_outcome = Some(outcome);
            });
            shell.orchestration_session_changed(worker, cx);
            let tasks = &shell.orchestrations[&lead].run.tasks;
            (tasks[0].status, tasks[1].status)
        })
        .unwrap()
}

#[gpui::test]
fn a_stopped_worker_fails_its_task_and_unlocks_nothing(cx: &mut TestAppContext) {
    use crate::runtime::outcome::TurnOutcome;
    // A stopped turn leaves the status as Ready.
    let (worker, dependent) = worker_ended(TurnOutcome::Stopped, "Ready", cx);
    assert_eq!(worker, Status::Failed);
    // Nothing dispatches it: it is still waiting.
    assert_eq!(dependent, Status::Queued);
}

#[gpui::test]
fn only_a_worker_that_truly_succeeded_completes_its_task(cx: &mut TestAppContext) {
    use crate::runtime::outcome::TurnOutcome;
    assert_eq!(
        worker_ended(TurnOutcome::Succeeded, "Ready", cx).0,
        Status::Completed
    );
    let save = TurnOutcome::Failed("Saving failed: disk full".into());
    assert_eq!(
        worker_ended(save, "Saving failed: disk full", cx).0,
        Status::Failed
    );
}
