use super::*;
use gespan_core::flow::{Effect, VisitStatus, starter_flows};
use gespan_core::store::Store;
use gpui::{TestAppContext, WindowHandle};

fn fix_an_issue(cwd: &str) -> Flow {
    let mut flow = starter_flows()
        .into_iter()
        .find(|f| f.name == "Fix an issue")
        .unwrap();
    flow.id = "flow1".into();
    flow.cwd = cwd.into();
    flow
}

fn inputs(flow: &Flow) -> HashMap<String, String> {
    flow.inputs
        .iter()
        .map(|input| (input.name.clone(), "42".to_string()))
        .collect()
}

/// Keeps a host's writes and drops its launches.
#[derive(Default)]
struct Quiet(Vec<(FlowRun, Option<FlowVisit>)>);
impl SessionDriver for Quiet {
    fn launch(&mut self, _: LaunchRequest) {}
    fn follow_up(&mut self, _: i64, _: String) -> Option<u64> {
        None
    }
    fn stop(&mut self, _: i64) {}
    fn persist(&mut self, run: FlowRun, visit: Option<FlowVisit>) {
        self.0.push((run, visit));
    }
    fn changed(&mut self, _: &str) {}
    fn visit_finished(&mut self, _: FlowRun, _: FlowVisit) {}
    fn run_finished(&mut self, _: &str, _: RunStatus) {}
}

fn shell(store: Store, cwd: &str, cx: &mut TestAppContext) -> WindowHandle<Shell> {
    let store = Arc::new(Mutex::new(store));
    let cwd = cwd.to_string();
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |_, cx| {
            cx.new(|cx| Shell::new(store, vec![], cwd, None, cx))
        })
        .unwrap()
    });
    cx.run_until_parked();
    window
}

#[gpui::test]
fn startup_recovery_marks_a_persisted_running_visit_interrupted(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!(
        "gespan-flow-recovery-{}",
        gespan_core::automations::new_id()
    ));
    let path = dir.join("gespan.db");
    let store = Store::open(&path).unwrap();
    // A run the previous app session left mid-visit.
    let (run_id, visit_id) = {
        let flows = FlowStore::open(&path).unwrap();
        let flow = flows.upsert(&fix_an_issue("/repo")).unwrap();
        let mut runner = Runner::new(now, gespan_core::automations::new_id);
        let (run, effects) = runner.start(&flow, &inputs(&flow), None).unwrap();
        let mut visit_id = None;
        for effect in effects {
            if let Effect::Persist { run, visit } = effect {
                flows.save_run(&run).unwrap();
                if let Some(visit) = visit {
                    visit_id = Some(visit.id.clone());
                    flows.save_visit(&visit).unwrap();
                }
            }
        }
        (run.id, visit_id.expect("a running visit"))
    };

    let window = shell(store, "/repo", cx);
    cx.run_until_parked();

    let flows = FlowStore::open(&path).unwrap();
    let run = flows.run(&run_id).unwrap().unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert_eq!(run.error.as_deref(), Some("Interrupted by app restart"));
    let visits = flows.visits(&run_id).unwrap();
    assert_eq!(visits.len(), 1);
    assert_eq!(visits[0].id, visit_id);
    assert_eq!(visits[0].status, VisitStatus::Failed);
    assert_eq!(
        visits[0].error.as_deref(),
        Some("Interrupted by app restart")
    );
    assert!(flows.active_runs().unwrap().is_empty());
    window
        .update(cx, |shell, _, _| {
            assert!(shell.flows_state.host.is_some());
            assert_eq!(shell.error, None);
        })
        .unwrap();
    drop(flows);
    let _ = std::fs::remove_dir_all(dir);
}

