//! The selected pull request's head (V3) and the list's own card: where its
//! review stands and why it waits on you, the host's page, what each tab
//! offers next, and a list drawn outside the page that still drives it.
use super::detail_head::{TabAction, review_pill};
use super::git_tests::{asked, click, open, pr, shown, store, visual};
use super::*;
use crate::ui::side_card::{SideCard, SideList};
use gespan_core::inbox::Review;
use gpui::{
    AnyView, Bounds, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
    WindowBounds, WindowHandle, WindowOptions, point, px, size,
};

fn review(login: &str, state: &str) -> Review {
    Review {
        login: login.into(),
        state: state.into(),
    }
}

#[test]
fn each_review_state_has_its_own_words() {
    use gespan_core::inbox::queue::ReviewState as S;
    let labels =
        [S::Draft, S::ChangesRequested, S::Approved, S::Requested].map(|s| review_pill(s).0);
    assert_eq!(
        labels,
        ["Draft", "Changes requested", "Approved", "Review requested"]
    );
}

#[test]
fn each_tab_says_what_it_offers() {
    assert_eq!(
        TabAction::of(Tab::Summary),
        [TabAction::ReviewWithAgent, TabAction::StartReview]
    );
    assert_eq!(TabAction::of(Tab::Code), TabAction::of(Tab::Summary));
    assert!(TabAction::of(Tab::Checks).is_empty());
}

fn selected(item: Item, cx: &mut TestAppContext) -> (WindowHandle<Inbox>, VisualTestContext) {
    let key = item.key();
    let window = open(store(), cx, move |inbox| inbox.snapshot.items = vec![item]);
    let mut visual = visual(window, cx);
    window
        .update(&mut visual, |inbox, _, cx| inbox.select(key, cx))
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    (window, visual)
}

#[gpui::test]
fn a_review_asked_of_you_says_so_in_the_head_with_the_hosts_page_beside_it(
    cx: &mut TestAppContext,
) {
    let (_, mut visual) = selected(asked("acme/web", 1), cx);
    for part in [
        "inbox-open-on-host",
        "inbox-more",
        "inbox-review-state",
        "inbox-review-why",
    ] {
        assert!(shown(&mut visual, part), "{part} is missing");
    }
}

#[gpui::test]
fn a_pull_request_waiting_on_others_shows_its_pill_without_a_why(cx: &mut TestAppContext) {
    let item = Item {
        reviews: vec![review("cubic", "commented")],
        requested_reviewers: vec!["mira".into()],
        ..pr("acme/web", 2, "devon")
    };
    let (_, mut visual) = selected(item, cx);
    assert!(shown(&mut visual, "inbox-review-state"));
    assert!(
        !shown(&mut visual, "inbox-review-why"),
        "it waits on mira, not you"
    );
}

#[gpui::test]
fn start_review_opens_files_with_the_review_panel_and_checks_offers_neither(
    cx: &mut TestAppContext,
) {
    let (window, mut visual) = selected(asked("acme/web", 1), cx);
    // Overview: review with an agent, or start your own.
    assert!(shown(&mut visual, "inbox-review"));
    assert!(shown(&mut visual, "inbox-start-review"));
    click(&mut visual, "inbox-start-review");
    let (tab, composing) = window
        .update(&mut visual, |inbox, _, _| {
            (inbox.tab == Tab::Code, inbox.review.composing)
        })
        .unwrap();
    assert!(tab && composing, "Files, with the panel open");
    assert!(shown(&mut visual, "git-review-panel"));
    assert!(
        !shown(&mut visual, "inbox-start-review"),
        "the review it would start is already open"
    );
    assert!(shown(&mut visual, "inbox-review"));
    // Checks keeps its own re-run and fix, so the head offers nothing.
    window
        .update(&mut visual, |inbox, _, cx| inbox.set_tab(Tab::Checks, cx))
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(!shown(&mut visual, "inbox-review"));
    assert!(!shown(&mut visual, "inbox-start-review"));
}

#[gpui::test]
fn a_merged_pull_request_has_no_start_review(cx: &mut TestAppContext) {
    let item = Item {
        state: "merged".into(),
        ..asked("acme/web", 3)
    };
    let (_, mut visual) = selected(item, cx);
    assert!(!shown(&mut visual, "inbox-start-review"));
    assert!(
        !shown(&mut visual, "inbox-review-line"),
        "nothing waits on a review once it is merged"
    );
    // The host's page opens the item's own address.
    click(&mut visual, "inbox-open-on-host");
    assert_eq!(
        visual.opened_url().as_deref(),
        Some("https://github.com/acme/web/pull/3")
    );
}

