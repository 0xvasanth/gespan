//! How the Code and Checks tabs load: an answer is kept for the pull request
//! it was asked for, whichever tab is open when it comes, and is never shown
//! for another; a refresh keeps the old diff on screen; a failed load can be
//! retried. The host is the test's: each pull request's diff carries its
//! number, and every fetch is counted.
use super::*;
use gespan_core::inbox::{Check, CheckSummary, Diff, ci_repair::CheckRef};
use gpui::{TestAppContext, WindowHandle, WindowOptions};
use std::cell::Cell;

thread_local! {
    static DIFFS: Cell<usize> = const { Cell::new(0) };
    static CHECKS: Cell<usize> = const { Cell::new(0) };
    /// How many checks calls fail before one succeeds.
    static CHECKS_FAILING: Cell<usize> = const { Cell::new(0) };
}

fn diff_of(_: &Service, item: &Item) -> Result<Diff, String> {
    DIFFS.with(|calls| calls.set(calls.get() + 1));
    Ok(Diff {
        additions: item.number,
        ..Default::default()
    })
}
fn checks_of(_: &Service, _: &Item) -> Result<Checks, String> {
    CHECKS.with(|calls| calls.set(calls.get() + 1));
    if CHECKS_FAILING.with(|left| left.replace(left.get().saturating_sub(1))) > 0 {
        return Err("gh failed".into());
    }
    Ok(Checks {
        head_oid: "a".repeat(40),
        checks: vec![check("docs", "pass", 1), check("unit", "fail", 2)],
    })
}
fn check(name: &str, state: &str, job: u64) -> Check {
    Check {
        name: name.into(),
        workflow: "CI".into(),
        state: state.into(),
        url: Some(format!(
            "https://github.com/acme/web/actions/runs/5/job/{job}"
        )),
        ..Default::default()
    }
}

fn pr(number: i64, author: &str) -> Item {
    Item {
        provider: "github".into(),
        kind: "pr".into(),
        repo: "acme/web".into(),
        number,
        state: "open".into(),
        title: format!("Change {number}"),
        author: author.into(),
        viewer: "me".into(),
        ..Default::default()
    }
}

/// An Inbox showing pull requests 1 and 2, with 1 selected on Summary.
fn open(cx: &mut TestAppContext, items: Vec<Item>) -> WindowHandle<Inbox> {
    DIFFS.with(|calls| calls.set(0));
    CHECKS.with(|calls| calls.set(0));
    CHECKS_FAILING.with(|left| left.set(0));
    cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
    let store = gespan_core::store::Store::open(std::path::Path::new(":memory:")).unwrap();
    let store = std::sync::Arc::new(std::sync::Mutex::new(store));
    let window = cx.update(|cx| {
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|cx| {
                let mut inbox = Inbox::new_inner(store, vec![], "/missing/load".into(), false, cx);
                inbox.selected = Some(items[0].key());
                inbox.snapshot.items = items;
                inbox.ci.backend.diff = diff_of;
                inbox.ci.backend.checks = checks_of;
                inbox
            })
        })
        .unwrap()
    });
    cx.run_until_parked();
    window
}
fn two(cx: &mut TestAppContext) -> WindowHandle<Inbox> {
    open(cx, vec![pr(1, "devon"), pr(2, "devon")])
}
fn act(
    window: WindowHandle<Inbox>,
    cx: &mut TestAppContext,
    f: impl FnOnce(&mut Inbox, &mut Context<Inbox>),
) {
    window.update(cx, |inbox, _, cx| f(inbox, cx)).unwrap();
}
fn read<R>(window: WindowHandle<Inbox>, cx: &mut TestAppContext, f: impl FnOnce(&Inbox) -> R) -> R {
    window.update(cx, |inbox, _, _| f(inbox)).unwrap()
}

/// What the Code tab shows: the diff's additions, which name its pull request.
fn diff_shown(inbox: &Inbox) -> Option<i64> {
    inbox.shown_diff().map(|diff| diff.additions)
}
fn checks_shown(inbox: &Inbox) -> bool {
    tab_load::checks(inbox).is_some()
}
fn load_error(inbox: &Inbox) -> Option<String> {
    inbox.checks.state.error().map(str::to_string)
}
fn diffs() -> usize {
    DIFFS.with(Cell::get)
}