struct FinishedRun {
    _repo: tempfile::TempDir,
    repo: std::path::PathBuf,
    tree: String,
    session: i64,
    run: FlowRun,
    window: WindowHandle<Shell>,
}
impl FinishedRun {
    fn git(&self, args: &[&str]) -> bool {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&self.repo)
            .output()
            .is_ok_and(|output| output.status.success())
    }
    fn branch_kept(&self) -> bool {
        self.git(&["show-ref", "--verify", "refs/heads/flow-run"])
    }
    fn finish(&self, status: RunStatus, cx: &mut TestAppContext) {
        let (run, tree) = (self.run.clone(), self.tree.clone());
        self.window
            .update(cx, |shell, _, cx| {
                let mut saved = run;
                saved.status = status;
                saved.worktree_cwd = Some(tree);
                let id = saved.id.clone();
                store_lock(shell.flows_state.store.as_ref().unwrap())
                    .unwrap()
                    .save_run(&saved)
                    .unwrap();
                Driver { shell, cx }.run_finished(&id, status);
            })
            .unwrap();
        cx.run_until_parked();
    }
}
/// A run with one saved visit, in a real worktree, with a clean checkout.
fn finished_run(cx: &mut TestAppContext) -> FinishedRun {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output();
        assert!(
            output.is_ok_and(|output| output.status.success()),
            "{args:?}"
        );
    };
    git(&["init", "-b", "main"]);
    git(&["config", "user.email", "fixture@example.invalid"]);
    git(&["config", "user.name", "Fixture"]);
    std::fs::write(repo.join("file"), "before").unwrap();
    git(&["add", "file"]);
    git(&["commit", "-m", "Initial"]);
    let tree = gespan_core::git::create_named_worktree(&repo, "flow-run").unwrap();
    let cwd = repo.to_string_lossy().into_owned();
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, &cwd, cx);
    let path = tree.path.clone();
    let (session, run) = window
        .update(cx, |shell, _, cx| {
            shell.flows_state.held_launches = Some(Vec::new());
            let flow = store_lock(shell.flows_state.store.as_ref().unwrap())
                .unwrap()
                .upsert(&fix_an_issue(&cwd))
                .unwrap();
            let run = shell.start_flow(&flow, &inputs(&flow), cx).unwrap();
            let summary = locked(&shell.store)
                .unwrap()
                .create("claude", &cwd)
                .unwrap();
            let id = summary.id;
            {
                let store = locked(&shell.store).unwrap();
                let mut settings = store.agent_settings(id).unwrap().unwrap_or_default();
                settings.worktree_cwd = Some(path.clone());
                store.save_agent_settings(id, &settings).unwrap();
            }
            shell.session_summaries.insert(id, summary);
            shell.session_worktrees.insert(id, Some(path.clone()));
            (id, run)
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            store_lock(shell.flows_state.store.as_ref().unwrap())
                .unwrap()
                .save_visit(&FlowVisit {
                    id: "finished-visit".into(),
                    run_id: run.id.clone(),
                    seq: 900,
                    state_id: "fix".into(),
                    status: gespan_core::flow::VisitStatus::Completed,
                    prompt: None,
                    session_id: Some(session.to_string()),
                    outputs: None,
                    error: None,
                    retried: false,
                    note: None,
                    started_at: 0,
                    finished_at: Some(1),
                })
                .unwrap();
        })
        .unwrap();
    FinishedRun {
        _repo: dir,
        repo,
        tree: tree.path,
        session,
        run,
        window,
    }
}

#[gpui::test]
fn a_succeeded_run_leaves_no_worktree_and_keeps_its_branch(cx: &mut TestAppContext) {
    let run = finished_run(cx);
    run.finish(RunStatus::Succeeded, cx);
    assert!(!std::path::Path::new(&run.tree).exists());
    assert!(run.branch_kept());
    let session = run.session;
    run.window
        .update(cx, |shell, _, _| {
            let store = locked(&shell.store).unwrap();
            let settings = store.agent_settings(session).unwrap().unwrap();
            assert!(settings.worktree_removed, "the record is detached");
        })
        .unwrap();
}

#[gpui::test]
fn a_failed_or_cancelled_run_keeps_its_worktree_for_resume(cx: &mut TestAppContext) {
    let run = finished_run(cx);
    run.finish(RunStatus::Failed, cx);
    run.finish(RunStatus::Cancelled, cx);
    assert!(std::path::Path::new(&run.tree).exists());
}

#[gpui::test]
fn uncommitted_work_keeps_a_succeeded_runs_worktree(cx: &mut TestAppContext) {
    let run = finished_run(cx);
    std::fs::write(std::path::Path::new(&run.tree).join("new"), "work").unwrap();
    run.finish(RunStatus::Succeeded, cx);
    assert!(std::path::Path::new(&run.tree).join("new").exists());
}

