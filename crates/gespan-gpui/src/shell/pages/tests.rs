//! How pages behave in a real shell, whichever route reaches them: what
//! leaving each one does, which window owns Automations and Flows, where
//! Escape goes, which tabs are saved and which pages a setting hides.
use super::super::*;
use crate::workspace::{AppView, TitleTab, Workspace};
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

const ALL: [AppView; 7] = [
    AppView::Home,
    AppView::MyTasks,
    AppView::Inbox,
    AppView::Automations,
    AppView::Flows,
    AppView::Board,
    AppView::Notes,
];

/// A wide window with the sidebar open, every page turned on, and the chat
/// the window opened with.
fn setup(cx: &mut TestAppContext) -> (WindowHandle<Shell>, i64) {
    cx.update(crate::flows::show_for_test);
    setup_with_flows_hidden(cx)
}

/// `setup`, with the Flows page hidden as it is in the app today.
fn setup_with_flows_hidden(cx: &mut TestAppContext) -> (WindowHandle<Shell>, i64) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, session) = super::super::tests::window(cx);
    cx.simulate_window_resize(window.into(), gpui::size(px(1500.), px(900.)));
    window
        .update(cx, |shell, window, cx| {
            shell.workspace.sidebar_visible = true;
            shell.workspace.preferences.notes = true;
            shell.workspace.preferences.board = true;
            shell.workspace.sidebar_inbox_visible = true;
            shell.workspace.sidebar_automations_visible = true;
            shell.apply_preferences(cx);
            shell.open(session, window, cx);
            shell.layout_changed(cx);
        })
        .unwrap();
    cx.run_until_parked();
    (window, session)
}

#[derive(Clone, Copy, Debug)]
enum Route {
    TitleTab,
    Rail,
}

fn click(visual: &mut VisualTestContext, selector: String) {
    visual.refresh().unwrap();
    let selector: &'static str = Box::leak(selector.into_boxed_str());
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is on screen"));
    visual.simulate_click(bounds.center(), Default::default());
    visual.run_until_parked();
}

fn open(window: WindowHandle<Shell>, view: AppView, route: Route, visual: &mut VisualTestContext) {
    match route {
        Route::TitleTab => {
            window
                .update(visual, |shell, window, cx| {
                    shell.open_title_tab(&TitleTab::App(view), window, cx)
                })
                .unwrap();
            visual.run_until_parked();
        }
        Route::Rail => click(visual, format!("sidebar-navigation-{}", view.label())),
    }
}

fn active(window: WindowHandle<Shell>, visual: &mut VisualTestContext) -> Option<AppView> {
    window
        .read_with(visual, |shell, _| shell.active_app_view)
        .unwrap()
}

/// What each page's leave step changes, read from the page: true while it
/// still thinks it is on screen (or, for Notes, while an edit waits for its
/// delayed save).
fn on_screen(shell: &Shell, view: AppView, cx: &App) -> bool {
    match view {
        AppView::Notes => shell
            .notes
            .as_ref()
            .unwrap()
            .read(cx)
            .save_waiting_for_test(),
        AppView::Board => shell.board.as_ref().unwrap().read(cx).shown_for_test(),
        AppView::Automations => shell
            .automations
            .as_ref()
            .unwrap()
            .read(cx)
            .shown_for_test(),
        AppView::Home => shell.home.as_ref().unwrap().read(cx).ticking_for_test(),
        other => panic!("{other:?} has no leave step"),
    }
}

#[derive(Clone, Copy, Debug)]
enum Leave {
    ToChat,
    ByRail,
    Close,
}