#[gpui::test]
fn a_diff_that_arrives_after_switching_to_checks_is_kept(cx: &mut TestAppContext) {
    let window = two(cx);
    act(window, cx, |inbox, cx| {
        inbox.set_tab(Tab::Code, cx);
        inbox.set_tab(Tab::Checks, cx);
    });
    cx.run_until_parked();
    act(window, cx, |inbox, cx| inbox.set_tab(Tab::Code, cx));
    cx.run_until_parked();
    assert_eq!(read(window, cx, diff_shown), Some(1));
    assert_eq!(diffs(), 1, "the diff was fetched again");
}

#[gpui::test]
fn an_answer_for_another_pull_request_is_dropped(cx: &mut TestAppContext) {
    let window = two(cx);
    let second = pr(2, "devon").key();
    act(window, cx, |inbox, cx| {
        inbox.set_tab(Tab::Code, cx);
        inbox.select(second, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(window, cx, diff_shown), None, "1's diff landed on 2");
    act(window, cx, |inbox, cx| inbox.set_tab(Tab::Code, cx));
    cx.run_until_parked();
    assert_eq!(read(window, cx, diff_shown), Some(2));
}

#[gpui::test]
fn filtering_every_pull_request_away_drops_the_diff_on_its_way(cx: &mut TestAppContext) {
    let window = two(cx);
    act(window, cx, |inbox, cx| {
        inbox.set_tab(Tab::Code, cx);
        inbox.snapshot.items.clear();
        inbox.filters_changed(false, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(window, cx, |inbox| inbox.selected.clone()), None);
    assert_eq!(
        read(window, cx, diff_shown),
        None,
        "1's diff landed with nothing selected"
    );
}

#[gpui::test]
fn a_failed_load_then_a_good_retry_shows_the_checks(cx: &mut TestAppContext) {
    let window = two(cx);
    CHECKS_FAILING.with(|left| left.set(1));
    act(window, cx, |inbox, cx| inbox.set_tab(Tab::Checks, cx));
    cx.run_until_parked();
    assert_eq!(read(window, cx, load_error), Some("gh failed".into()));
    assert!(!read(window, cx, checks_shown));

    act(window, cx, |inbox, cx| {
        inbox.set_tab(Tab::Summary, cx);
        inbox.set_tab(Tab::Checks, cx);
    });
    cx.run_until_parked();
    assert!(read(window, cx, checks_shown));
    assert_eq!(read(window, cx, load_error), None);
    assert_eq!(CHECKS.with(Cell::get), 2);
}

#[gpui::test]
fn a_mine_failing_pull_request_opens_on_its_first_failure(cx: &mut TestAppContext) {
    let mine = Item {
        check_summary: CheckSummary {
            failed: 1,
            ..Default::default()
        },
        ..pr(3, "me")
    };
    let window = open(cx, vec![pr(1, "devon"), mine.clone()]);
    act(window, cx, |inbox, cx| inbox.select(mine.key(), cx));
    cx.run_until_parked();
    let (tab, expanded) = read(window, cx, |inbox| {
        (
            inbox.tab,
            inbox.ci.expanded.iter().cloned().collect::<Vec<_>>(),
        )
    });
    assert!(tab == Tab::Checks, "it did not open on Checks");
    assert_eq!(expanded, [CheckRef::of(&check("unit", "fail", 2))]);
}

#[gpui::test]
fn someone_elses_failing_pull_request_opens_nothing(cx: &mut TestAppContext) {
    let window = two(cx);
    act(window, cx, |inbox, cx| inbox.set_tab(Tab::Checks, cx));
    cx.run_until_parked();
    assert!(read(window, cx, checks_shown));
    assert!(read(window, cx, |inbox| inbox.ci.expanded.is_empty()));
}

#[gpui::test]
fn refreshing_files_keeps_the_old_diff_on_screen(cx: &mut TestAppContext) {
    let window = two(cx);
    act(window, cx, |inbox, cx| inbox.set_tab(Tab::Code, cx));
    cx.run_until_parked();
    act(window, cx, |inbox, cx| inbox.refresh_files(cx));
    assert_eq!(read(window, cx, diff_shown), Some(1), "the diff went blank");
    cx.run_until_parked();
    assert_eq!(read(window, cx, diff_shown), Some(1));
    assert_eq!(diffs(), 2);
}
