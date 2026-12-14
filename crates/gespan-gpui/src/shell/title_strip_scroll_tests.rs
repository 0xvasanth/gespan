//! The title strip's sizes, scrolls and drags: every project's tabs share it
//! at one width, a crowded strip scrolls instead of squeezing and keeps the
//! active tab in view, and a dragged tab lands in the slot under the pointer.
use super::title_strip_open_tests::set_layout;
use super::title_strip_tests::{add_background_tab, project_tabs, selector, settle};
use super::*;
use crate::shell::tests::window;
use crate::workspace::TitleTab;
use gpui::{TestAppContext, VisualTestContext};

/// Presses at `from`, drags to `to` and lets go there.
fn drag(visual: &mut gpui::VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>) {
    use gpui::Modifiers;
    visual.simulate_mouse_move(from, None, Modifiers::default());
    visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    let step = if to.x > from.x { px(8.) } else { px(-8.) };
    visual.simulate_mouse_move(
        gpui::point(from.x + step, from.y),
        MouseButton::Left,
        Modifiers::default(),
    );
    visual.run_until_parked();
    visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    settle(visual);
}

#[gpui::test]
fn crowded_strip_scrolls_instead_of_squeezing(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(900.), px(700.)));
    // More tabs than fit even as select-only plates.
    let ids = window
        .update(visual, |shell, _, cx| {
            (0..40)
                .map(|_| add_background_tab(shell, "/work/gespan", cx))
                .collect::<Vec<_>>()
        })
        .unwrap();
    settle(visual);
    let width = |visual: &mut gpui::VisualTestContext, id: i64| {
        visual
            .debug_bounds(selector(format!("title-tab-{id}")))
            .unwrap_or_else(|| panic!("tab {id} drawn"))
            .size
            .width
    };
    for id in &ids {
        let w = width(visual, *id);
        assert!(w >= px(TAB_MIN_WIDTH), "tab {id} squeezed to {w:?}");
        assert!(w < px(TAB_CLOSE_MIN_WIDTH), "tab {id} gave way: {w:?}");
    }
    // The selected tab keeps room for its title and close button.
    assert!(
        (width(visual, here) - px(SELECTED_TAB_WIDTH)).abs() <= px(2.),
        "selected"
    );
    let max = window
        .update(visual, |shell, _, _| shell.tab_scroll.max_offset().x)
        .unwrap();
    assert!(max > px(0.), "the strip scrolls");
    // The new-tab button stays in sight at the strip's end, outside the
    // scrolled tabs.
    let new_tab = visual.debug_bounds("new-tab").expect("new-tab drawn");
    let strip = visual.debug_bounds("title-tab-strip").unwrap();
    let view = window
        .update(visual, |shell, _, _| shell.tab_scroll.bounds())
        .unwrap();
    assert!(strip.left() <= new_tab.left() && new_tab.right() <= strip.right());
    assert!(new_tab.left() >= view.right(), "{new_tab:?} {view:?}");
    // A plain vertical wheel scrolls the strip sideways.
    let before = window
        .update(visual, |shell, _, _| shell.tab_scroll.offset().x)
        .unwrap();
    let strip = visual.debug_bounds("title-tab-strip").unwrap();
    visual.simulate_event(gpui::ScrollWheelEvent {
        position: strip.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(120.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
    });
    visual.simulate_event(gpui::ScrollWheelEvent {
        position: strip.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-120.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
    });
    settle(visual);
    let after = window
        .update(visual, |shell, _, _| shell.tab_scroll.offset().x)
        .unwrap();
    assert_ne!(before, after, "the wheel moved the strip");
}

#[gpui::test]
fn the_active_tab_scrolls_into_view(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(900.), px(700.)));
    let ids = window
        .update(visual, |shell, _, cx| {
            (0..20)
                .map(|_| add_background_tab(shell, "/work/gespan", cx))
                .collect::<Vec<_>>()
        })
        .unwrap();
    settle(visual);
    let in_view = |visual: &mut gpui::VisualTestContext, id: i64| {
        let tab = visual
            .debug_bounds(selector(format!("title-tab-{id}")))
            .unwrap();
        let view = window
            .update(visual, |shell, _, _| shell.tab_scroll.bounds())
            .unwrap();
        tab.left() >= view.left() && tab.right() <= view.right()
    };
    let last = *ids.last().unwrap();
    assert!(!in_view(visual, last), "starts past the edge");
    window
        .update(visual, |shell, w, cx| shell.open(last, w, cx))
        .unwrap();
    settle(visual);
    settle(visual);
    assert!(in_view(visual, last), "the last tab shows");
    window
        .update(visual, |shell, w, cx| shell.open(here, w, cx))
        .unwrap();
    settle(visual);
    settle(visual);
    assert!(in_view(visual, here), "and back to the first");
}