#[gpui::test]
fn leaving_each_page_runs_its_hidden_step(cx: &mut TestAppContext) {
    let (window, session) = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    for view in [
        AppView::Notes,
        AppView::Board,
        AppView::Automations,
        AppView::Home,
    ] {
        for leave in [Leave::ToChat, Leave::ByRail, Leave::Close] {
            open(window, view, Route::TitleTab, visual);
            window
                .update(visual, |shell, _, cx| {
                    if let (AppView::Notes, Some(notes)) = (view, &shell.notes) {
                        notes.update(cx, |notes, cx| notes.edit_for_test(cx));
                    }
                })
                .unwrap();
            let before = window
                .read_with(visual, |shell, cx| on_screen(shell, view, cx))
                .unwrap();
            assert!(before, "{view:?} is on screen before leaving");
            match leave {
                Leave::ToChat => {
                    window
                        .update(visual, |shell, window, cx| {
                            shell.open_title_tab(&TitleTab::Session(session), window, cx)
                        })
                        .unwrap();
                    visual.run_until_parked();
                }
                Leave::ByRail => click(visual, "sidebar-navigation-My tasks".into()),
                Leave::Close => {
                    window
                        .update(visual, |shell, window, cx| shell.close_app_view(window, cx))
                        .unwrap();
                    visual.run_until_parked();
                }
            }
            assert_ne!(active(window, visual), Some(view), "{view:?} {leave:?}");
            let after = window
                .read_with(visual, |shell, cx| on_screen(shell, view, cx))
                .unwrap();
            assert!(!after, "leaving {view:?} by {leave:?} runs its leave step");
        }
    }
}

