//! One title strip for every project: each project's tabs side by side in
//! strip order, pins from any project share the deck, Pilot and worktree tabs
//! belong to their project, and shortcuts still walk only the current
//! project's tabs.
use super::*;
use crate::shell::tests::window;
use crate::workspace::TitleTab;
use gpui::TestAppContext;

fn add_session(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> i64 {
    let summary = locked(&shell.store)
        .unwrap()
        .create("codex", &shell.workspace.project)
        .unwrap();
    let id = summary.id;
    shell.add(summary, cx);
    let focus = shell.worktree_focus.get(&shell.workspace.project).cloned();
    shell.seed_worktree(id, focus.as_ref(), cx);
    shell.open(id, window, cx);
    id
}

pub(super) fn selector(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

/// Adds a tab for a new chat in `project` without leaving the current one.
pub(super) fn add_background_tab(shell: &mut Shell, project: &str, cx: &mut Context<Shell>) -> i64 {
    let summary = locked(&shell.store)
        .unwrap()
        .create("codex", project)
        .unwrap();
    let id = summary.id;
    shell.add(summary, cx);
    let active = shell.workspace.active;
    shell.workspace.open(id);
    shell.workspace.active = active;
    shell.invalidate_chrome(cx);
    id
}

pub(super) fn drawn(visual: &mut gpui::VisualTestContext, name: String) -> bool {
    visual.debug_bounds(selector(name)).is_some()
}

pub(super) fn settle(visual: &mut gpui::VisualTestContext) {
    visual.run_until_parked();
    visual.refresh().unwrap();
    visual.run_until_parked();
}

fn click(visual: &mut gpui::VisualTestContext, name: String) {
    let at = visual
        .debug_bounds(selector(name.clone()))
        .unwrap_or_else(|| panic!("{name} drawn"));
    visual.simulate_mouse_move(at.center(), None, Default::default());
    settle(visual);
    let at = visual.debug_bounds(selector(name)).unwrap();
    visual.simulate_click(at.center(), Default::default());
    settle(visual);
}

/// Starts a Pilot in `project`, then goes back to /work/gespan. Returns the
/// Pilot's id and its tab.
pub(super) fn pilot_in(
    window: gpui::WindowHandle<Shell>,
    project: &str,
    cx: &mut TestAppContext,
) -> (String, TitleTab) {
    let pilot = window
        .update(cx, |shell, w, cx| {
            shell.select_project(project.into(), w, cx);
            let manager = shell.pilot_manager();
            manager.update(cx, |m, cx| m.create(Vec::new(), w, cx));
            manager.read(cx).active.clone().unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    let tab = window
        .update(cx, |shell, w, cx| {
            let tab = shell.pilot_tab(pilot.clone());
            shell.select_project("/work/gespan".into(), w, cx);
            tab
        })
        .unwrap();
    cx.run_until_parked();
    (pilot, tab)
}

/// `project`'s tabs on the strip, in strip order.
pub(super) fn project_tabs(shell: &Shell, project: &str, cx: &App) -> Vec<TitleTab> {
    shell
        .global_strip_tabs(cx)
        .into_iter()
        .filter(|tab| shell.tab_project(tab, cx).as_deref() == Some(project))
        .collect()
}

#[gpui::test]
fn title_order_keeps_a_projects_tabs_together(cx: &mut TestAppContext) {
    let (window, other, here) = window(cx);
    let board = TitleTab::App(app_views::AppView::Board);
    window
        .update(cx, |shell, w, cx| {
            shell.workspace.preferences.board = true;
            shell.open_title_tab(&board, w, cx);
        })
        .unwrap();
    cx.run_until_parked();
    let second = window.update(cx, add_session).unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            shell.persist(cx);
            let order = &shell.workspace.title_order;
            let at = |tab: &TitleTab| order.iter().position(|t| t == tab).unwrap();
            let (first, second, board) = (
                at(&TitleTab::Session(here)),
                at(&TitleTab::Session(second)),
                at(&board),
            );
            assert_eq!(second, first + 1, "gespan's sessions sit together");
            assert!(
                board > second,
                "Board stays after the group it was opened behind"
            );
            assert!(at(&TitleTab::Session(other)) < first);
            // The session list follows the strip's new order.
            let sessions: Vec<i64> = order.iter().filter_map(TitleTab::session).collect();
            assert_eq!(shell.workspace.tabs, sessions);
        })
        .unwrap();
}

#[gpui::test]
fn pins_from_every_project_show_in_the_deck(cx: &mut TestAppContext) {
    let (window, other, here) = window(cx);
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(shell.workspace.project, "/work/gespan");
            shell.toggle_pin_tab(TitleTab::Session(other), cx);
            assert_eq!(shell.pinned_visible(cx), [TitleTab::Session(other)]);
            let strip = shell.global_strip_tabs(cx);
            assert!(
                !strip.contains(&TitleTab::Session(other)),
                "a pinned tab leaves the strip for the deck"
            );
            assert!(strip.contains(&TitleTab::Session(here)));
        })
        .unwrap();
}

