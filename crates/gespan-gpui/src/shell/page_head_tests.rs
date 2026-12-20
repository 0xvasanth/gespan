//! The V3 page header inside a real shell: it heads the content panel with
//! no title strip above it, names what the panel shows, keeps clear of the
//! window's navigation, and opens the page's own menu.
use super::page_head::{Here, PAGE_HEAD_HEIGHT};
use super::tests::window;
use super::*;
use crate::workspace::AppView;
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

fn settle(window: WindowHandle<Shell>, visual: &mut VisualTestContext, boxy: bool) {
    window
        .update(visual, |shell, _, cx| {
            shell.workspace.new_layout_boxy = boxy;
            shell.invalidate_chrome(cx);
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
}

#[gpui::test]
fn the_header_heads_the_rounded_panel_and_no_tab_strip_is_drawn(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    settle(window, visual, false);
    let pane = visual.debug_bounds("rounded-main-pane").unwrap();
    let head = visual.debug_bounds("page-head").unwrap();
    // The panel starts below a gap that moves the window, and the header is
    // its first row, across its whole width.
    assert!(pane.top() >= px(8.), "{pane:?}");
    assert!(
        (head.top() - pane.top()).abs() <= px(1.),
        "{head:?} vs {pane:?}"
    );
    assert!(
        (head.left() - pane.left()).abs() <= px(1.),
        "{head:?} vs {pane:?}"
    );
    assert!(
        (head.right() - pane.right()).abs() <= px(1.),
        "{head:?} vs {pane:?}"
    );
    assert_eq!(head.size.height, px(PAGE_HEAD_HEIGHT));
    // The tabs are gone: the left nav is where you switch.
    assert!(visual.debug_bounds("title-tab-strip").is_none());
    assert!(visual.debug_bounds("new-title-tab").is_none());
    // Search, the chat's menu and the side panel toggle end the header.
    for tool in ["page-head-search", "page-head-more", "toggle-right-panel"] {
        let bounds = visual.debug_bounds(tool).unwrap();
        assert!(
            bounds.top() >= head.top() && bounds.bottom() <= head.bottom(),
            "{tool}"
        );
        assert!(bounds.right() <= head.right(), "{tool}");
    }
}

#[gpui::test]
fn the_side_panel_is_its_own_panel_beside_the_content(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    window
        .update(cx, |shell, w, cx| {
            shell.workspace.right_panel_width = 320.;
            shell.toggle_right_panel(w, cx);
        })
        .unwrap();
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    settle(window, visual, false);
    let pane = visual.debug_bounds("rounded-main-pane").unwrap();
    let side = visual.debug_bounds("rounded-side-pane").unwrap();
    let head = visual.debug_bounds("page-head").unwrap();
    // Side by side, a gap apart, both starting at the same top: the header
    // belongs to the content panel only.
    assert!(side.left() >= pane.right() + px(6.), "{side:?} vs {pane:?}");
    assert!(head.right() <= side.left(), "{head:?} vs {side:?}");
    assert!(
        (side.top() - pane.top()).abs() <= px(1.),
        "{side:?} vs {pane:?}"
    );
    // The toggle still sits in the content panel's header.
    let toggle = visual.debug_bounds("toggle-right-panel").unwrap();
    assert!(toggle.right() <= pane.right());
}

#[gpui::test]
fn with_the_sidebar_closed_the_header_starts_after_the_window_navigation(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    for boxy in [false, true] {
        window
            .update(visual, |shell, _, cx| {
                shell.workspace.sidebar_visible = false;
                shell.sidebar_fraction = 0.;
                cx.notify();
            })
            .unwrap();
        settle(window, visual, boxy);
        let forward = visual.debug_bounds("visit-forward").unwrap();
        let label = visual.debug_bounds("page-head-label").unwrap();
        let project = visual.debug_bounds("page-head-project").unwrap();
        // The traffic lights, toggle and arrows float over the corner; what
        // the header says starts after them.
        assert!(
            project.left() >= forward.right(),
            "boxy {boxy}: {project:?}"
        );
        assert!(label.left() > project.left(), "boxy {boxy}");
    }
}

#[gpui::test]
fn the_header_names_the_page_chat_and_settings_it_shows(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, session) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    settle(window, visual, false);
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(shell.here(cx), Here::Chat(session));
            let (label, _) = shell.here_words(&Here::Chat(session), cx);
            assert_eq!(label.as_ref(), shell.tab_headline(session, cx));
        })
        .unwrap();
    // A chat leads with its project's mark; a page with its own glyph.
    assert!(visual.debug_bounds("page-head-project").is_some());
    assert!(visual.debug_bounds("page-head-glyph").is_none());
    window
        .update(visual, |shell, w, cx| {
            shell.open_page(AppView::Inbox, w, cx)
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(shell.here(cx), Here::Page(AppView::Inbox));
            let (label, sub) = shell.here_words(&Here::Page(AppView::Inbox), cx);
            assert_eq!(label.as_ref(), "Pull requests");
            assert_eq!(sub.as_deref(), Some("every project"));
        })
        .unwrap();
    assert!(visual.debug_bounds("page-head-glyph").is_some());
    assert!(visual.debug_bounds("page-head-project").is_none());
    window
        .update(visual, |shell, w, cx| {
            shell.open_settings(crate::settings::Section::General, w, cx)
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(shell.here(cx), Here::Settings)
        })
        .unwrap();
    // Settings head the panel with their own header, inside the page head.
    let head = visual.debug_bounds("page-head").unwrap();
    let settings = visual.debug_bounds("settings-header").unwrap();
    assert!(settings.top() >= head.top() && settings.bottom() <= head.bottom());
}

