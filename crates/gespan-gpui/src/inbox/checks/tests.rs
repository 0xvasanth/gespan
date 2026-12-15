use super::*;
use gespan_core::inbox::ci_repair::rerun_notice;
use gpui::{
    Bounds, TestAppContext, VisualTestContext, WindowBounds, WindowHandle, WindowOptions, point,
    size,
};
use std::{cell::RefCell, rc::Rc};

const JOB_URL: &str = "https://github.com/acme/web/actions/runs/5/job";
fn check(name: &str, state: &str, job: u64) -> Check {
    Check {
        name: name.into(),
        workflow: "CI".into(),
        state: state.into(),
        url: Some(format!("{JOB_URL}/{job}")),
        ..Default::default()
    }
}
fn fixture_checks() -> Checks {
    Checks {
        head_oid: "a".repeat(40),
        checks: vec![
            check("docs", "pass", 10),
            check("unit", "fail", 11),
            check("lint", "fail", 12),
            check("e2e", "pending", 13),
        ],
    }
}
fn job_details(_: &Service, _: &Item, job: &str) -> Result<CheckDetails, String> {
    if job == "12" {
        return Err("HTTP 502".into());
    }
    Ok(CheckDetails {
        steps: vec![
            CheckStep {
                name: "Install".into(),
                state: "pass".into(),
                ..Default::default()
            },
            CheckStep {
                name: "Run tests".into(),
                state: "fail".into(),
                ..Default::default()
            },
        ],
        annotations: vec![CheckAnnotation {
            path: "src/app.rs".into(),
            line: 4,
            message: "Expected 2, received 1".into(),
            level: "failure".into(),
        }],
        notice: None,
    })
}
fn backend() -> Backend {
    Backend {
        diff: |_, _| Ok(Diff::default()),
        checks: |_, _| Ok(fixture_checks()),
        details: job_details,
        rerun: |_, _, runs| Ok(rerun_notice(runs.len())),
    }
}
fn open(cx: &mut TestAppContext) -> WindowHandle<Inbox> {
    cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
    let store = gespan_core::store::Store::open(std::path::Path::new(":memory:")).unwrap();
    let store = std::sync::Arc::new(std::sync::Mutex::new(store));
    let window = cx.update(|cx| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    // Tall enough for every row to sit above the ask bar.
                    size(px(1100.), px(1000.)),
                ))),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx| {
                    let mut inbox =
                        Inbox::new_inner(store, vec![], "/missing/inbox".into(), false, cx);
                    let pr = Item {
                        provider: "github".into(),
                        kind: "pr".into(),
                        repo: "acme/web".into(),
                        number: 9,
                        state: "open".into(),
                        title: "Change".into(),
                        ..Default::default()
                    };
                    inbox.selected = Some(pr.key());
                    inbox.snapshot.items = vec![pr];
                    inbox.tab = Tab::Checks;
                    inbox.checks.set(fixture_checks());
                    inbox.ci.backend = backend();
                    inbox
                })
            },
        )
        .unwrap()
    });
    cx.run_until_parked();
    window
}
fn settle(visual: &mut VisualTestContext) {
    visual.run_until_parked();
    visual.refresh().unwrap();
}
fn shown(visual: &mut VisualTestContext, selector: &'static str) -> bool {
    settle(visual);
    visual.debug_bounds(selector).is_some()
}
fn click(visual: &mut VisualTestContext, selector: &'static str) {
    settle(visual);
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not on screen"));
    visual.simulate_click(bounds.center(), Default::default());
    settle(visual);
}