#[gpui::test]
fn an_open_session_or_another_user_keeps_a_succeeded_runs_worktree(cx: &mut TestAppContext) {
    let run = finished_run(cx);
    let (session, tree) = (run.session, run.tree.clone());
    run.window
        .update(cx, |shell, _, _| shell.workspace.open(session))
        .unwrap();
    run.finish(RunStatus::Succeeded, cx);
    assert!(
        std::path::Path::new(&tree).exists(),
        "someone is reading it"
    );

    let other = run
        .window
        .update(cx, |shell, _, _| {
            shell.workspace.close(session);
            let summary = locked(&shell.store)
                .unwrap()
                .create("claude", &tree)
                .unwrap();
            let id = summary.id;
            shell.session_summaries.insert(id, summary);
            shell.session_worktrees.insert(id, Some(tree.clone()));
            id
        })
        .unwrap();
    run.finish(RunStatus::Succeeded, cx);
    assert!(
        std::path::Path::new(&run.tree).exists(),
        "session {other} works there"
    );
}

#[gpui::test]
fn a_worktree_the_session_reports_mid_turn_is_kept_when_the_run_is_cancelled(
    cx: &mut TestAppContext,
) {
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    let run_id = window
        .update(cx, |shell, _, cx| {
            // Known ids: the run is "id1", its first visit "id2".
            let mut n = 0;
            shell.flows_state.host = Some(Host::new(Runner::new(now, move || {
                n += 1;
                format!("id{n}")
            })));
            let flow = store_lock(shell.flows_state.store.as_ref().unwrap())
                .unwrap()
                .upsert(&fix_an_issue("/missing/flow-project"))
                .unwrap();
            let run = shell.start_flow(&flow, &inputs(&flow), cx).unwrap();
            assert_eq!(run.id, "id1");
            // The visit's session, as `launch_flow_visit` reports it.
            let summary = locked(&shell.store)
                .unwrap()
                .create("claude", "/missing/flow-project")
                .unwrap();
            let id = summary.id;
            shell.add(summary, cx);
            let before = shell.sessions[&id].read(cx).submission_generation;
            assert!(
                shell
                    .with_flow_host(cx, |host, driver| {
                        host.launched(driver, "id1", "id2", id, before)
                    })
                    .unwrap()
            );
            // Mid-turn, the conversation moves into its new worktree.
            shell.sessions[&id].update(cx, |view, _| {
                view.settings.worktree_cwd = Some("/missing/flow-project/.wt".into())
            });
            shell.flow_session_changed(id, cx);
            assert!(shell.flows_state.awaits(id), "the turn has not settled");
            shell.cancel_flow_run(&run.id, cx).unwrap();
            run.id
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            let store = store_lock(shell.flows_state.store.as_ref().unwrap()).unwrap();
            let saved = store.run(&run_id).unwrap().unwrap();
            assert_eq!(saved.status, RunStatus::Cancelled);
            assert_eq!(
                saved.worktree_cwd.as_deref(),
                Some("/missing/flow-project/.wt"),
                "resume will reuse it"
            );
        })
        .unwrap();
}