#[gpui::test]
fn a_tab_in_another_worktree_drags_along_the_strip(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let worktree = window
        .update(cx, |shell, _, cx| {
            let id = add_background_tab(shell, "/work/gespan", cx);
            shell
                .workspace
                .tab_workspaces
                .insert(id, "/work/gespan-fix-tabs".into());
            id
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    window
        .update(visual, |shell, _, cx| {
            assert!(
                !shell.strip_tabs(cx).contains(&TitleTab::Session(worktree)),
                "outside the focused worktree's scope"
            );
        })
        .unwrap();
    let first = visual
        .debug_bounds(selector(format!("title-tab-{here}")))
        .unwrap();
    let moved = visual
        .debug_bounds(selector(format!("title-tab-{worktree}")))
        .unwrap();
    drag(visual, moved.center(), first.center());
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(
                project_tabs(shell, "/work/gespan", cx),
                [TitleTab::Session(worktree), TitleTab::Session(here)]
            );
            assert_eq!(shell.workspace.active, Some(here), "a drag never opens");
            assert_eq!(shell.workspace.project, "/work/gespan");
        })
        .unwrap();
}

#[gpui::test]
fn dropping_over_the_new_tab_button_lands_at_the_end(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let (second, third) = window
        .update(cx, |shell, _, cx| {
            (
                add_background_tab(shell, "/work/gespan", cx),
                add_background_tab(shell, "/work/gespan", cx),
            )
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    let new_tab = visual.debug_bounds("new-tab").unwrap();
    // A pane dragged over the button is dropped at the strip's end.
    window
        .update(visual, |shell, _, cx| {
            assert!(!shell.tab_scroll.bounds().contains(&new_tab.center()));
            assert_eq!(
                shell.tab_insert_at(new_tab.center(), cx),
                Some(shell.strip_tabs(cx).len())
            );
        })
        .unwrap();
    let tab = visual
        .debug_bounds(selector(format!("title-tab-{here}")))
        .unwrap();
    drag(
        visual,
        tab.center(),
        gpui::point(new_tab.center().x, tab.center().y),
    );
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(
                project_tabs(shell, "/work/gespan", cx),
                [
                    TitleTab::Session(second),
                    TitleTab::Session(third),
                    TitleTab::Session(here)
                ]
            );
        })
        .unwrap();
}

#[gpui::test]
fn dragging_in_a_scrolled_strip_lands_where_dropped(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(900.), px(700.)));
    let ids = window
        .update(visual, |shell, _, cx| {
            // Enough select-only plates to scroll well past the first.
            (0..40)
                .map(|_| add_background_tab(shell, "/work/gespan", cx))
                .collect::<Vec<_>>()
        })
        .unwrap();
    settle(visual);
    window
        .update(visual, |shell, _, cx| {
            let max = shell.tab_scroll.max_offset().x;
            assert!(max > px(200.), "the strip scrolls");
            let offset = shell.tab_scroll.offset();
            shell
                .tab_scroll
                .set_offset(gpui::point(-(max / 2.), offset.y));
            shell.tabs_frame.update(cx, |_, cx| cx.notify());
        })
        .unwrap();
    settle(visual);
    let view = window
        .update(visual, |shell, _, _| {
            assert!(shell.tab_scroll.offset().x < px(-100.), "scrolled");
            shell.tab_scroll.bounds()
        })
        .unwrap();
    // Two tabs fully in view, two slots apart.
    let order: Vec<i64> = std::iter::once(here).chain(ids.iter().copied()).collect();
    let visible: Vec<usize> = order
        .iter()
        .enumerate()
        .filter(|(_, id)| {
            visual
                .debug_bounds(selector(format!("title-tab-{id}")))
                .is_some_and(|b| b.left() >= view.left() && b.right() <= view.right())
        })
        .map(|(ix, _)| ix)
        .collect();
    let from = visible[0];
    assert!(from > 0, "the first tabs scrolled out of view");
    let to = from + 2;
    assert!(visible.contains(&to));
    let a = visual
        .debug_bounds(selector(format!("title-tab-{}", order[from])))
        .unwrap();
    let b = visual
        .debug_bounds(selector(format!("title-tab-{}", order[to])))
        .unwrap();
    drag(visual, a.center(), b.center());
    window
        .update(visual, |shell, _, cx| {
            let tabs = project_tabs(shell, "/work/gespan", cx);
            assert_eq!(
                tabs.iter()
                    .position(|t| *t == TitleTab::Session(order[from])),
                Some(to),
                "lands on the slot under the pointer"
            );
        })
        .unwrap();
}

