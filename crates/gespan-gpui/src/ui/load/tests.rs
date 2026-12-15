use super::*;
use gpui::{AppContext, Entity, TestAppContext};

/// A view with one loader. Each answer waits for the test to send it, so the
/// test decides the order answers arrive in.
#[derive(Default)]
struct Probe {
    value: Loader<u32>,
    afters: Vec<Option<u32>>,
}

fn after(probe: &mut Probe, _: &mut Context<Probe>) {
    let value = probe.value.state.value().copied();
    probe.afters.push(value);
}

/// Starts a load whose answer is whatever the returned sender sends.
fn start(
    probe: &Entity<Probe>,
    cx: &mut TestAppContext,
) -> async_channel::Sender<Result<u32, String>> {
    let (send, answer) = async_channel::bounded(1);
    probe.update(cx, |probe, cx| {
        Loader::start(
            probe,
            cx,
            |probe| &mut probe.value,
            async move { answer.recv().await.unwrap_or(Err("no answer".into())) },
            after,
        );
    });
    send
}

fn state(probe: &Entity<Probe>, cx: &mut TestAppContext) -> Load<u32> {
    probe.read_with(cx, |probe, _| probe.value.state.clone())
}

fn probe(cx: &mut TestAppContext) -> Entity<Probe> {
    cx.new(|_| Probe::default())
}

#[gpui::test]
fn a_load_shows_loading_at_once_then_ready(cx: &mut TestAppContext) {
    let probe = probe(cx);
    let answer = start(&probe, cx);
    assert_eq!(state(&probe, cx), Load::Loading { previous: None });
    answer.send_blocking(Ok(7)).unwrap();
    cx.run_until_parked();
    assert_eq!(state(&probe, cx), Load::Ready(7));
}

#[gpui::test]
fn a_newer_start_drops_the_older_answer(cx: &mut TestAppContext) {
    let probe = probe(cx);
    let first = start(&probe, cx);
    let second = start(&probe, cx);
    second.send_blocking(Ok(2)).unwrap();
    cx.run_until_parked();
    // The older request was dropped, so nothing is left to hear its answer.
    assert!(first.send_blocking(Ok(1)).is_err());
    cx.run_until_parked();
    assert_eq!(state(&probe, cx), Load::Ready(2));
    let afters = probe.read_with(cx, |probe, _| probe.afters.clone());
    assert_eq!(afters, [Some(2)], "the older answer ran its after step");
}

#[gpui::test]
fn reset_drops_an_answer_on_its_way(cx: &mut TestAppContext) {
    let probe = probe(cx);
    let answer = start(&probe, cx);
    probe.update(cx, |probe, _| probe.value.reset());
    answer.send_blocking(Ok(7)).ok();
    cx.run_until_parked();
    assert_eq!(state(&probe, cx), Load::Idle);
    assert!(probe.read_with(cx, |probe, _| probe.afters.is_empty()));
}

#[gpui::test]
fn a_refresh_keeps_the_old_value_while_loading_and_after_a_failure(cx: &mut TestAppContext) {
    let probe = probe(cx);
    start(&probe, cx).send_blocking(Ok(1)).unwrap();
    cx.run_until_parked();

    let answer = start(&probe, cx);
    let loading = state(&probe, cx);
    assert_eq!(loading, Load::Loading { previous: Some(1) });
    assert_eq!(loading.value(), Some(&1));
    assert!(loading.is_loading());

    answer.send_blocking(Err("offline".into())).unwrap();
    cx.run_until_parked();
    let failed = state(&probe, cx);
    assert_eq!(
        failed,
        Load::Failed {
            error: "offline".into(),
            previous: Some(1)
        }
    );
    assert_eq!(failed.value(), Some(&1));
    assert!(!failed.is_loading());
}

#[gpui::test]
fn after_runs_once_per_applied_answer(cx: &mut TestAppContext) {
    let probe = probe(cx);
    start(&probe, cx).send_blocking(Ok(1)).unwrap();
    cx.run_until_parked();
    start(&probe, cx)
        .send_blocking(Err("offline".into()))
        .unwrap();
    cx.run_until_parked();
    let afters = probe.read_with(cx, |probe, _| probe.afters.clone());
    assert_eq!(afters, [Some(1), Some(1)]);
}

#[gpui::test]
fn set_replaces_the_value_and_drops_a_load_on_its_way(cx: &mut TestAppContext) {
    let probe = probe(cx);
    let answer = start(&probe, cx);
    probe.update(cx, |probe, _| probe.value.set(9));
    answer.send_blocking(Ok(1)).ok();
    cx.run_until_parked();
    assert_eq!(state(&probe, cx), Load::Ready(9));
}