/// The hand-over itself needs a first window to run on; two windows in one
/// test app keep taking activation from each other, so this pins the half
/// the page code decides: a second window never opens them itself.
#[gpui::test]
fn a_second_window_never_opens_automations_or_flows_itself(cx: &mut TestAppContext) {
    let (window, _) = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    window
        .update(visual, |shell, _, cx| {
            shell.secondary = true;
            // No first window to hand to: the request goes nowhere.
            crate::windows::remove(cx.entity_id(), cx);
        })
        .unwrap();
    for view in [AppView::Automations, AppView::Flows] {
        window
            .update(visual, |shell, window, cx| {
                shell.show_app_view(view, window, cx)
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(
            active(window, visual),
            None,
            "{view:?} is the first window's"
        );
    }
    window
        .update(visual, |shell, window, cx| shell.open_board(window, cx))
        .unwrap();
    visual.run_until_parked();
    assert_eq!(
        active(window, visual),
        Some(AppView::Board),
        "Board opens in place"
    );
}

#[gpui::test]
fn escape_reaches_layered_pages(cx: &mut TestAppContext) {
    let (window, _) = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let mut stayed = Vec::new();
    for view in ALL {
        open(window, view, Route::TitleTab, visual);
        assert_eq!(active(window, visual), Some(view));
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        if active(window, visual) == Some(view) {
            stayed.push(view);
            window
                .update(visual, |shell, window, cx| shell.close_app_view(window, cx))
                .unwrap();
            visual.run_until_parked();
        }
    }
    // Escape closes Pull requests, Automations and Flows when nothing of
    // theirs is open. Board always keeps it; Home, My tasks and Notes keep
    // it too, as they do today.
    assert_eq!(
        stayed,
        [
            AppView::Home,
            AppView::MyTasks,
            AppView::Board,
            AppView::Notes
        ],
        "pages that kept Escape"
    );
}

#[gpui::test]
fn each_page_opens_from_its_title_tab_and_the_rail(cx: &mut TestAppContext) {
    let (window, _) = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    for route in [Route::TitleTab, Route::Rail] {
        for view in ALL {
            window
                .update(visual, |shell, window, cx| shell.close_app_view(window, cx))
                .unwrap();
            visual.run_until_parked();
            open(window, view, route, visual);
            assert_eq!(active(window, visual), Some(view), "{view:?} by {route:?}");
            let focused = window
                .update(visual, |shell, window, cx| {
                    let handle = match view {
                        AppView::Home => shell.home.as_ref().map(|v| v.focus_handle(cx)),
                        AppView::MyTasks => shell.my_tasks.as_ref().map(|v| v.focus_handle(cx)),
                        AppView::Inbox => shell.inbox.as_ref().map(|v| v.focus_handle(cx)),
                        AppView::Notes => shell.notes.as_ref().map(|v| v.focus_handle(cx)),
                        AppView::Automations => {
                            shell.automations.as_ref().map(|v| v.focus_handle(cx))
                        }
                        AppView::Flows => shell.flows.as_ref().map(|v| v.focus_handle(cx)),
                        AppView::Board => shell.board.as_ref().map(|v| v.focus_handle(cx)),
                    };
                    handle.is_some_and(|handle| handle.contains_focused(window, cx))
                })
                .unwrap();
            assert!(focused, "{view:?} by {route:?} takes focus");
        }
    }
}

#[gpui::test]
fn only_saved_pages_are_written(cx: &mut TestAppContext) {
    let (window, _) = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    for view in ALL {
        open(window, view, Route::TitleTab, visual);
    }
    let saved = window
        .update(visual, |shell, _, cx| {
            shell.persist(cx);
            shell.latest_state.lock().unwrap().clone()
        })
        .unwrap();
    let restored = Workspace::restore(Some(&saved), &[], "/work/gespan");
    let pages: Vec<_> = restored
        .title_order
        .iter()
        .filter_map(|tab| match tab {
            TitleTab::App(view) => Some(*view),
            _ => None,
        })
        .collect();
    assert_eq!(
        pages,
        [
            AppView::Inbox,
            AppView::Automations,
            AppView::Board,
            AppView::Notes
        ]
    );
}

#[gpui::test]
fn turned_off_pages_have_no_tab_and_no_rail_entry(cx: &mut TestAppContext) {
    let (window, _) = setup_with_flows_hidden(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    for view in ALL {
        open(window, view, Route::TitleTab, visual);
    }
    window
        .update(visual, |shell, window, cx| {
            shell.close_app_view(window, cx);
            shell.workspace.preferences.notes = false;
            shell.workspace.preferences.board = false;
            shell.workspace.sidebar_inbox_visible = false;
            shell.workspace.sidebar_automations_visible = false;
            shell.apply_preferences(cx);
            shell.invalidate_chrome(cx);
        })
        .unwrap();
    visual.run_until_parked();
    let tabs = window
        .read_with(visual, |shell, cx| {
            ALL.into_iter()
                .filter(|view| shell.visible_tabs(cx).contains(&TitleTab::App(*view)))
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(
        tabs,
        [
            AppView::Home,
            AppView::MyTasks,
            AppView::Inbox,
            AppView::Automations
        ],
        "settings hide Notes, Board and Flows from the strip; sidebar toggles do not"
    );
    visual.refresh().unwrap();
    let rail: Vec<_> = ALL
        .into_iter()
        .filter(|view| {
            let selector = format!("sidebar-navigation-{}", view.label());
            visual
                .debug_bounds(Box::leak(selector.into_boxed_str()))
                .is_some()
        })
        .collect();
    assert_eq!(rail, [AppView::Home, AppView::MyTasks]);
}

/// Saved workspaces name pages by these strings, and the strip's selectors
/// and the rail by these labels: the spec keeps both, and lists every page
/// once.
#[test]
fn the_spec_keeps_saved_names_and_labels() {
    let named: Vec<_> = AppView::ALL
        .into_iter()
        .map(|view| (serde_json::to_string(&view).unwrap(), view.spec().label))
        .collect();
    assert_eq!(
        named,
        [
            ("\"Home\"".to_string(), "Home"),
            ("\"MyTasks\"".to_string(), "My tasks"),
            ("\"Inbox\"".to_string(), "Pull requests"),
            ("\"Automations\"".to_string(), "Automations"),
            ("\"Flows\"".to_string(), "Flows"),
            ("\"Board\"".to_string(), "Board"),
            ("\"Notes\"".to_string(), "Notes"),
        ]
    );
    assert_eq!(ALL, AppView::ALL, "the tests' list is the spec's");
}

/// A page that Settings turns off has nothing left to stay on, whichever
/// page it is.
#[gpui::test]
fn turning_a_page_off_in_settings_closes_it(cx: &mut TestAppContext) {
    let (window, _) = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    for view in [AppView::Notes, AppView::Board] {
        open(window, view, Route::TitleTab, visual);
        window
            .update(visual, |shell, window, cx| {
                let mut prefs = shell.workspace.preferences.clone();
                match view {
                    AppView::Notes => prefs.notes = false,
                    _ => prefs.board = false,
                }
                shell.set_preferences(prefs, window, cx);
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(active(window, visual), None, "{view:?} closes once off");
        window
            .update(visual, |shell, window, cx| {
                let mut prefs = shell.workspace.preferences.clone();
                (prefs.notes, prefs.board) = (true, true);
                shell.set_preferences(prefs, window, cx);
            })
            .unwrap();
    }
}
