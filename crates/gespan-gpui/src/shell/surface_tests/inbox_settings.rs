//! The Inbox and Services settings pages, opened from the shell: the per-repo
//! review switches, connections and the services picker.
use super::*;
use crate::settings::Section;
use gespan_core::inbox::{OptionRow, Status};

fn inbox_page(cx: &mut TestAppContext) -> (WindowHandle<Shell>, VisualTestContext) {
    settings_page(Section::Inbox, cx)
}

fn connections_page(cx: &mut TestAppContext) -> (WindowHandle<Shell>, VisualTestContext) {
    settings_page(Section::Services, cx)
}

fn settings_page(
    section: Section,
    cx: &mut TestAppContext,
) -> (WindowHandle<Shell>, VisualTestContext) {
    cx.update(crate::shell::bind_keys);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = crate::shell::tests::window(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(gpui::size(px(1500.), px(2200.)));
    window
        .update(&mut visual, |shell, w, cx| {
            shell.open_settings(section, w, cx)
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    (window, visual)
}

fn click(visual: &mut VisualTestContext, target: String) {
    let target: &'static str = target.leak();
    visual.refresh().unwrap();
    let bounds = visual
        .debug_bounds(target)
        .unwrap_or_else(|| panic!("{target} is not on screen"));
    visual.simulate_click(bounds.center(), Default::default());
    visual.run_until_parked();
    visual.refresh().unwrap();
}

#[gpui::test]
fn settings_opens_the_connect_dialog_in_place_for_each_provider(cx: &mut TestAppContext) {
    let (window, mut visual) = connections_page(cx);
    let visual = &mut visual;
    for provider in ["gitlab", "azuredevops", "jira", "plane", "linear"] {
        // Nothing is connected: the empty page's Add connection opens
        // the picker, and its Connect closes it for the dialog.
        click(visual, "settings-add-connection".into());
        assert!(visual.debug_bounds("settings-services-picker").is_some());
        click(visual, format!("settings-picker-connect-{provider}"));
        assert!(visual.debug_bounds("settings-services-picker").is_none());
        assert!(
            visual.debug_bounds("inbox-connect-dialog").is_some(),
            "{provider} opens the dialog"
        );
        window
            .update(visual, |shell, _, cx| {
                assert!(shell.settings.is_some(), "{provider} stays in Settings");
                assert_eq!(shell.active_app_view, None);
                assert!(
                    shell
                        .inbox
                        .as_ref()
                        .unwrap()
                        .read(cx)
                        .connecting_to(provider)
                );
            })
            .unwrap();
        // Escape closes the dialog alone, in the field that has focus.
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("inbox-connect-dialog").is_none());
        window
            .update(visual, |shell, _, _| assert!(shell.settings.is_some()))
            .unwrap();
    }
}

#[gpui::test]
fn the_inbox_view_does_not_show_a_dialog_opened_from_settings(cx: &mut TestAppContext) {
    let (window, mut visual) = connections_page(cx);
    let visual = &mut visual;
    click(visual, "settings-add-connection".into());
    click(visual, "settings-picker-connect-plane".into());
    window
        .update(visual, |shell, w, cx| {
            shell.close_settings(w, cx);
            shell.open_inbox(w, cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(visual.debug_bounds("inbox-connect-dialog").is_none());
}

/// The system code reviews the Shell holds, as (repo, enabled, folder).
fn reviews(
    window: WindowHandle<Shell>,
    visual: &mut VisualTestContext,
) -> Vec<(String, bool, String)> {
    window
        .update(visual, |shell, _, _| {
            let service = shell
                .automation_state
                .service
                .clone()
                .expect("automations open");
            let reviews = service.lock().unwrap().code_reviews().unwrap();
            reviews
                .into_iter()
                .map(|a| {
                    let repo = gespan_core::automations::system::reviewed_repo(&a)
                        .unwrap()
                        .to_string();
                    (repo, a.enabled, a.cwd)
                })
                .collect()
        })
        .unwrap()
}

#[gpui::test]
fn a_switch_flipped_before_automations_open_still_turns_review_on(cx: &mut TestAppContext) {
    let (window, mut visual) = inbox_page(cx);
    let visual = &mut visual;
    window
        .update(visual, |shell, _, cx| {
            // As at launch: automations have not opened yet.
            shell.automation_state.service = None;
            shell.set_code_review("github:acme/app".into(), "/work/app".into(), true, cx);
        })
        .unwrap();
    visual.run_until_parked();
    assert_eq!(
        reviews(window, visual),
        [("github:acme/app".to_string(), true, "/work/app".to_string())]
    );
}

/// Settings › Git › Code review's row for the `ix`th repo.
fn review_row(visual: &mut gpui::VisualTestContext, ix: usize) -> gpui::Bounds<gpui::Pixels> {
    let selector: &'static str = format!("settings-review-row-{ix}").leak();
    visual.debug_bounds(selector).expect("a row per repo")
}

#[gpui::test]
fn code_review_is_turned_on_per_repo_in_one_folder(cx: &mut TestAppContext) {
    use gespan_core::inbox::ProjectRepo;
    let (window, mut visual) = inbox_page(cx);
    let visual = &mut visual;
    let repo = |name: &str, path: &str| ProjectRepo {
        provider: "github".into(),
        repo: name.into(),
        project_path: path.into(),
    };
    window
        .update(visual, |shell, _, cx| {
            shell.inbox.as_ref().unwrap().update(cx, |inbox, cx| {
                inbox.seed_repos(
                    vec![
                        repo("acme/app", "/work/app"),
                        repo("acme/two", "/work/two-a"),
                        repo("acme/two", "/work/two-b"),
                        repo("acme/web", ""),
                    ],
                    cx,
                )
            });
            shell.sync_settings(cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    // Rows in repo order: app (one folder), two (two clones), web (none),
    // as one table: each row in turn, no reviewer card before a review.
    assert_eq!(review_row(visual, 1).top(), review_row(visual, 0).bottom());
    assert_eq!(review_row(visual, 2).top(), review_row(visual, 1).bottom());
    assert!(visual.debug_bounds("settings-reviewer-0").is_none());
    assert!(visual.debug_bounds("settings-review-0").is_some());
    assert!(
        visual.debug_bounds("settings-review-1").is_none(),
        "two clones: no switch until one is picked"
    );
    assert!(visual.debug_bounds("settings-review-folder-1-0").is_some());
    assert!(
        visual.debug_bounds("settings-review-2").is_none(),
        "no folder, nothing to review in"
    );

    // Turning app on makes its system review in its folder.
    click(visual, "settings-review-0".into());
    assert_eq!(
        reviews(window, visual),
        [("github:acme/app".to_string(), true, "/work/app".to_string())]
    );
    // Its reviewer card, under the table, opens the review automation.
    let card = visual
        .debug_bounds("settings-reviewer-0")
        .expect("a reviewer card");
    assert!(card.top() > review_row(visual, 2).bottom());
    let open = visual.debug_bounds("settings-review-open-0").unwrap();
    assert!(card.contains(&open.center()));
    // Its reviewer Pilot is one click away, to see what it learned.
    assert!(
        visual.debug_bounds("settings-review-pilot-0").is_some(),
        "the review links its reviewer Pilot"
    );

    // Picking a clone lets two be turned on, in the picked folder.
    click(visual, "settings-review-folder-1-1".into());
    // Its switch sits in the same column as app's.
    let switch = |visual: &mut gpui::VisualTestContext, s| visual.debug_bounds(s).unwrap().left();
    assert_eq!(
        switch(visual, "settings-review-0"),
        switch(visual, "settings-review-1")
    );
    click(visual, "settings-review-1".into());
    let made = reviews(window, visual);
    assert!(
        made.contains(&(
            "github:acme/two".to_string(),
            true,
            "/work/two-b".to_string()
        )),
        "{made:?}"
    );

    // Switching to the other clone moves the running review there.
    click(visual, "settings-review-folder-1-0".into());
    let moved = reviews(window, visual);
    assert!(
        moved.contains(&(
            "github:acme/two".to_string(),
            true,
            "/work/two-a".to_string()
        )),
        "{moved:?}"
    );
    assert_eq!(moved.len(), 2, "moving never leaves a second review behind");

    // Each repo got one reviewer Pilot, working in the review's folder,
    // and none of them is listed with the user's Pilots.
    let reviewers = |window: WindowHandle<Shell>, visual: &mut VisualTestContext| {
        window
            .update(visual, |shell, _, cx| {
                let pilots = shell.pilot_manager().read(cx);
                let names: Vec<String> = pilots.names().into_iter().map(|(id, _)| id).collect();
                pilots
                    .roster
                    .pilots
                    .iter()
                    .filter_map(|p| {
                        assert!(!names.contains(&p.id), "a reviewer was listed");
                        Some((p.reviewed_repo()?.to_string(), p.projects.clone()))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap()
    };
    assert_eq!(
        reviewers(window, visual),
        [
            ("github:acme/app".to_string(), vec!["/work/app".to_string()]),
            (
                "github:acme/two".to_string(),
                vec!["/work/two-a".to_string()]
            ),
        ]
    );

    // Off pauses it: kept, with its history, but not running.
    click(visual, "settings-review-0".into());
    assert!(reviews(window, visual).contains(&(
        "github:acme/app".to_string(),
        false,
        "/work/app".to_string()
    )));
    assert_eq!(
        reviewers(window, visual).len(),
        2,
        "pausing keeps the reviewer and what it learned"
    );

    // A second clone of app appears: its folder needs a pick again, but
    // the review it has keeps its switch, so it can still be turned on
    // or off here.
    window
        .update(visual, |shell, _, cx| {
            shell.inbox.as_ref().unwrap().update(cx, |inbox, cx| {
                inbox.seed_repos(
                    vec![
                        repo("acme/app", "/work/app"),
                        repo("acme/app", "/work/app-clone"),
                        repo("acme/two", "/work/two-a"),
                        repo("acme/two", "/work/two-b"),
                    ],
                    cx,
                )
            });
            shell.sync_settings(cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(visual.debug_bounds("settings-review-folder-0-1").is_some());
    assert!(
        visual.debug_bounds("settings-review-0").is_some(),
        "a review that exists always keeps its switch"
    );
    click(visual, "settings-review-0".into());
    assert!(reviews(window, visual).contains(&(
        "github:acme/app".to_string(),
        true,
        "/work/app".to_string()
    )));
}

#[gpui::test]
fn linear_teams_are_picked_in_settings_once_connected(cx: &mut TestAppContext) {
    let (window, mut visual) = connections_page(cx);
    let visual = &mut visual;
    assert!(visual.debug_bounds("settings-linear-teams").is_none());
    // A toggle refetches, and this test has no Linear to answer: seed again.
    let seed = |visual: &mut VisualTestContext| {
        window
            .update(visual, |shell, _, cx| {
                shell.inbox.as_ref().unwrap().update(cx, |inbox, cx| {
                    inbox.seed_linear_teams(
                        Status {
                            connected: true,
                            ..Default::default()
                        },
                        ["Web", "Mobile"]
                            .map(|name| OptionRow {
                                id: name.to_lowercase(),
                                name: name.into(),
                                key: name[..3].to_uppercase(),
                            })
                            .to_vec(),
                        cx,
                    )
                });
                shell.sync_settings(cx);
            })
            .unwrap();
        visual.run_until_parked();
    };
    seed(visual);
    click(visual, "settings-linear-team-1".into());
    let hidden = |window: WindowHandle<Shell>, visual: &mut VisualTestContext| {
        window
            .update(visual, |shell, _, cx| {
                shell
                    .inbox
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .hidden_linear_teams()
                    .to_vec()
            })
            .unwrap()
    };
    assert_eq!(hidden(window, visual), ["mobile"]);
    seed(visual);
    click(visual, "settings-linear-team-1".into());
    assert!(hidden(window, visual).is_empty());
}

#[gpui::test]
fn settings_inbox_holds_no_services_and_points_to_connections(cx: &mut TestAppContext) {
    let (window, mut visual) = inbox_page(cx);
    let visual = &mut visual;
    for provider in ["github", "gitlab", "azuredevops", "jira", "plane", "linear"] {
        assert!(
            visual
                .debug_bounds(format!("settings-connect-{provider}").leak())
                .is_none(),
            "{provider} is set up in Connections now"
        );
    }
    assert!(visual.debug_bounds("settings-add-connection").is_none());
    click(visual, "settings-open-connections".into());
    window
        .update(visual, |shell, _, cx| {
            assert_eq!(
                shell.settings.as_ref().unwrap().read(cx).section,
                Section::Services
            )
        })
        .unwrap();
    assert!(visual.debug_bounds("settings-services-empty").is_some());
}

#[gpui::test]
fn git_without_a_host_opens_settings_connections(cx: &mut TestAppContext) {
    cx.update(crate::shell::bind_keys);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, _, _) = crate::shell::tests::window(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let visual = &mut visual;
    visual.simulate_resize(gpui::size(px(1500.), px(1000.)));
    window
        .update(visual, |shell, w, cx| shell.open_inbox(w, cx))
        .unwrap();
    visual.run_until_parked();
    click(visual, "git-open-connections".into());
    window
        .update(visual, |shell, _, cx| {
            let settings = shell.settings.as_ref().expect("Settings opens");
            assert_eq!(settings.read(cx).section, Section::Services);
            assert!(
                !shell
                    .inbox
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .connections_menu_open()
            );
        })
        .unwrap();
}

#[gpui::test]
fn the_picker_filters_by_chip_and_closes_on_escape(cx: &mut TestAppContext) {
    let (_, mut visual) = connections_page(cx);
    let visual = &mut visual;
    click(visual, "settings-add-connection".into());
    assert!(visual.debug_bounds("settings-picker-github").is_some());
    click(visual, "settings-services-chip-issues".into());
    assert!(visual.debug_bounds("settings-picker-github").is_none());
    assert!(visual.debug_bounds("settings-picker-linear").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(visual.debug_bounds("settings-services-picker").is_none());
}

#[gpui::test]
fn the_reviewer_cards_open_buttons_reach_the_pilot_and_the_automation(cx: &mut TestAppContext) {
    let (window, mut visual) = inbox_page(cx);
    let visual = &mut visual;
    window
        .update(visual, |shell, _, cx| {
            shell.inbox.as_ref().unwrap().update(cx, |inbox, cx| {
                inbox.seed_repos(
                    vec![gespan_core::inbox::ProjectRepo {
                        provider: "github".into(),
                        repo: "acme/app".into(),
                        project_path: "/work/app".into(),
                    }],
                    cx,
                )
            });
            shell.sync_settings(cx);
        })
        .unwrap();
    visual.run_until_parked();
    click(visual, "settings-review-0".into());
    let state = |window: WindowHandle<Shell>, visual: &mut VisualTestContext| {
        window
            .update(visual, |shell, _, cx| {
                let pilots = shell.pilot_manager().read(cx);
                let reviewer = pilots
                    .roster
                    .pilots
                    .iter()
                    .find_map(|p| p.reviewed_repo().is_some().then(|| p.id.clone()));
                (
                    shell.settings.is_some(),
                    shell.automations.is_some(),
                    pilots.active.clone(),
                    reviewer,
                )
            })
            .unwrap()
    };
    let (_, automations, _, reviewer) = state(window, visual);
    assert!(!automations, "the Automations page isn't open yet");
    // The Pilot row's Open shows the reviewer Pilot, not Automations.
    click(visual, "settings-review-pilot-0".into());
    let (settings, automations, active, _) = state(window, visual);
    assert!(!settings && !automations);
    assert_eq!(active, reviewer, "the reviewer Pilot is shown");
    // Back in Settings, the automation row's Open shows Automations.
    window
        .update(visual, |shell, w, cx| {
            shell.open_settings(Section::Inbox, w, cx)
        })
        .unwrap();
    visual.run_until_parked();
    click(visual, "settings-review-open-0".into());
    let (settings, automations, _, _) = state(window, visual);
    assert!(!settings && automations, "Automations is shown");
}

#[gpui::test]
fn a_narrow_code_review_table_stacks_each_row_and_still_turns_on(cx: &mut TestAppContext) {
    let (window, mut visual) = inbox_page(cx);
    let visual = &mut visual;
    window
        .update(visual, |shell, _, cx| {
            shell.inbox.as_ref().unwrap().update(cx, |inbox, cx| {
                inbox.seed_repos(
                    vec![gespan_core::inbox::ProjectRepo {
                        provider: "github".into(),
                        repo: "acme/app".into(),
                        project_path: "/work/app".into(),
                    }],
                    cx,
                )
            });
            shell.sync_settings(cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    let wide = review_row(visual, 0);
    assert!(visual.debug_bounds("settings-review-head").is_some());
    // A pane too narrow for the columns: no header, and the repo, folder
    // and status stack, so the row grows instead of cutting names short.
    visual.simulate_resize(gpui::size(px(600.), px(2200.)));
    visual.run_until_parked();
    visual.refresh().unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(visual.debug_bounds("settings-review-head").is_none());
    let narrow = review_row(visual, 0);
    assert!(narrow.size.height > wide.size.height, "{wide:?} {narrow:?}");
    // The switch still sits in the row and turns the review on.
    let switch = visual.debug_bounds("settings-review-0").unwrap();
    assert!(narrow.contains(&switch.center()));
    click(visual, "settings-review-0".into());
    assert_eq!(
        reviews(window, visual),
        [("github:acme/app".to_string(), true, "/work/app".to_string())]
    );
}