#[gpui::test]
fn every_projects_tabs_share_the_strip(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, other, here) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(1200.), px(700.)));
    // Many tabs of another project: they take their share, so the strip
    // narrows every tab instead of running past its end.
    let away = window
        .update(visual, |shell, _, cx| {
            (0..8)
                .map(|_| {
                    let summary = locked(&shell.store)
                        .unwrap()
                        .create("codex", "/work/another-project")
                        .unwrap();
                    let id = summary.id;
                    shell.add(summary, cx);
                    let active = shell.workspace.active;
                    shell.workspace.open(id);
                    shell.workspace.active = active;
                    shell.invalidate_chrome(cx);
                    id
                })
                .collect::<Vec<_>>()
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    visual.run_until_parked();
    let width = |visual: &mut VisualTestContext, id: i64| {
        visual
            .debug_bounds(Box::leak(format!("title-tab-{id}").into_boxed_str()))
            .unwrap_or_else(|| panic!("tab {id} drawn"))
            .size
            .width
    };
    // The selected tab stays expanded; every other tab, this project's or
    // another's, takes the same share of the rest.
    assert!((width(visual, here) - px(SELECTED_TAB_WIDTH)).abs() <= px(1.));
    let theirs = width(visual, other);
    assert!(
        theirs < px(SELECTED_TAB_WIDTH),
        "the strip is shared: {theirs:?}"
    );
    for id in &away {
        assert!((width(visual, *id) - theirs).abs() <= px(1.), "tab {id}");
    }
    let max = window
        .update(visual, |shell, _, _| shell.tab_scroll.max_offset().x)
        .unwrap();
    assert_eq!(max, px(0.), "ten tabs fit without scrolling");
}

#[gpui::test]
fn reordering_moves_only_the_dragged_tab(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, other, here) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    set_layout(window, "all", visual);
    window
        .update(visual, |shell, _, cx| {
            let before = shell.global_strip_tabs(cx);
            let last = before.last().unwrap().clone();
            shell.reorder_title_tab(&last, 0, cx);
            let after = shell.global_strip_tabs(cx);
            assert_eq!(after[0], last);
            assert_eq!(after.len(), before.len());
            assert_eq!(
                after[1..],
                before[..before.len() - 1],
                "the rest keep their order"
            );
            assert!(after.contains(&TitleTab::Session(other)));
            assert!(after.contains(&TitleTab::Session(here)));
        })
        .unwrap();
}

#[gpui::test]
fn a_full_strip_keeps_the_selected_tab_open_and_closable(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(900.), px(700.)));
    // So many tabs that every other one is squeezed to its mark.
    let crowd = window
        .update(visual, |shell, _, cx| {
            (0..40)
                .map(|_| {
                    let summary = locked(&shell.store)
                        .unwrap()
                        .create("codex", "/work/gespan")
                        .unwrap();
                    let id = summary.id;
                    shell.add(summary, cx);
                    let active = shell.workspace.active;
                    shell.workspace.open(id);
                    shell.workspace.active = active;
                    shell.invalidate_chrome(cx);
                    id
                })
                .collect::<Vec<_>>()
        })
        .unwrap();
    let settle = |visual: &mut VisualTestContext| {
        visual.run_until_parked();
        visual.refresh().unwrap();
        visual.run_until_parked();
    };
    settle(visual);
    let bounds = |visual: &mut VisualTestContext, name: String| {
        visual.debug_bounds(Box::leak(name.into_boxed_str()))
    };
    // The selected tab stays expanded: its project, title and close button.
    let tab = bounds(visual, format!("title-tab-{here}")).expect("the selected tab is drawn");
    assert!(
        (tab.size.width - px(SELECTED_TAB_WIDTH)).abs() <= px(2.),
        "expanded: {tab:?}"
    );
    assert!(bounds(visual, format!("title-tab-project-name-{here}")).is_some());
    let close = bounds(visual, format!("close-title-tab-{here}")).expect("selected tab closes");
    assert!(
        tab.contains(&close.center()),
        "{close:?} sits on its tab {tab:?}"
    );
    // The others are select-only plates, so a click on one never closes it.
    let mut others = 0;
    for id in &crowd {
        if let Some(other) = bounds(visual, format!("title-tab-{id}")) {
            assert!(
                other.size.width < px(TAB_CLOSE_MIN_WIDTH),
                "tab {id}: {other:?}"
            );
            assert!(
                bounds(visual, format!("close-title-tab-{id}")).is_none(),
                "tab {id}"
            );
            others += 1;
        }
    }
    assert!(others > 10, "{others} squeezed tabs on screen");
    // Closing it selects another, which expands in its place.
    visual.simulate_mouse_move(close.center(), None, Default::default());
    visual.simulate_click(close.center(), Default::default());
    settle(visual);
    let next = window
        .update(visual, |shell, _, _| {
            assert!(!shell.workspace.tabs.contains(&here), "closed");
            shell
                .workspace
                .active_tab()
                .expect("another tab is selected")
        })
        .unwrap();
    let next_tab = bounds(visual, format!("title-tab-{next}")).expect("drawn");
    assert!(
        (next_tab.size.width - px(SELECTED_TAB_WIDTH)).abs() <= px(2.),
        "{next_tab:?}"
    );
    assert!(bounds(visual, format!("close-title-tab-{next}")).is_some());
}

#[gpui::test]
fn a_roomy_strip_still_gives_every_tab_the_same_width(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, other, here) = window(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(1600.), px(800.)));
    visual.run_until_parked();
    visual.refresh().unwrap();
    visual.run_until_parked();
    let width = |visual: &mut VisualTestContext, id: i64| {
        visual
            .debug_bounds(Box::leak(format!("title-tab-{id}").into_boxed_str()))
            .unwrap()
            .size
            .width
    };
    // Two tabs fit at full width: the selected one is no wider.
    assert_eq!(width(visual, here), px(crate::theme::TITLE_TAB_MAX_WIDTH));
    assert_eq!(width(visual, other), width(visual, here));
}