#[gpui::test]
fn unloaded_sessions_stay_off_the_strip(cx: &mut TestAppContext) {
    let (window, other, here) = window(cx);
    window
        .update(cx, |shell, _, cx| {
            shell.session_summaries.remove(&other);
            let tabs = shell.global_strip_tabs(cx);
            assert!(!tabs.contains(&TitleTab::Session(other)));
            assert!(tabs.contains(&TitleTab::Session(here)));
            assert_eq!(shell.tab_project(&TitleTab::Session(other), cx), None);
        })
        .unwrap();
}

#[gpui::test]
fn shortcut_scope_is_unchanged(cx: &mut TestAppContext) {
    let (window, other, here) = window(cx);
    window
        .update(cx, |shell, _, cx| {
            let sessions: Vec<TitleTab> = shell
                .visible_tabs(cx)
                .into_iter()
                .filter(|tab| tab.session().is_some())
                .collect();
            assert_eq!(sessions, [TitleTab::Session(here)]);
            assert!(!shell.strip_tabs(cx).contains(&TitleTab::Session(other)));
            assert!(
                shell
                    .global_strip_tabs(cx)
                    .contains(&TitleTab::Session(other))
            );
        })
        .unwrap();
}

#[gpui::test]
fn a_pilot_tab_belongs_to_its_project_and_an_app_tab_to_none(cx: &mut TestAppContext) {
    let (window, _, _) = window(cx);
    window
        .update(cx, |shell, _, cx| {
            let pilot = TitleTab::Pilot {
                id: "p".into(),
                project: "/work/gespan".into(),
                worktree: "/work/gespan-pilot".into(),
            };
            assert_eq!(shell.tab_project(&pilot, cx), Some("/work/gespan".into()));
            assert_eq!(
                shell.tab_project(&TitleTab::App(app_views::AppView::Board), cx),
                None
            );
        })
        .unwrap();
}

#[gpui::test]
fn worktree_tabs_carry_no_branch_label(cx: &mut TestAppContext) {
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
    // The label used to spill over the next tab; the sidebar names the
    // branch instead.
    assert!(drawn(visual, format!("title-tab-{worktree}")));
    assert!(!drawn(visual, format!("title-tab-worktree-{worktree}")));
    assert!(!drawn(visual, format!("title-tab-worktree-{here}")));
}