#[gpui::test]
fn more_opens_the_menu_of_what_the_panel_shows(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, session) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    settle(window, visual, false);
    let more = visual.debug_bounds("page-head-more").unwrap();
    visual.simulate_click(more.center(), Default::default());
    visual.run_until_parked();
    window
        .update(visual, |shell, _, _| {
            assert!(shell.menu_open(&MenuTarget::Tab(session)));
        })
        .unwrap();
    window
        .update(visual, |shell, w, cx| {
            shell.close_menu(cx);
            shell.open_page(AppView::Home, w, cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    let more = visual.debug_bounds("page-head-more").unwrap();
    visual.simulate_click(more.center(), Default::default());
    visual.run_until_parked();
    window
        .update(visual, |shell, _, _| {
            assert!(shell.menu_open(&MenuTarget::AppTab(AppView::Home)));
        })
        .unwrap();
}

#[gpui::test]
fn boxy_heads_the_workspace_and_the_panel_starts_below_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    window
        .update(cx, |shell, w, cx| {
            shell.workspace.right_panel_width = 320.;
            shell.toggle_right_panel(w, cx);
        })
        .unwrap();
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    settle(window, visual, true);
    let head = visual.debug_bounds("page-head").unwrap();
    let frame = visual.debug_bounds("right-panel-frame").unwrap();
    let toggle = visual.debug_bounds("toggle-right-panel").unwrap();
    // One header across the workspace and the open panel, the toggle in it
    // once, and the panel below it.
    assert!(head.right() > frame.left(), "{head:?} vs {frame:?}");
    assert!(
        frame.top() >= head.bottom() - px(1.),
        "{frame:?} vs {head:?}"
    );
    assert!(toggle.top() >= head.top() && toggle.bottom() <= head.bottom());
    assert!(visual.debug_bounds("title-tab-strip").is_none());
}

#[gpui::test]
fn the_cached_header_shows_changes_as_soon_as_git_finds_them(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    settle(window, visual, false);
    assert!(visual.debug_bounds("toggle-right-panel").is_some());
    assert!(visual.debug_bounds("toggle-right-panel-dot").is_none());
    // Git polling finds changes, then finds them gone. Nothing else redraws
    // the header, which is cached.
    for (files, dot) in [(2, true), (0, false)] {
        window
            .update(visual, |shell, _, cx| {
                shell.git.update(cx, |git, cx| {
                    git.stats = Some(gespan_core::scm::DiffStats {
                        files,
                        additions: 1,
                        deletions: 0,
                    });
                    cx.notify();
                });
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(
            visual.debug_bounds("toggle-right-panel-dot").is_some(),
            dot,
            "{files} changed files"
        );
    }
}

#[gpui::test]
fn window_controls_keep_the_corner_the_head_or_the_side_card_holds(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    window
        .update(cx, |shell, w, cx| {
            // As client-decorated Linux and Windows measure them
            // (`window_chrome::CONTROLS_WIDTH`).
            shell.window_controls = 106.;
            let controls = 106.;
            // Closed, the head reaches the corner and leaves the controls room.
            assert_eq!(shell.head_controls(cx), controls);
            shell.toggle_right_panel(w, cx);
            assert!(shell.right_panel_shown(cx));
            // Open and rounded, the side card holds the corner below them, so
            // the head's toggle isn't pushed away from its edge.
            assert_eq!(shell.head_controls(cx), 0.);
            // Boxy, the head runs over the panel to the corner.
            shell.workspace.new_layout_boxy = true;
            assert_eq!(shell.head_controls(cx), controls);
        })
        .unwrap();
}