#[gpui::test]
fn picked_checks_become_a_repair_whose_progress_follows_the_agent(cx: &mut TestAppContext) {
    let window = open(cx);
    let inbox = window.root(cx).unwrap();
    let started = Rc::new(RefCell::new(vec![]));
    cx.update(|cx| {
        let started = started.clone();
        cx.subscribe(&inbox, move |_, event: &Event, _| {
            if let Event::StartRepair { prompt, repair, .. } = event {
                started.borrow_mut().push((prompt.clone(), repair.clone()));
            }
        })
        .detach();
    });
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    // Rows sort failures first: unit, lint, then the running job. Only
    // failures can be picked.
    assert!(shown(visual, "inbox-check-select-0"));
    assert!(shown(visual, "inbox-check-select-1"));
    assert!(!shown(visual, "inbox-check-select-2"));
    click(visual, "inbox-check-select-0");
    let label = window
        .update(visual, |inbox, _, _| fix_label(inbox.ci.selection.len()))
        .unwrap();
    assert_eq!(label, "Fix 1 with an agent");

    assert!(!shown(visual, "inbox-repair-form"));
    click(visual, "inbox-fix-checks");
    assert!(shown(visual, "inbox-repair-form"));
    click(visual, "inbox-repair-start");

    let (prompt, id) = started.borrow().first().cloned().expect("a repair started");
    assert!(
        prompt.contains(r#"Selected checks: ["CI/unit"]"#),
        "{prompt}"
    );
    assert!(
        prompt.contains("Expected 2, received 1"),
        "job evidence is sent"
    );
    assert!(!prompt.contains("CI/lint"), "unpicked checks stay out");
    window
        .update(visual, |inbox, _, _| {
            assert!(!inbox.ci.form);
            assert!(inbox.ci.selection.is_empty());
            assert_eq!(inbox.ci.repairs.items[0].phase, RepairPhase::Running);
        })
        .unwrap();

    // The card and the row follow the agent, then wait for new CI.
    assert!(shown(visual, "inbox-repair-card-0"));
    assert!(!shown(visual, "inbox-repair-open-0"), "no chat yet");
    window
        .update(visual, |inbox, _, cx| {
            inbox.repair_session_started(&id, 42, cx)
        })
        .unwrap();
    assert!(shown(visual, "inbox-repair-open-0"));
    let state = |inbox: &Inbox| {
        let item = inbox.item().unwrap();
        inbox.repair_groups(&item)[0].items[0].state
    };
    let repairing = window.update(visual, |inbox, _, _| state(inbox)).unwrap();
    assert_eq!(repairing, RepairState::Repairing);
    window
        .update(visual, |inbox, _, cx| inbox.repair_session_settled(42, cx))
        .unwrap();
    let waiting = window.update(visual, |inbox, _, _| state(inbox)).unwrap();
    assert_eq!(waiting, RepairState::Waiting);
    // A pushed fix whose new job passes reads as passed.
    window
        .update(visual, |inbox, _, cx| {
            let mut next = check("unit", "pass", 21);
            next.started_at = Some("2100-01-01T00:00:00Z".into());
            inbox.checks.set(Checks {
                head_oid: "b".repeat(40),
                checks: vec![next],
            });
            cx.notify();
        })
        .unwrap();
    let passed = window.update(visual, |inbox, _, _| state(inbox)).unwrap();
    assert_eq!(passed, RepairState::Pass);
    assert!(shown(visual, "inbox-repair-show-0"));
}

#[gpui::test]
fn a_chat_that_cannot_start_returns_to_the_form_with_its_error(cx: &mut TestAppContext) {
    let window = open(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    click(visual, "inbox-check-fix-1");
    let picked = window
        .update(visual, |inbox, _, _| {
            inbox.ci.selection.targets(&fixture_checks())
        })
        .unwrap();
    assert_eq!(picked.len(), 1, "a row's fix picks only that check");
    assert_eq!(picked[0].name, "lint");
    click(visual, "inbox-repair-start");
    window
        .update(visual, |inbox, _, cx| {
            let id = inbox.ci.repairs.items[0].id.clone();
            inbox.repair_session_failed(&id, "Choose a project folder".into(), cx);
            assert!(inbox.ci.repairs.items.is_empty(), "nothing is repairing");
        })
        .unwrap();
    assert!(shown(visual, "inbox-repair-form"));
    let failure = window
        .update(visual, |inbox, _, _| inbox.ci.form_error.clone())
        .unwrap();
    assert_eq!(failure.as_deref(), Some("Choose a project folder"));
}

#[gpui::test]
fn a_checks_job_log_opens_and_a_failed_load_can_retry(cx: &mut TestAppContext) {
    let window = open(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    click(visual, "inbox-check-expand-0");
    assert!(shown(visual, "inbox-check-steps-0"));
    window
        .update(visual, |inbox, _, _| {
            let unit = check("unit", "fail", 11);
            assert!(inbox.ci.expanded.contains(&CheckRef::of(&unit)));
            assert!(matches!(
                inbox.ci.details.get(&details_key(&unit)),
                Some(DetailsLoad::Loaded(details)) if details.annotations.len() == 1
            ));
        })
        .unwrap();
    click(visual, "inbox-check-steps-0");
    let open = window
        .update(visual, |inbox, _, _| inbox.ci.open_steps.len())
        .unwrap();
    assert_eq!(open, 1);

    // The second job's request fails, and its retry succeeds.
    assert!(!shown(visual, "inbox-check-details-retry-1"));
    click(visual, "inbox-check-expand-1");
    assert!(shown(visual, "inbox-check-details-retry-1"));
    window
        .update(visual, |inbox, _, _| {
            inbox.ci.backend.details = |_, _, _| Ok(CheckDetails::default());
        })
        .unwrap();
    click(visual, "inbox-check-details-retry-1");
    assert!(!shown(visual, "inbox-check-details-retry-1"));
    assert!(
        !shown(visual, "inbox-check-steps-1"),
        "this job has no steps"
    );

    // Collapsing hides the evidence but keeps it for the next look.
    click(visual, "inbox-check-expand-0");
    assert!(!shown(visual, "inbox-check-steps-0"));
}

#[gpui::test]
fn the_filter_folds_passing_checks_away(cx: &mut TestAppContext) {
    let window = open(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    // Needs attention shows three rows; the passing fourth is folded.
    assert!(shown(visual, "inbox-check-link-2"));
    assert!(!shown(visual, "inbox-check-link-3"));
    click(visual, "inbox-checks-others");
    assert!(shown(visual, "inbox-check-link-3"));
    click(visual, "inbox-checks-others");
    assert!(!shown(visual, "inbox-check-link-3"));
    click(visual, "inbox-checks-filter-all");
    assert!(shown(visual, "inbox-check-link-3"));
    assert!(!shown(visual, "inbox-checks-others"));
    click(visual, "inbox-checks-filter-attention");
    assert!(!shown(visual, "inbox-check-link-3"));
}

#[gpui::test]
fn a_failed_refresh_keeps_the_rows_and_holds_back_a_fix(cx: &mut TestAppContext) {
    let window = open(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    click(visual, "inbox-check-select-0");
    window
        .update(visual, |inbox, _, _| {
            inbox.ci.backend.checks = |_, _| Err("gh failed".into());
        })
        .unwrap();
    click(visual, "inbox-checks-refresh");
    assert!(shown(visual, "inbox-check-select-0"), "rows stay on screen");
    window
        .update(visual, |inbox, _, _| {
            assert!(inbox.repair_blocked());
            assert_eq!(inbox.ci.stale_error.as_deref(), Some("gh failed"));
        })
        .unwrap();
    click(visual, "inbox-fix-checks");
    assert!(
        !shown(visual, "inbox-repair-form"),
        "wait for the latest checks"
    );

    // Fresh results on a new commit drop the picks made on the old one.
    window
        .update(visual, |inbox, _, _| {
            inbox.ci.backend.checks = |_, _| {
                Ok(Checks {
                    head_oid: "c".repeat(40),
                    checks: vec![check("unit", "fail", 31)],
                })
            };
        })
        .unwrap();
    click(visual, "inbox-checks-refresh");
    window
        .update(visual, |inbox, _, _| {
            assert!(!inbox.repair_blocked());
            assert!(inbox.ci.selection.is_empty());
            assert_eq!(inbox.checks.state.value().unwrap().checks.len(), 1);
        })
        .unwrap();
}

#[gpui::test]
fn rerunning_failed_jobs_reports_back_and_refreshes(cx: &mut TestAppContext) {
    let window = open(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    window
        .update(visual, |inbox, _, _| {
            inbox.ci.backend.checks = |_, _| {
                Ok(Checks {
                    head_oid: "a".repeat(40),
                    checks: vec![check("unit", "pending", 11)],
                })
            };
        })
        .unwrap();
    click(visual, "inbox-checks-rerun");
    window
        .update(visual, |inbox, _, _| {
            assert_eq!(
                inbox.ci.rerun_notice.as_deref(),
                Some(rerun_notice(1).as_str())
            );
            assert_eq!(
                inbox.checks.state.value().unwrap().checks[0].state,
                "pending",
                "the rerun's jobs appear right away"
            );
        })
        .unwrap();
    // A refused rerun keeps its error instead of the notice.
    window
        .update(visual, |inbox, _, cx| {
            inbox.checks.set(fixture_checks());
            inbox.ci.backend.rerun = |_, _, _| Err("run is still in progress".into());
            cx.notify();
        })
        .unwrap();
    click(visual, "inbox-checks-rerun");
    window
        .update(visual, |inbox, _, _| {
            assert_eq!(inbox.ci.rerun_notice, None);
            assert_eq!(
                inbox.ci.rerun_error.as_deref(),
                Some("run is still in progress")
            );
        })
        .unwrap();
}