#[gpui::test]
fn a_worktree_of_another_project_is_named_by_its_branch(cx: &mut TestAppContext) {
    let (window, _, _) = window(cx);
    let project = "/work/branch-label-project";
    let fix = "/work/branch-label-project-fix";
    crate::git_cache::remember(
        project,
        &gespan_core::git::Snapshot {
            worktrees: vec![
                gespan_core::git::Worktree {
                    path: project.into(),
                    branch: Some("main".into()),
                    main: true,
                    ..Default::default()
                },
                gespan_core::git::Worktree {
                    path: fix.into(),
                    branch: Some("fix-tabs".into()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    );
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(shell.workspace.project, "/work/gespan");
            let id = add_background_tab(shell, project, cx);
            shell.workspace.tab_workspaces.insert(id, fix.into());
            assert_eq!(
                crate::git_cache::worktree_branch(project, fix).as_deref(),
                Some("fix-tabs"),
                "the branch, resolved under the tab's own project"
            );
        })
        .unwrap();
}

#[gpui::test]
fn a_pilot_gone_from_the_roster_opens_its_project(cx: &mut TestAppContext) {
    let (window, other, _) = window(cx);
    let pilot = window
        .update(cx, |shell, w, cx| {
            shell.select_project("/work/another-project".into(), w, cx);
            let manager = shell.pilot_manager();
            manager.update(cx, |m, cx| m.create(Vec::new(), w, cx));
            manager.read(cx).active.clone().unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    let tab = window
        .update(cx, |shell, w, cx| {
            let tab = shell.pilot_tab(pilot.clone());
            shell.select_project("/work/gespan".into(), w, cx);
            shell
                .pilot_manager()
                .update(cx, |m, _| m.roster.pilots.retain(|p| p.id != pilot));
            tab
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| shell.open_title_tab(&tab, w, cx))
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(shell.workspace.project, "/work/another-project");
            assert_eq!(shell.workspace.active, Some(other), "its chat, not nothing");
            assert_eq!(shell.pilot_manager().read(cx).active, None);
        })
        .unwrap();
}

#[gpui::test]
fn pilot_tabs_in_a_worktree_carry_no_branch_label(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let pilot = window
        .update(cx, |shell, w, cx| {
            let manager = shell.pilot_manager();
            manager.update(cx, |m, cx| m.create(Vec::new(), w, cx));
            manager.read(cx).active.clone().unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let tab = shell.pilot_tab(pilot.clone());
            let at = shell
                .workspace
                .title_order
                .iter()
                .position(|t| *t == tab)
                .unwrap();
            shell.workspace.title_order[at] = TitleTab::Pilot {
                id: pilot.clone(),
                project: "/work/gespan".into(),
                worktree: "/work/gespan-pilot-fix".into(),
            };
            shell.invalidate_chrome(cx);
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    assert!(
        visual
            .debug_bounds(selector(format!("pilot-title-tab-{pilot}")))
            .is_some()
    );
    assert!(!drawn(visual, format!("title-tab-worktree-{pilot}")));
}

#[gpui::test]
fn a_pinned_session_of_another_project_switches_to_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, other, _) = window(cx);
    window
        .update(cx, |shell, _, cx| {
            shell.toggle_pin_tab(TitleTab::Session(other), cx)
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    click(visual, "pinned-tab-0".into());
    window
        .update(visual, |shell, _, _| {
            assert_eq!(shell.workspace.project, "/work/another-project");
            assert_eq!(shell.workspace.active, Some(other));
        })
        .unwrap();
}

/// Every project's tabs share the strip, so a Pilot tab there may belong to
/// another project: clicking it opens that tab and its project, not a new
/// tab for the same Pilot in this one.
#[gpui::test]
fn clicking_another_projects_pilot_tab_opens_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let (pilot, tab) = pilot_in(window, "/work/another-project", cx);
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    click(visual, format!("pilot-title-tab-{pilot}"));
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(shell.workspace.project, "/work/another-project");
            assert_eq!(shell.active_title_tab(cx), Some(tab.clone()));
            let pilots = shell
                .workspace
                .title_order
                .iter()
                .filter(|t| matches!(t, TitleTab::Pilot { id, .. } if *id == pilot))
                .count();
            assert_eq!(pilots, 1, "no second tab for the same Pilot");
        })
        .unwrap();
}

/// Its tab menu works on another project's Pilot tab: from the strip and
/// from the pinned deck, the menu keeps that exact tab and its project.
#[gpui::test]
fn another_projects_pilot_tab_menu_acts_on_that_tab(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let (_, tab) = pilot_in(window, "/work/another-project", cx);
    window
        .update(cx, |shell, w, cx| {
            let target = shell.tab_menu_target(&tab);
            assert!(target == MenuTarget::PilotTab(tab.clone()));
            shell.run_menu(target, "pin", None, w, cx);
            assert!(shell.tab_pinned(&tab), "pinned from the strip");
            // From the pinned deck: unpin, then close.
            shell.run_menu(shell.tab_menu_target(&tab), "unpin", None, w, cx);
            assert!(!shell.tab_pinned(&tab), "unpinned from the deck");
            shell.run_menu(shell.tab_menu_target(&tab), "close", None, w, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            assert!(!shell.workspace.title_order.contains(&tab));
            assert_eq!(shell.workspace.project, "/work/gespan");
        })
        .unwrap();
}

/// "Close Other Tabs" on another project's tab closes that project's other
/// tabs, and none of this project's.
#[gpui::test]
fn closing_others_from_another_projects_tab_keeps_this_projects_tabs(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let (_, tab) = pilot_in(window, "/work/another-project", cx);
    let other = window
        .update(cx, |shell, _, cx| {
            add_background_tab(shell, "/work/another-project", cx)
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| {
            assert!(
                shell
                    .global_strip_tabs(cx)
                    .contains(&TitleTab::Session(other))
            );
            shell.run_menu(shell.tab_menu_target(&tab), "others", None, w, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let strip = shell.global_strip_tabs(cx);
            assert!(strip.contains(&tab), "{strip:?}");
            assert!(!strip.contains(&TitleTab::Session(other)), "{strip:?}");
            let here = TitleTab::Session(shell.workspace.tab_of(here).unwrap());
            assert!(strip.contains(&here), "this project's tab stays: {strip:?}");
        })
        .unwrap();
}

/// The menu's bulk closes match a project however its path is written: a
/// tab whose folder has a trailing slash is still that project's.
#[gpui::test]
fn closing_others_matches_a_project_written_differently(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let (_, tab) = pilot_in(window, "/work/another-project", cx);
    let other = window
        .update(cx, |shell, _, cx| {
            add_background_tab(shell, "/work/another-project/", cx)
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| {
            let other = TitleTab::Session(other);
            assert!(shell.menu_tabs(&tab, cx).contains(&other));
            shell.run_menu(shell.tab_menu_target(&tab), "others", None, w, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let strip = shell.global_strip_tabs(cx);
            assert!(!strip.contains(&TitleTab::Session(other)), "{strip:?}");
        })
        .unwrap();
}

/// Its close button closes another project's Pilot tab too.
#[gpui::test]
fn closing_another_projects_pilot_tab_closes_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let (pilot, tab) = pilot_in(window, "/work/another-project", cx);
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    assert!(drawn(visual, format!("pilot-title-tab-{pilot}")));
    click(visual, "close-pilot-tab-button".into());
    window
        .update(visual, |shell, _, _| {
            assert!(!shell.workspace.title_order.contains(&tab));
            assert_eq!(shell.workspace.project, "/work/gespan");
        })
        .unwrap();
}

#[gpui::test]
fn a_pinned_pilot_of_another_project_switches_to_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let pilot = window
        .update(cx, |shell, w, cx| {
            shell.select_project("/work/another-project".into(), w, cx);
            let manager = shell.pilot_manager();
            manager.update(cx, |m, cx| m.create(Vec::new(), w, cx));
            manager.read(cx).active.clone().unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    let tab = window
        .update(cx, |shell, w, cx| {
            let tab = shell.pilot_tab(pilot.clone());
            assert!(shell.workspace.title_order.contains(&tab));
            shell.select_project("/work/gespan".into(), w, cx);
            shell.toggle_pin_tab(tab.clone(), cx);
            tab
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            assert_eq!(shell.workspace.project, "/work/gespan");
            assert_eq!(shell.workspace.active, Some(here));
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    click(visual, "pinned-tab-0".into());
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(shell.workspace.project, "/work/another-project");
            assert_eq!(
                shell.pilot_manager().read(cx).active.as_deref(),
                Some(pilot.as_str())
            );
            assert_eq!(shell.active_title_tab(cx), Some(tab.clone()));
            let pilots = shell
                .workspace
                .title_order
                .iter()
                .filter(|t| matches!(t, TitleTab::Pilot { id, .. } if *id == pilot))
                .count();
            assert_eq!(pilots, 1, "no second tab for the same Pilot");
        })
        .unwrap();
}

#[gpui::test]
fn archiving_a_project_drops_its_pilot_tabs(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, here) = window(cx);
    let (pilot, tab) = pilot_in(window, "/work/another-project", cx);
    window
        .update(cx, |shell, w, cx| {
            assert!(shell.workspace.title_order.contains(&tab));
            shell.toggle_pin_tab(tab.clone(), cx);
            shell.archive_project("/work/another-project", w, cx);
            assert!(!shell.workspace.title_order.contains(&tab));
            assert!(!shell.workspace.pinned_tabs.contains(&tab));
            assert!(!shell.workspace.tab_focused_at.contains_key(&tab));
            assert!(project_tabs(shell, "/work/another-project", cx).is_empty());
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    assert!(!drawn(visual, format!("pilot-title-tab-{pilot}")));
    assert!(drawn(visual, format!("title-tab-{here}")));
}

#[gpui::test]
fn a_saved_pilot_tab_of_an_unknown_project_stays_off_the_strip(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let (pilot, _) = pilot_in(window, "/work/gespan", cx);
    // An older build kept a removed project's Pilot tab, pinned and not.
    let stale = |project: &str| TitleTab::Pilot {
        id: pilot.clone(),
        project: project.into(),
        worktree: project.into(),
    };
    window
        .update(cx, |shell, _, cx| {
            shell.workspace.title_order.push(stale("/work/gone"));
            shell.workspace.title_order.push(stale("/work/pinned-gone"));
            shell.workspace.pinned_tabs.push(stale("/work/pinned-gone"));
            assert!(!shell.workspace.projects.iter().any(|p| p.contains("gone")));
            assert!(project_tabs(shell, "/work/gone", cx).is_empty());
            assert!(!shell.tab_drawable(&stale("/work/gone"), cx));
            assert!(
                !shell
                    .pinned_visible(cx)
                    .contains(&stale("/work/pinned-gone"))
            );
            assert!(!shell.visible_tabs(cx).contains(&stale("/work/gone")));
        })
        .unwrap();
}

#[gpui::test]
fn pins_of_another_windows_tabs_stay_out_of_this_deck(cx: &mut TestAppContext) {
    let (window, _, _) = window(cx);
    let (_, pilot) = pilot_in(window, "/work/gespan", cx);
    window
        .update(cx, |shell, _, cx| {
            shell.workspace.preferences.board = true;
            let board = TitleTab::App(app_views::AppView::Board);
            // Another window pinned these; this window's strip has neither.
            shell
                .workspace
                .title_order
                .retain(|t| *t != pilot && *t != board);
            shell.workspace.pinned_tabs.push(pilot.clone());
            shell.workspace.pinned_tabs.push(board.clone());
            assert!(shell.tab_drawable(&pilot, cx), "the Pilot itself exists");
            let deck = shell.pinned_visible(cx);
            assert!(!deck.contains(&pilot), "{deck:?}");
            assert!(!deck.contains(&board), "{deck:?}");
            // Once this window opens it too, its pin shows.
            shell.workspace.title_order.push(board.clone());
            assert!(shell.pinned_visible(cx).contains(&board));
        })
        .unwrap();
}

#[gpui::test]
fn a_pilot_in_the_current_folder_draws_before_the_sidebar_lists_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = window(cx);
    let pilot = window
        .update(cx, |shell, w, cx| {
            shell.select_project("/work/loose-folder".into(), w, cx);
            let manager = shell.pilot_manager();
            manager.update(cx, |m, cx| m.create(Vec::new(), w, cx));
            manager.read(cx).active.clone().unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    let tab = window
        .update(cx, |shell, _, cx| {
            let tab = shell.pilot_tab(pilot.clone());
            // Entering a folder lists it, so its Pilot draws.
            assert!(shell.tab_drawable(&tab, cx));
            assert!(shell.global_strip_tabs(cx).contains(&tab));
            // The current folder isn't listed yet (first-run setup, or before
            // its blank chat lands): its Pilot still draws.
            shell
                .workspace
                .projects
                .retain(|p| !p.contains("loose-folder"));
            assert_eq!(shell.workspace.project, "/work/loose-folder");
            assert!(shell.tab_drawable(&tab, cx));
            assert!(shell.global_strip_tabs(cx).contains(&tab));
            assert!(shell.visible_tabs(cx).contains(&tab));
            shell.invalidate_chrome(cx);
            tab
        })
        .unwrap();
    let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
    settle(visual);
    assert!(drawn(visual, format!("pilot-title-tab-{pilot}")));
    // Left behind unlisted, it is a stale tab and hides like one.
    window
        .update(cx, |shell, w, cx| {
            shell.select_project("/work/gespan".into(), w, cx);
            assert!(!shell.tab_drawable(&tab, cx));
            assert!(!shell.global_strip_tabs(cx).contains(&tab));
        })
        .unwrap();
}