#[gpui::test]
fn a_hold_never_settles_a_flow_step(cx: &mut TestAppContext) {
    use crate::runtime::outcome::TurnOutcome;
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    window
        .update(cx, |shell, _, cx| {
            let mut n = 0;
            shell.flows_state.host = Some(Host::new(Runner::new(now, move || {
                n += 1;
                format!("id{n}")
            })));
            let flow = store_lock(shell.flows_state.store.as_ref().unwrap())
                .unwrap()
                .upsert(&fix_an_issue("/missing/flow-project"))
                .unwrap();
            shell.start_flow(&flow, &inputs(&flow), cx).unwrap();
            let summary = locked(&shell.store)
                .unwrap()
                .create("claude", "/missing/flow-project")
                .unwrap();
            let id = summary.id;
            shell.add(summary, cx);
            let before = shell.sessions[&id].read(cx).submission_generation;
            shell.with_flow_host(cx, |host, driver| {
                host.launched(driver, "id1", "id2", id, before)
            });
            // Its prompt went out.
            shell.flows_state.host.as_mut().unwrap().submitted(id);
            // The turn ended because the session was held.
            let end = |outcome| {
                move |view: &mut crate::conversation::Conversation, _: &mut gpui::Context<_>| {
                    view.submission_generation = before + 1;
                    view.busy = false;
                    view.last_outcome = Some(outcome);
                }
            };
            shell.sessions[&id].update(cx, end(TurnOutcome::Held));
            shell.flow_session_changed(id, cx);
            assert!(
                shell.flows_state.awaits(id),
                "held: the step waits for Resume"
            );
            // Resumed and finished, it settles.
            shell.sessions[&id].update(cx, end(TurnOutcome::Succeeded));
            shell.flow_session_changed(id, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            let store = store_lock(shell.flows_state.store.as_ref().unwrap()).unwrap();
            let visits = store.visits("id1").unwrap();
            let visit = visits.iter().find(|visit| visit.id == "id2").unwrap();
            // Settled (this flow's output contract fails an empty reply): it no
            // longer waits.
            assert_ne!(
                visit.status,
                VisitStatus::Running,
                "finished: the step settles"
            );
        })
        .unwrap();
}

#[gpui::test]
fn a_flow_session_waiting_for_approval_shows_in_the_flows_view(cx: &mut TestAppContext) {
    cx.update(crate::flows::show_for_test);
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    let (flow_id, id) = window
        .update(cx, |shell, window, cx| {
            let mut n = 0;
            shell.flows_state.host = Some(Host::new(Runner::new(now, move || {
                n += 1;
                format!("id{n}")
            })));
            let flows = shell.flows_state.store.clone().unwrap();
            let flow = store_lock(&flows)
                .unwrap()
                .upsert(&fix_an_issue("/missing/flow-project"))
                .unwrap();
            // Start without launching, so no background launch fails it.
            let mut host = shell.flows_state.host.take().unwrap();
            let mut quiet = Quiet::default();
            host.start(&mut quiet, &flow, &inputs(&flow), None).unwrap();
            shell.flows_state.host = Some(host);
            for (run, visit) in quiet.0 {
                let flows = store_lock(&flows).unwrap();
                flows.save_run(&run).unwrap();
                if let Some(visit) = visit {
                    flows.save_visit(&visit).unwrap();
                }
            }
            let mut summary = locked(&shell.store)
                .unwrap()
                .create("claude", "/missing/flow-project")
                .unwrap();
            summary.title = "Fix an issue · Triage".into();
            let id = summary.id;
            shell.add(summary, cx);
            let before = shell.sessions[&id].read(cx).submission_generation;
            shell.with_flow_host(cx, |host, driver| {
                host.launched(driver, "id1", "id2", id, before)
            });
            shell.open_flows(window, cx);
            shell.sessions[&id].update(cx, |view, _| {
                view.set_approvals_for_test(vec![gespan_core::agent::Approval {
                    id: "a1".into(),
                    title: "Run a command?".into(),
                    detail: "git status".into(),
                    can_remember: false,
                    tool: None,
                }])
            });
            shell.flow_session_changed(id, cx);
            assert_eq!(
                shell.flows_state.waiting.get(&id),
                Some(&Waiting {
                    run_id: "id1".into(),
                    session_title: "Fix an issue · Triage".into(),
                })
            );
            (flow.id, id)
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let view = shell.flows.clone().unwrap();
            assert_eq!(
                view.read(cx).row_status_of(&flow_id),
                "Waiting for approval"
            );
            // Answered: the wait clears from the shell and the view.
            shell.sessions[&id].update(cx, |view, _| view.set_approvals_for_test(vec![]));
            shell.flow_session_changed(id, cx);
            assert!(shell.flows_state.waiting.is_empty());
            assert_eq!(view.read(cx).row_status_of(&flow_id), "Running");

            // A session that is not running a visit never waits here.
            shell.sessions[&id].update(cx, |view, _| {
                view.set_approvals_for_test(vec![gespan_core::agent::Approval {
                    id: "a2".into(),
                    title: "Run a command?".into(),
                    detail: "ls".into(),
                    can_remember: false,
                    tool: None,
                }])
            });
            shell.flow_session_closed(id, cx);
            assert!(shell.flows_state.waiting.is_empty());
        })
        .unwrap();
}

#[gpui::test]
fn a_visit_session_is_created_with_the_run_snapshots_access_mode(cx: &mut TestAppContext) {
    let project = std::env::temp_dir().join(format!(
        "gespan-flow-access-{}",
        gespan_core::automations::new_id()
    ));
    std::fs::create_dir_all(&project).unwrap();
    let cwd = project.to_string_lossy().to_string();
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    let sessions = window
        .update(cx, |shell, _, cx| {
            let mut flow = fix_an_issue(&cwd);
            flow.access = "full-access".into();
            let flow = store_lock(shell.flows_state.store.as_ref().unwrap())
                .unwrap()
                .upsert(&flow)
                .unwrap();
            let run = shell.start_flow(&flow, &inputs(&flow), cx).unwrap();
            // Cancelled while its session is created: it gets no prompt.
            shell.cancel_flow_run(&run.id, cx).unwrap();
            shell.sessions.keys().copied().collect::<Vec<_>>()
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            let created: Vec<i64> = shell
                .sessions
                .keys()
                .copied()
                .filter(|id| !sessions.contains(id))
                .collect();
            assert_eq!(created.len(), 1, "the visit's session");
            let settings = locked(&shell.store)
                .unwrap()
                .agent_settings(created[0])
                .unwrap()
                .unwrap();
            assert_eq!(settings.access, gespan_core::agent::AccessMode::FullAccess);
        })
        .unwrap();
    let _ = std::fs::remove_dir_all(project);
}

#[gpui::test]
fn run_actions_report_that_flows_are_still_opening(cx: &mut TestAppContext) {
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    window
        .update(cx, |shell, _, cx| {
            let host = shell.flows_state.host.take();
            assert!(host.is_some());
            let opening = Err(STILL_OPENING.to_string());
            assert_eq!(
                shell.resolve_flow_approval("r1", false, "redo", cx),
                opening
            );
            assert_eq!(shell.cancel_flow_run("r1", cx), opening);
            assert_eq!(shell.resume_flow_run("r1".into(), "s".into(), cx), opening);
            let flow = fix_an_issue("/repo");
            assert_eq!(
                shell.start_flow(&flow, &inputs(&flow), cx).map(|_| ()),
                Err(vec![STILL_OPENING.to_string()])
            );
            shell.flows_state.host = host;
        })
        .unwrap();
}

#[gpui::test]
fn resuming_an_unknown_state_says_so(cx: &mut TestAppContext) {
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    window
        .update(cx, |shell, _, cx| {
            let flows = store_lock(shell.flows_state.store.as_ref().unwrap()).unwrap();
            let flow = flows.upsert(&fix_an_issue("/missing")).unwrap();
            let mut runner = Runner::new(now, gespan_core::automations::new_id);
            let (mut run, _) = runner.start(&flow, &inputs(&flow), None).unwrap();
            run.status = RunStatus::Failed;
            flows.save_run(&run).unwrap();
            drop(flows);
            assert_eq!(
                shell.resume_flow_run(run.id.clone(), "nowhere".into(), cx),
                Ok(())
            );
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            assert!(shell.flows.is_none());
            assert_eq!(
                shell.error.as_deref(),
                Some("Could not resume Flow: This run cannot resume from nowhere")
            );
        })
        .unwrap();
}

#[gpui::test]
fn a_visit_whose_project_folder_is_missing_fails_without_a_session(cx: &mut TestAppContext) {
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let window = shell(store, "/work/gespan", cx);
    let flow = fix_an_issue("/missing/flow-project");
    let (run, sessions) = window
        .update(cx, |shell, _, cx| {
            let saved = store_lock(shell.flows_state.store.as_ref().unwrap())
                .unwrap()
                .upsert(&flow)
                .unwrap();
            let run = shell.start_flow(&saved, &inputs(&saved), cx).unwrap();
            (run, shell.sessions.len())
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            assert_eq!(shell.sessions.len(), sessions, "no session was created");
            let store = store_lock(shell.flows_state.store.as_ref().unwrap()).unwrap();
            let saved = store.run(&run.id).unwrap().unwrap();
            assert_eq!(saved.status, RunStatus::Failed);
            let visits = store.visits(&run.id).unwrap();
            assert_eq!(visits[0].status, VisitStatus::Failed);
            assert_eq!(visits[0].session_id, None);
            assert_eq!(
                visits[0].error.as_deref(),
                Some("The Flow's project folder is unavailable")
            );
        })
        .unwrap();
}