#[gpui::test]
fn an_item_without_an_address_has_no_host_button(cx: &mut TestAppContext) {
    let item = Item {
        url: String::new(),
        ..asked("acme/web", 4)
    };
    let (_, mut visual) = selected(item, cx);
    assert!(!shown(&mut visual, "inbox-open-on-host"));
    assert!(shown(&mut visual, "inbox-more"));
}

/// The shell's two cards, reduced: the side card, then the page.
struct Frame {
    side: AnyView,
    page: Entity<Inbox>,
}
impl Render for Frame {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
            .size_full()
            .flex()
            .child(self.side.clone())
            .child(self.page.clone())
    }
}

/// The page with its list attached to a side card, both drawn as the
/// shell draws them, and one pull request asked of you.
fn framed(cx: &mut TestAppContext) -> (Entity<Inbox>, VisualTestContext) {
    let item = asked("acme/web", 1);
    let page = open(store(), cx, move |inbox| inbox.snapshot.items = vec![item])
        .update(cx, |_, _, cx| cx.entity())
        .unwrap();
    cx.update(|cx| SideCard::attach(&page, cx));
    let side = page.read_with(cx, |inbox, _| inbox.side_card()).unwrap();
    let frame = cx.update(|cx| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(1300.), px(860.)),
                ))),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| Frame {
                    side,
                    page: page.clone(),
                })
            },
        )
        .unwrap()
    });
    let mut visual = VisualTestContext::from_window(frame.into(), cx);
    visual.run_until_parked();
    visual.refresh().unwrap();
    (page, visual)
}

#[gpui::test]
fn the_list_in_its_own_card_is_drawn_once_and_still_selects_in_the_page(cx: &mut TestAppContext) {
    let key = asked("acme/web", 1).key();
    let (page, mut visual) = framed(cx);
    // Drawn at the side card's place, not again inside the page.
    let list = visual
        .debug_bounds("inbox-list")
        .expect("the side card draws it");
    assert!(
        f32::from(list.origin.x) < 1.,
        "{list:?} is not the side card's"
    );
    assert!(shown(&mut visual, "inbox-empty-detail"));
    // The row's click lands on the page that owns the list.
    click(&mut visual, &format!("inbox-item-{key}"));
    assert_eq!(
        page.read_with(&visual, |inbox, _| inbox.selected.clone()),
        Some(key)
    );
    assert!(shown(&mut visual, "inbox-open-on-host"));
}

#[gpui::test]
fn dragging_the_lists_edge_over_its_own_card_narrows_it(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, point};
    let (page, mut visual) = framed(cx);
    page.update(&mut visual, |inbox, _| inbox.state.feed.list_width = 500.);
    visual.refresh().unwrap();
    let edge = visual.debug_bounds("inbox-list-resize").unwrap().center();
    // Leftwards the pointer stays over the list's card, outside the page.
    let to = point(edge.x - px(60.), edge.y);
    visual.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    let width = page.read_with(&visual, |inbox, _| inbox.state.feed.list_width);
    assert!((width - 440.).abs() < 1., "width {width}");
    assert!(page.read_with(&visual, |inbox, _| inbox.resize_start.is_none()));
}

#[gpui::test]
fn escape_in_the_lists_search_closes_the_filters_and_keeps_the_page(cx: &mut TestAppContext) {
    let (page, mut visual) = framed(cx);
    page.update(&mut visual, |inbox, cx| inbox.test_open_filters(cx));
    visual.update(|window, cx| {
        let search = page.read(cx).search_focus_for_test(cx);
        window.focus(&search, cx);
    });
    let held = visual.update(|window, cx| page.read(cx).side_holds_focus(window, cx));
    assert!(
        held,
        "the search field outside the page still holds its focus"
    );
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!page.read_with(&visual, |inbox, _| inbox.filters_open));
    // Filters opened with a click in the card: the press focused the page.
    click(&mut visual, "git-filters");
    assert!(page.read_with(&visual, |inbox, _| inbox.filters_open));
    let held = visual.update(|window, cx| page.read(cx).side_holds_focus(window, cx));
    assert!(held, "a press in the list's card focuses the page");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!page.read_with(&visual, |inbox, _| inbox.filters_open));
}
