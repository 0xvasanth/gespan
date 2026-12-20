//! The workspace layouts: the side panel's tabs, edge and width across tab
//! types, and the sidebar's spring as tabs switch.
use super::*;
use crate::right_panel::RightTab;
use crate::{pilots::Pilots, shell::tests::window};
use gpui::{TestAppContext, WindowHandle};
use std::time::{Duration, Instant};

fn mixed_window(cx: &mut TestAppContext) -> (WindowHandle<Shell>, Entity<Pilots>, String, i64) {
    let (window, _, session) = window(cx);
    let (manager, id) = window
        .update(cx, |shell, w, cx| {
            let manager = shell.pilot_manager();
            manager.update(cx, |m, cx| {
                m.create(Vec::new(), w, cx);
                m.dismiss_settings(w, cx);
            });
            let id = manager.read(cx).active.clone().unwrap();
            (manager, id)
        })
        .unwrap();
    cx.run_until_parked();
    (window, manager, id, session)
}

#[gpui::test]
fn narrow_panels_keep_every_text_tab_in_their_row(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    window
        .update(cx, |shell, w, cx| {
            shell.toggle_right_panel(w, cx);
            shell.git.update(cx, |git, cx| {
                git.stats = Some(gespan_core::scm::DiffStats {
                    files: 550,
                    additions: 246_137,
                    deletions: 11_081,
                });
                cx.notify();
            });
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let selectors = [
        "right-panel-tab-Explorer",
        "right-panel-tab-Changes",
        "right-panel-tab-History",
    ];
    for boxy in [false, true] {
        for width in [420., 320., 220.] {
            window
                .update(visual, |shell, _, cx| {
                    shell.workspace.new_layout_boxy = boxy;
                    shell.workspace.right_panel_width = width;
                    shell
                        .right_panel
                        .as_ref()
                        .unwrap()
                        .update(cx, |panel, cx| panel.select(RightTab::Graph, cx));
                    shell.invalidate_chrome(cx);
                    cx.notify();
                })
                .unwrap();
            visual.run_until_parked();
            visual.refresh().unwrap();
            let context = format!("boxy {boxy}, {width}px");
            let strip = visual.debug_bounds("right-panel-tabs").unwrap();
            let tabs = selectors.map(|selector| visual.debug_bounds(selector).unwrap());
            // Even the largest diff stat leaves every tab inside the
            // strip, clear of the toggle.
            for pair in tabs.windows(2) {
                assert!(pair[0].right() <= pair[1].left(), "{context}");
            }
            assert!(tabs[0].left() >= strip.left(), "{context}");
            assert!(tabs[2].right() <= strip.right(), "{context}");
            let toggle = visual.debug_bounds("toggle-right-panel").unwrap();
            // The toggle ends the page head: above the panel when the
            // head spans it (boxy), beside it otherwise.
            assert!(
                toggle.bottom() <= strip.top() || toggle.right() <= strip.left(),
                "{context}: {toggle:?} {strip:?}"
            );
            assert_eq!(toggle.size.width, px(24.));
            assert!(
                visual.debug_bounds("project-diff-stat").is_none(),
                "{context}"
            );
            assert!(
                visual.debug_bounds("titlebar-file-search").is_none(),
                "{context}"
            );
            // A narrow tab still switches the pane.
            visual.simulate_click(tabs[0].center(), Default::default());
            visual.run_until_parked();
            window
                .update(visual, |shell, _, cx| {
                    assert_eq!(
                        shell.right_panel.as_ref().unwrap().read(cx).tab(),
                        RightTab::Files,
                        "{context}"
                    )
                })
                .unwrap();
        }
    }
}

#[gpui::test]
fn right_sidebar_width_and_visibility_follow_both_tab_types(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, manager, pilot, session) = mixed_window(cx);
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    window
        .update(visual, |shell, _, cx| {
            assert!(
                !shell.workspace.right_panel_open,
                "opening a Pilot respects the session's closed sidebar"
            );
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("right-panel-frame").is_none());
    let toggle = visual.debug_bounds("toggle-right-panel").unwrap();
    visual.simulate_click(toggle.center(), Default::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("pilot-overview-panel").is_some());
    let frame = visual.debug_bounds("right-panel-frame").unwrap();
    let bounds = visual.debug_bounds("right-panel-resize").unwrap();
    assert_eq!(bounds.size.width, px(6.));
    assert!((bounds.center().x - frame.left() - px(0.5)).abs() <= px(0.5));
    // Both halves of the transparent grab area must receive presses,
    // including the half outside the panel's clipped contents.
    for x in [bounds.left() + px(0.5), bounds.right() - px(0.5)] {
        let point = gpui::point(x, bounds.center().y);
        visual.simulate_mouse_down(point, MouseButton::Left, Default::default());
        window
            .update(visual, |shell, _, _| assert!(shell.right_resize.is_some()))
            .unwrap();
        visual.simulate_mouse_up(point, MouseButton::Left, Default::default());
        visual.run_until_parked();
    }
    let handle = visual.debug_bounds("right-panel-resize").unwrap().center();
    let end = handle - gpui::point(px(30.), px(0.));
    visual.simulate_mouse_down(handle, MouseButton::Left, Default::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Default::default());
    visual.simulate_mouse_up(end, MouseButton::Left, Default::default());
    visual.run_until_parked();
    let expanded = window
        .update(visual, |shell, _, _| shell.workspace.right_panel_width)
        .unwrap();
    let handle = visual.debug_bounds("right-panel-resize").unwrap().center();
    let end = handle + gpui::point(px(30.), px(0.));
    visual.simulate_mouse_down(handle, MouseButton::Left, Default::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Default::default());
    // The pointer is now over a Pilot detail layer that occludes mouse
    // events. Shrinking and releasing must still reach the shell.
    window
        .update(visual, |shell, _, _| {
            assert_eq!(shell.workspace.right_panel_width, expanded - 30.);
        })
        .unwrap();
    visual.simulate_mouse_up(
        end + gpui::point(px(20.), px(0.)),
        MouseButton::Left,
        Default::default(),
    );
    visual.run_until_parked();
    let pilot_bounds = visual.debug_bounds("right-panel-frame").unwrap();
    let width = window
        .update(visual, |shell, w, cx| {
            assert!(shell.right_resize.is_none());
            let width = shell.workspace.right_panel_width;
            assert_eq!(pilot_bounds.size.width, px(width));
            shell.open(session, w, cx);
            width
        })
        .unwrap();
    visual.run_until_parked();
    assert_eq!(
        visual.debug_bounds("right-panel-frame").unwrap(),
        pilot_bounds
    );
    assert!(visual.debug_bounds("pilot-overview-panel").is_none());
    let toggle = visual.debug_bounds("toggle-right-panel").unwrap();
    visual.simulate_click(toggle.center(), Default::default());
    visual.run_until_parked();
    window
        .update(visual, |_, w, cx| {
            manager.update(cx, |m, cx| m.open(&pilot, w, cx))
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("right-panel-frame").is_none());
    window
        .update(visual, |shell, _, _| {
            assert_eq!(shell.workspace.right_panel_width, width);
            let saved = crate::runtime::locked(&shell.store)
                .unwrap()
                .ui_state()
                .unwrap()
                .unwrap();
            let saved: crate::workspace::Workspace = serde_json::from_str(&saved).unwrap();
            assert_eq!(saved.right_panel_width, width);
            assert!(!saved.right_panel_open);
        })
        .unwrap();
}

#[gpui::test]
fn switching_tabs_keeps_the_same_sidebar_spring_and_clipped_contents(cx: &mut TestAppContext) {
    let (window, manager, pilot, session) = mixed_window(cx);
    cx.update(|cx| cx.set_reduce_motion(false));
    window
        .update(cx, |shell, w, cx| shell.toggle_right_panel(w, cx))
        .unwrap();
    for ms in [35, 70, 110] {
        window
            .update(cx, |shell, w, cx| {
                // Frozen, not started `ms` ago: on a slow runner the real
                // clock let the slide finish before the frame was drawn.
                let slide = shell.right_slide.as_ref().unwrap();
                slide.freeze_elapsed(Duration::from_millis(ms));
                let now = Instant::now();
                let before = slide.at(now);
                if shell.pilot_active(cx) {
                    shell.open(session, w, cx);
                } else {
                    manager.update(cx, |m, cx| m.open(&pilot, w, cx));
                }
                assert_eq!(
                    shell.right_slide.as_ref().unwrap().at(now),
                    before,
                    "tab switches preserve the spring's position and velocity"
                );
                assert!(shell.workspace.right_panel_open);
                cx.notify();
            })
            .unwrap();
        cx.update_window(window.into(), |_, w, cx| {
            w.simulate_next_frame(cx);
            w.draw(cx).clear(cx);
        })
        .unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        let frame = visual.debug_bounds("right-panel-frame").unwrap();
        let content = visual.debug_bounds("right-panel-content").unwrap();
        let width = window
            .update(visual, |shell, _, _| shell.workspace.right_panel_width)
            .unwrap();
        assert!(frame.size.width > px(0.) && frame.size.width < px(width));
        assert_eq!(content.size.width, px(width - 1.));
    }
    window
        .update(cx, |shell, w, cx| {
            shell.toggle_right_panel(w, cx);
            assert!(!shell.workspace.right_panel_open);
            assert_eq!(shell.right_slide.as_ref().unwrap().to, 0.);
            shell
                .right_slide
                .as_ref()
                .unwrap()
                .elapsed(Duration::from_millis(45));
            shell.open(session, w, cx);
            shell.toggle_right_panel(w, cx);
            assert!(shell.workspace.right_panel_open);
            assert_eq!(
                shell.right_slide.as_ref().unwrap().to,
                shell.workspace.right_panel_width
            );
            manager.update(cx, |m, cx| m.open(&pilot, w, cx));
            shell
                .right_slide
                .as_ref()
                .unwrap()
                .elapsed(Duration::from_secs(1));
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| assert!(shell.right_slide.is_none()))
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    assert_eq!(
        visual.debug_bounds("right-panel-frame").unwrap().size.width,
        px(window
            .update(visual, |shell, _, _| shell.workspace.right_panel_width)
            .unwrap())
    );
    assert!(visual.debug_bounds("pilot-overview-panel").is_some());
}

/// The rounded side panel's card takes its gap and borders beside its width:
/// the chat's room counts them, and the gap grows with the panel's slide so
/// the content card doesn't jump at its start and end.
#[gpui::test]
fn the_side_card_counts_its_gap_and_grows_it_with_the_slide(cx: &mut TestAppContext) {
    let (window, _, _) = window(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    window
        .update(cx, |shell, w, cx| {
            shell.toggle_right_panel(w, cx);
            assert!(shell.right_panel_shown(cx));
            let rounded = shell.narrowest_chat(false, cx);
            shell.workspace.new_layout_boxy = true;
            let boxy = shell.narrowest_chat(false, cx);
            assert_eq!(boxy - rounded, super::SIDE_CARD_ROOM);
            let full = shell.right_panel_width();
            for (drawn, gap) in [(0., 0.), (full / 2., 4.), (full, 8.)] {
                shell.right_drawn = drawn;
                assert_eq!(shell.side_card_gap(), gap, "{drawn} of {full}");
            }
        })
        .unwrap();
}
