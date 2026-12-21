//! The page's own behaviour: review threads, Files, unread state.
use super::*;

/// Review comments become threads in Files, each with its replies, on
/// its side. GitHub's outdated ones come too, marked outdated; general
/// comments stay in the discussion. Other hosts' lines are the new
/// file's, and a reply sent from here shows in its thread.
#[test]
fn the_pull_requests_review_threads_go_to_their_lines() {
    let comment =
        |id: &str, kind: &str, path: &str, line: Option<i64>, side: &str| model::Comment {
            id: id.into(),
            kind: kind.into(),
            author: "cubic".into(),
            body: format!(" {id} body "),
            created_at: "2026-11-27T01:00:00Z".into(),
            path: path.into(),
            line,
            side: side.into(),
            ..Default::default()
        };
    let mut current = comment("c1", "review_comment", "CHANGELOG.md", Some(12), "RIGHT");
    current.replies = vec![comment(
        "c2",
        "review_comment",
        "CHANGELOG.md",
        Some(12),
        "RIGHT",
    )];
    current.resolved = true;
    current.resolvable = true;
    current.thread_id = "PRRT_1".into();
    let thread = Thread {
        comments: vec![
            current,
            comment("c3", "review_comment", "src/old.rs", Some(7), "LEFT"),
            comment("c4", "review_comment", "src/old.rs", Some(9), ""),
            comment("c5", "comment", "", None, ""),
            comment("c6", "review", "", None, ""),
        ],
        ..Default::default()
    };
    let github = item("github", 1);
    let mut replies = replies::Replies::default();
    replies.sent.insert(
        "c1".into(),
        vec![replies::SentReply {
            text: "Thanks".into(),
            target: replies::ReplyTarget::Thread("PRRT_1".into()),
            author: "cubic".into(),
            error: Some("Could not reach GitHub".into()),
            posted: false,
        }],
    );
    let threads = remote_threads(Some(&github), &thread, &replies);
    assert_eq!(threads.len(), 3, "general comments stay in the discussion");
    assert_eq!(threads[0].path, "CHANGELOG.md");
    assert_eq!(threads[0].root, "c1");
    assert_eq!(
        (threads[0].line, threads[0].side),
        (12, gespan_core::inbox::Side::New)
    );
    assert!(threads[0].resolved && threads[0].resolvable && !threads[0].outdated);
    assert_eq!(threads[0].comments.len(), 2);
    assert_eq!(threads[0].comments[0].body, "c1 body");
    assert_eq!(
        threads[0].pending.len(),
        1,
        "the reply sent from here shows"
    );
    assert_eq!(
        threads[0].pending[0].error.as_deref(),
        Some("Could not reach GitHub")
    );
    assert_eq!(threads[1].side, gespan_core::inbox::Side::Old);
    assert!(
        threads[2].outdated,
        "GitHub without a side: the line changed"
    );
    assert!(!threads[2].resolvable, "no host thread to resolve");

    assert_eq!(
        threads[0].comments[0].avatar_url, "https://avatars.githubusercontent.com/cubic?s=64",
        "no URL from the host: the picture by login, as the Overview shows it"
    );

    let gitlab = item("gitlab", 2);
    let threads = remote_threads(Some(&gitlab), &thread, &replies::Replies::default());
    assert!(
        !threads[2].outdated && threads[2].side == gespan_core::inbox::Side::New,
        "GitLab names no side: its lines are the new file's"
    );
    assert_eq!(
        threads[0].comments[0].avatar_url, "",
        "GitLab has no picture by login: its initial shows"
    );
}
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

fn item(provider: &str, number: i64) -> Item {
    Item {
        provider: provider.into(),
        kind: "pr".into(),
        repo: "acme/app".into(),
        number,
        title: format!("Change {number}"),
        ..Default::default()
    }
}

fn inbox(cx: &mut TestAppContext) -> (WindowHandle<Inbox>, [String; 2]) {
    cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
    let store = gespan_core::store::Store::open(std::path::Path::new(":memory:")).unwrap();
    let store: Database = std::sync::Arc::new(std::sync::Mutex::new(store));
    let (github, gitlab) = (item("github", 1), item("gitlab", 2));
    let keys = [github.key(), gitlab.key()];
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |_, cx| {
            cx.new(|cx| Inbox::new_inner(store, vec![], "/missing/inbox".into(), false, cx))
        })
        .unwrap()
    });
    // After the inbox's own first load, which would replace them.
    cx.run_until_parked();
    window
        .update(cx, |inbox, _, _| {
            inbox.snapshot.items = vec![github, gitlab]
        })
        .unwrap();
    (window, keys)
}

/// Files shows hunks only: the Hunks / Full file switch is gone, and the
/// diff loads once per pull request, on every host.
#[gpui::test]
fn files_show_hunks_only_with_no_full_file_switch(cx: &mut TestAppContext) {
    let (window, [github, gitlab]) = inbox(cx);
    for key in [github, gitlab] {
        window
            .update(cx, |inbox, _, cx| {
                inbox.select(key.clone(), cx);
                inbox.set_tab(Tab::Code, cx);
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.refresh().unwrap();
        for gone in ["inbox-diff-context", "inbox-diff-hunks", "inbox-diff-full"] {
            assert!(visual.debug_bounds(gone).is_none(), "{gone} is still drawn");
        }
        // Someone else's pull request: the review bar takes the Ask bar's place.
        assert!(visual.debug_bounds("git-review-bar").is_some());
        assert!(visual.debug_bounds("inbox-ask-bar").is_none());
    }
}

#[gpui::test]
fn an_update_from_our_own_comment_does_not_read_as_unread(cx: &mut TestAppContext) {
    let (window, _) = inbox(cx);
    window
        .update(cx, |inbox, _, _| {
            let mut ours = item("github", 1);
            let mut theirs = item("github", 2);
            inbox.state.feed.seen.seed(&[ours.clone(), theirs.clone()]);
            inbox.self_activity.record(
                gespan_core::inbox::SelfTarget::of(&ours),
                gespan_core::time::now_ms(),
            );
            // Both get a newer revision; only #1's came from us.
            ours.updated_at = "2030-01-01T00:00:00Z".into();
            theirs.updated_at = "2030-01-01T00:00:00Z".into();
            let now = gespan_core::time::now_ms();
            inbox.skip_own_updates(&[ours.clone(), theirs.clone()], now);
            inbox.snapshot.items = vec![ours.clone(), theirs];
            assert_eq!(inbox.unread_count(), 1, "only someone else's update");
            // Its next revision is announced as usual.
            ours.updated_at = "2031-01-01T00:00:00Z".into();
            inbox.skip_own_updates(std::slice::from_ref(&ours), now);
            assert!(inbox.state.feed.seen.unseen(&ours));
        })
        .unwrap();
}
