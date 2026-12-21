//! The review bar's inline verdicts (board "PullRequestDetail"): Comment,
//! Request changes and Approve sit on the closed bar, and send straight away
//! unless the verdict needs a summary, when the panel opens with it chosen.
use super::super::git_tests::{asked, click, open, pr, shown, store, visual};
use super::*;
use gespan_core::inbox::{LineComment, LineRef};
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

type Sent = Vec<(String, Verdict, String, Vec<LineComment>)>;

/// The Files tab of `item`, with the review bar closed.
fn files_of(item: Item, cx: &mut TestAppContext) -> (WindowHandle<Inbox>, VisualTestContext) {
    let key = item.key();
    let window = open(store(), cx, move |inbox| inbox.snapshot.items = vec![item]);
    let mut visual = visual(window, cx);
    window
        .update(&mut visual, |inbox, _, cx| {
            inbox.select(key, cx);
            inbox.set_tab(Tab::Code, cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    (window, visual)
}

fn sent(window: WindowHandle<Inbox>, visual: &mut VisualTestContext) -> Sent {
    window
        .update(visual, |inbox, _, _| {
            inbox.submitted_reviews.lock().unwrap().clone()
        })
        .unwrap()
}

fn panel_verdict(window: WindowHandle<Inbox>, visual: &mut VisualTestContext) -> Option<Verdict> {
    window
        .update(visual, |inbox, _, _| {
            inbox
                .review
                .composing
                .then_some(inbox.review.verdict)
                .flatten()
        })
        .unwrap()
}

fn draft_line(window: WindowHandle<Inbox>, visual: &mut VisualTestContext) -> LineComment {
    let line = LineComment {
        path: "src/lib.rs".into(),
        start: None,
        end: LineRef::new(None, Some(4), 4, 4),
        body: "Off by one?".into(),
    };
    let drafts = vec![line.clone()];
    window
        .update(visual, |inbox, _, cx| {
            inbox
                .diff_view
                .update(cx, |view, cx| view.set_drafts(drafts, cx));
        })
        .unwrap();
    visual.refresh().unwrap();
    line
}

#[test]
fn the_verdicts_follow_the_board_and_your_own_pr_gets_comment_only() {
    let words: Vec<_> = inline_verdicts(false)
        .iter()
        .map(|&verdict| inline_verdict(verdict).1)
        .collect();
    assert_eq!(words, ["Comment", "Request changes", "Approve"]);
    assert_eq!(inline_verdicts(true), [Verdict::Comment]);
    // Approve is the one main answer.
    let weights: Vec<_> = inline_verdicts(false)
        .iter()
        .map(|&verdict| inline_verdict(verdict).2)
        .collect();
    assert!(
        weights
            == [
                glass::Button::Ghost,
                glass::Button::Glass,
                glass::Button::Primary
            ]
    );
    // Only Approve goes without words; a comment needs them when no line
    // carries one.
    assert!(!needs_words(Verdict::Approve, 0));
    assert!(needs_words(Verdict::RequestChanges, 3));
    assert!(needs_words(Verdict::Comment, 0));
    assert!(!needs_words(Verdict::Comment, 1));
}

#[gpui::test]
fn the_closed_bar_draws_the_verdicts_after_summary(cx: &mut TestAppContext) {
    let (_window, mut visual) = files_of(asked("acme/web", 1), cx);
    let summary = visual.debug_bounds("git-review-open").expect("Summary");
    let mut left = summary.right();
    for selector in [
        "git-review-comment",
        "git-review-request-changes",
        "git-review-approve",
    ] {
        let bounds = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is not on the bar"));
        assert!(bounds.left() >= left, "{selector} is out of order");
        left = bounds.right();
    }
    assert!(
        !shown(&mut visual, "git-review-panel"),
        "the panel stays shut"
    );
}

#[gpui::test]
fn your_own_pull_request_offers_comment_only(cx: &mut TestAppContext) {
    let (_window, mut visual) = files_of(pr("acme/web", 2, "me"), cx);
    assert!(shown(&mut visual, "git-review-comment"));
    assert!(!shown(&mut visual, "git-review-approve"));
    assert!(!shown(&mut visual, "git-review-request-changes"));
}

#[gpui::test]
fn approve_sends_at_once_with_the_drafted_lines(cx: &mut TestAppContext) {
    let item = asked("acme/web", 1);
    let key = item.key();
    let (window, mut visual) = files_of(item, cx);
    let line = draft_line(window, &mut visual);
    click(&mut visual, "git-review-approve");
    assert_eq!(
        sent(window, &mut visual),
        vec![(key, Verdict::Approve, String::new(), vec![line])]
    );
    assert!(!shown(&mut visual, "git-review-panel"));
    let notice = window
        .update(&mut visual, |inbox, _, _| inbox.review.notice.clone())
        .unwrap();
    assert!(notice.is_some(), "the bar says what was sent");
}

#[gpui::test]
fn request_changes_without_words_opens_the_panel_with_it_chosen(cx: &mut TestAppContext) {
    let item = asked("acme/web", 1);
    let key = item.key();
    let (window, mut visual) = files_of(item, cx);
    // Lines alone don't say what must change.
    draft_line(window, &mut visual);
    click(&mut visual, "git-review-request-changes");
    assert!(sent(window, &mut visual).is_empty(), "nothing is sent yet");
    assert!(shown(&mut visual, "git-review-panel"));
    assert_eq!(
        panel_verdict(window, &mut visual),
        Some(Verdict::RequestChanges)
    );
    // Said in the summary, the panel sends it as chosen.
    window
        .update(&mut visual, |inbox, _, cx| {
            inbox
                .review_body
                .update(cx, |input, cx| input.set_text("Add the index".into(), cx))
        })
        .unwrap();
    click(&mut visual, "git-review-submit");
    let sent = sent(window, &mut visual);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (&sent[0].0, sent[0].1, sent[0].2.as_str()),
        (&key, Verdict::RequestChanges, "Add the index")
    );
}

/// A summary kept from Cancel is never sent unseen: any inline verdict
/// opens the panel with it, and the panel sends both.
#[gpui::test]
fn a_kept_summary_opens_the_panel_instead_of_sending_unseen(cx: &mut TestAppContext) {
    let item = asked("acme/web", 1);
    let key = item.key();
    let (window, mut visual) = files_of(item, cx);
    click(&mut visual, "git-review-open");
    window
        .update(&mut visual, |inbox, _, cx| {
            inbox
                .review_body
                .update(cx, |input, cx| input.set_text("Needs a rewrite".into(), cx))
        })
        .unwrap();
    click(&mut visual, "git-review-cancel");
    for (selector, verdict) in [
        ("git-review-approve", Verdict::Approve),
        ("git-review-request-changes", Verdict::RequestChanges),
    ] {
        click(&mut visual, selector);
        assert!(
            sent(window, &mut visual).is_empty(),
            "{selector} sent unseen"
        );
        assert_eq!(panel_verdict(window, &mut visual), Some(verdict));
        assert!(shown(&mut visual, "git-review-body"), "the summary shows");
        click(&mut visual, "git-review-cancel");
    }
    click(&mut visual, "git-review-request-changes");
    click(&mut visual, "git-review-submit");
    assert_eq!(
        sent(window, &mut visual),
        vec![(
            key,
            Verdict::RequestChanges,
            "Needs a rewrite".into(),
            vec![]
        )]
    );
}

#[gpui::test]
fn comment_needs_a_line_or_a_summary(cx: &mut TestAppContext) {
    let item = asked("acme/web", 1);
    let key = item.key();
    let (window, mut visual) = files_of(item, cx);
    // Nothing drafted: the panel opens on Comment to write one.
    click(&mut visual, "git-review-comment");
    assert!(sent(window, &mut visual).is_empty());
    assert_eq!(panel_verdict(window, &mut visual), Some(Verdict::Comment));
    click(&mut visual, "git-review-cancel");
    // A drafted line is enough: it goes as a comment review at once.
    let line = draft_line(window, &mut visual);
    click(&mut visual, "git-review-comment");
    assert_eq!(
        sent(window, &mut visual),
        vec![(key, Verdict::Comment, String::new(), vec![line])]
    );
}
