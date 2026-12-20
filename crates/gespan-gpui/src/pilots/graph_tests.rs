//! The Pipeline timeline drawn on its own: which steps it offers to answer
//! and what it says about a parallel step's branches.
use super::*;
use gespan_core::flow::{FlowVisit, VisitStatus, graph};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::json;
use std::{cell::RefCell, rc::Rc};

/// plan → build (macOS and Windows side by side) → ship.
fn release() -> Flow {
    let agent = |id: &str, title: &str, to: &[&str]| {
        let transitions: Vec<_> = to.iter().map(|t| json!({"to": t})).collect();
        json!({"kind":"agent","id":id,"title":title,"harness":"codex","model":"",
            "brief":format!("{title} it"),"outputs":[],"transitions":transitions,"maxVisits":2})
    };
    serde_json::from_value(
        json!({"id":"release","name":"Release","description":"","cwd":"/w",
        "inputs":[],"initial":"plan","createdAt":0,"updatedAt":0,"states":[
            agent("plan","Plan",&["build"]),
            {"kind":"parallel","id":"build","title":"Build","branches":["mac","win"],
             "transitions":[{"to":"ship"}],"maxVisits":1},
            agent("mac","macOS build",&[]),
            agent("win","Windows",&[]),
            agent("ship","Publish",&["$succeeded"]),
        ]}),
    )
    .expect("a valid flow")
}

/// A visit of `state` with `status`, run in session `session`.
fn visit(seq: u32, state: &str, status: VisitStatus, session: Option<i64>) -> FlowVisit {
    FlowVisit {
        id: format!("v{seq}"),
        run_id: "run".into(),
        seq,
        state_id: state.into(),
        status,
        prompt: None,
        session_id: session.map(|s| s.to_string()),
        outputs: None,
        error: (status == VisitStatus::Failed).then(|| "linker: missing -lssl\nmore".into()),
        retried: false,
        note: None,
        started_at: 0,
        finished_at: None,
    }
}

/// The timeline with plan done and both branches in `branches`' states,
/// `waiting` naming the ones whose session asks something.
fn drawn<'a>(
    cx: &'a mut TestAppContext,
    branches: [(VisitStatus, i64); 2],
    waiting: &[&str],
) -> (
    Entity<PipelineGraph>,
    &'a mut VisualTestContext,
    Rc<RefCell<Vec<i64>>>,
) {
    let flow = release();
    let rows = graph::layout(&flow);
    let visits = vec![
        visit(1, "plan", VisitStatus::Completed, None),
        visit(2, "build", VisitStatus::Running, None),
        visit(3, "mac", branches[0].0, Some(branches[0].1)),
        visit(4, "win", branches[1].0, Some(branches[1].1)),
    ];
    let cards = graph::cards(&flow, &rows, &visits);
    let waiting: HashSet<String> = waiting.iter().map(|s| s.to_string()).collect();
    let answered = Rc::new(RefCell::new(Vec::new()));
    let (view, visual) = cx.add_window_view(|_, cx| PipelineGraph::new(cx));
    let seen = answered.clone();
    visual.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &GraphEvent, _| {
            if let GraphEvent::Answer(session) = event {
                seen.borrow_mut().push(*session);
            }
        })
        .detach();
        view.update(cx, |g, cx| {
            g.set(flow, rows, cards, Some("build".into()), HashSet::new(), cx);
            g.set_waiting(waiting, cx);
        });
    });
    visual.run_until_parked();
    (view, visual, answered)
}

fn answer(visual: &mut VisualTestContext, id: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    visual.debug_bounds(Box::leak(format!("pipeline-answer-{id}").into_boxed_str()))
}

#[gpui::test]
fn only_the_waiting_branch_offers_answer_and_it_opens_that_branchs_session(
    cx: &mut TestAppContext,
) {
    let running = VisitStatus::Running;
    let (_, visual, answered) = drawn(cx, [(running, 11), (running, 22)], &["win"]);
    assert!(
        answer(visual, "mac").is_none(),
        "macOS is running, not asking"
    );
    let win = answer(visual, "win").expect("the second branch can be answered");
    visual.simulate_click(win.center(), Default::default());
    visual.run_until_parked();
    assert_eq!(*answered.borrow(), [22], "Windows' own session");
}

#[gpui::test]
fn two_branches_waiting_at_once_each_get_an_answer(cx: &mut TestAppContext) {
    let running = VisitStatus::Running;
    let (_, visual, answered) = drawn(cx, [(running, 11), (running, 22)], &["mac", "win"]);
    let (mac, win) = (
        answer(visual, "mac").unwrap(),
        answer(visual, "win").unwrap(),
    );
    assert!(mac.right() <= win.left(), "side by side, macOS first");
    visual.simulate_click(mac.center(), Default::default());
    visual.simulate_click(win.center(), Default::default());
    visual.run_until_parked();
    assert_eq!(*answered.borrow(), [11, 22]);
}

#[gpui::test]
fn a_failed_branch_says_why_on_its_step(cx: &mut TestAppContext) {
    let (view, visual, _) = drawn(
        cx,
        [(VisitStatus::Failed, 11), (VisitStatus::Completed, 22)],
        &[],
    );
    let flow = release();
    let branches = ["mac".to_owned(), "win".to_owned()];
    let said = view.read_with(visual, |g, _| g.failed_branches(&flow, &branches));
    // The error's first line, named for its branch; the one that passed
    // says nothing.
    assert_eq!(said.as_deref(), Some("macOS build: linker: missing -lssl"));
    // A branch waiting on nobody draws no Answer, failed or not.
    assert!(answer(visual, "mac").is_none() && answer(visual, "win").is_none());
}
