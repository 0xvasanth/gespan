//! Home inside a real shell: its sidebar entry, the tiles and links that
//! open each page, the range control, answering from it, and its empty
//! states.
use super::my_tasks_tests::{click, setup};
use super::*;
use crate::home::{Home, Range};
use crate::workspace::AppView;
use gespan_core::automations::{AutomationRun, Service};
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

fn open_home(window: WindowHandle<Shell>, visual: &mut VisualTestContext) {
    window
        .update(visual, |shell, window, cx| shell.open_home(window, cx))
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
}

fn view(window: WindowHandle<Shell>, visual: &mut VisualTestContext) -> Option<AppView> {
    window
        .read_with(visual, |shell, _| shell.active_app_view)
        .unwrap()
}

fn home(window: WindowHandle<Shell>, visual: &mut VisualTestContext) -> Entity<Home> {
    window
        .read_with(visual, |shell, _| shell.home.clone().expect("Home view"))
        .unwrap()
}

fn drawn(visual: &mut VisualTestContext, selector: &str) -> bool {
    let selector: &'static str = Box::leak(selector.to_string().into_boxed_str());
    visual.debug_bounds(selector).is_some()
}

/// A real automation service on a temporary database, so Runs can open.
fn with_service(window: WindowHandle<Shell>, visual: &mut VisualTestContext) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open(&dir.path().join("automations.db")).unwrap();
    window
        .update(visual, |shell, _, _| {
            shell.automation_state.service = Some(Arc::new(Mutex::new(service)));
        })
        .unwrap();
    dir
}

fn run(id: &str, status: &str, created_at: i64) -> AutomationRun {
    AutomationRun {
        id: id.into(),
        automation_id: "auto".into(),
        trigger: "manual".into(),
        scheduled_for: created_at,
        created_at,
        started_at: Some(created_at),
        completed_at: Some(created_at + 1_000),
        status: status.into(),
        session_id: None,
        error: None,
        event_key: None,
        event_kind: None,
        event: None,
        event_title: None,
        prompt: None,
        pilot_message_id: None,
    }
}

#[gpui::test]
fn home_is_the_first_page_icon_and_opens_the_page(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let bounds = |visual: &mut VisualTestContext, selector: &'static str| {
        visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector}"))
    };
    let home = bounds(visual, "sidebar-navigation-Home");
    let tasks = bounds(visual, "sidebar-navigation-Tasks");
    // In the top zone, above the projects, Home leads the pages as a
    // labelled row.
    assert!(home.bottom() <= bounds(visual, "rail-section-Projects").top());
    assert_eq!(home.left(), tasks.left());
    assert!(home.bottom() <= tasks.top(), "Home comes before Tasks");
    click(visual, "sidebar-navigation-Home");
    assert_eq!(view(window, visual), Some(AppView::Home));
    assert!(drawn(visual, "home-greeting"));
    assert!(drawn(visual, "home-summary"));
}

#[gpui::test]
fn each_tile_opens_its_page(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let _db = with_service(window, visual);

    open_home(window, visual);
    click(visual, "home-tile-needs-you");
    assert_eq!(view(window, visual), Some(AppView::MyTasks));

    open_home(window, visual);
    click(visual, "home-tile-runs");
    assert_eq!(view(window, visual), Some(AppView::Automations));
    let on_all_runs = window
        .read_with(visual, |shell, cx| {
            shell
                .automations
                .as_ref()
                .unwrap()
                .read(cx)
                .all_runs_chosen()
        })
        .unwrap();
    assert!(on_all_runs, "the tile lands on All runs");

    open_home(window, visual);
    click(visual, "home-tile-inbox");
    assert_eq!(view(window, visual), Some(AppView::Inbox));

    // Working now opens the sidebar's Agents panel and stays on Home.
    open_home(window, visual);
    assert!(!drawn(visual, "agents-panel"));
    click(visual, "home-tile-working");
    assert_eq!(view(window, visual), Some(AppView::Home));
    assert!(drawn(visual, "agents-panel"), "the Agents panel opened");
}

#[gpui::test]
fn the_panel_links_open_the_same_pages(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let _db = with_service(window, visual);
    open_home(window, visual);
    click(visual, "home-open-my-tasks");
    assert_eq!(view(window, visual), Some(AppView::MyTasks));
}

#[gpui::test]
fn switching_the_range_changes_the_counts(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    open_home(window, visual);
    let home = home(window, visual);
    let now = gespan_core::time::now_ms() as i64;
    let today = crate::home::day_start(now, 0);
    home.update(visual, |home, cx| {
        home.set_runs(
            vec![
                run("today", "succeeded", today + 1),
                run("three-days", "failed", crate::home::day_start(now, 3) + 1),
                run(
                    "twenty-days",
                    "succeeded",
                    crate::home::day_start(now, 20) + 1,
                ),
            ],
            Default::default(),
            cx,
        )
    });
    visual.run_until_parked();
    visual.refresh().unwrap();
    let read = |visual: &mut VisualTestContext| {
        home.read_with(visual, |home, _| {
            (home.range(), home.run_counts(now).total, home.summary(now))
        })
    };
    let (range, total, summary) = read(visual);
    assert_eq!((range, total), (Range::Today, 1));
    assert!(
        summary.ends_with("every automation passed today."),
        "{summary}"
    );

    click(visual, "home-range-week");
    let (range, total, summary) = read(visual);
    assert_eq!((range, total), (Range::Week, 2));
    assert!(
        summary.ends_with("every automation passed in the last 7 days except one."),
        "{summary}"
    );

    click(visual, "home-range-month");
    let (range, total, _) = read(visual);
    assert_eq!((range, total), (Range::Month, 3));
}

#[gpui::test]
fn an_empty_home_says_so_in_every_panel(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    open_home(window, visual);
    // The test shell has no accounts installed and no Inbox loaded.
    for panel in ["waiting", "today"] {
        assert!(drawn(visual, &format!("home-{panel}-empty")), "{panel}");
    }
    // With no agents working, the open project is still listed, quietly,
    // under "Working now, by project".
    let label = window
        .update(visual, |shell, _, _| {
            shell.project_label(&shell.workspace.project)
        })
        .unwrap();
    assert!(drawn(visual, &format!("home-project-{label}")), "{label}");
    assert!(!drawn(visual, "home-working-empty"));
    let summary = home(window, visual).read_with(visual, |home, _| {
        home.summary(gespan_core::time::now_ms() as i64)
    });
    assert_eq!(
        summary,
        "No agents are working, nothing is waiting on you, and no automations ran today."
    );
}

#[gpui::test]
fn allow_once_on_home_answers_the_request_like_my_tasks(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let id = other_session(window, visual);
    let (send, controls) = std::sync::mpsc::channel();
    window
        .update(visual, |shell, _, cx| {
            shell.sessions[&id].update(cx, |view, _| {
                view.controls = Some(send);
                view.set_approvals_for_test(vec![bash("a1", "gh pr create --fill")]);
            });
        })
        .unwrap();
    open_home(window, visual);
    let key = format!("approval:{id}:a1");
    assert!(drawn(visual, &format!("home-waiting-{key}")));
    assert!(!drawn(visual, "home-waiting-empty"));
    // The row shows the whole command it would allow.
    assert!(drawn(visual, &format!("home-command-{key}")));
    let shown =
        home(window, visual).read_with(visual, |home, _| home.waiting_for_test()[0].allow.clone());
    assert_eq!(
        shown.map(|a| a.command).as_deref(),
        Some("gh pr create --fill")
    );
    click(visual, &format!("home-allow-{key}"));
    let sent = controls.try_recv().expect("a decision was sent");
    assert_eq!(sent.id, "a1");
    assert!(matches!(sent.decision, gespan_core::agent::Decision::Allow));
    // Answering keeps you on Home.
    assert_eq!(view(window, visual), Some(AppView::Home));
}

/// A Bash tool approval, as Claude sends one.
fn bash(id: &str, command: &str) -> gespan_core::agent::Approval {
    let mut call = gespan_core::tool::ToolCall::new(&format!("call-{id}"), "Bash");
    call.input = serde_json::json!({ "command": command }).to_string();
    gespan_core::agent::Approval {
        id: id.into(),
        title: "Allow Bash?".into(),
        detail: command.into(),
        can_remember: true,
        tool: Some(call),
    }
}

#[gpui::test]
fn a_request_home_cannot_show_in_full_opens_in_my_tasks_instead(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let id = other_session(window, visual);
    let (send, controls) = std::sync::mpsc::channel();
    window
        .update(visual, |shell, _, cx| {
            shell.sessions[&id].update(cx, |view, _| {
                view.controls = Some(send);
                view.set_approvals_for_test(vec![
                    // A hidden character makes `rm` look like something else:
                    // the card raises an alert, so no one-click allow.
                    bash("hidden", "r\u{200B}m -rf build"),
                    // Two lines can't sit on one row whole.
                    bash("multi", "cd app\nrm -rf build"),
                ]);
            });
        })
        .unwrap();
    open_home(window, visual);
    for request in ["hidden", "multi"] {
        let key = format!("approval:{id}:{request}");
        assert!(
            drawn(visual, &format!("home-waiting-{key}")),
            "{request} is listed"
        );
        assert!(
            !drawn(visual, &format!("home-allow-{key}")),
            "{request}: no Allow once"
        );
        assert!(!drawn(visual, &format!("home-command-{key}")), "{request}");
    }
    // Its Open goes to My tasks on that request, where the full card is.
    let key = format!("approval:{id}:hidden");
    click(visual, &format!("home-answer-{key}"));
    assert_eq!(view(window, visual), Some(AppView::MyTasks));
    let selected = window
        .read_with(visual, |shell, cx| {
            shell
                .my_tasks
                .as_ref()
                .and_then(|view| view.read(cx).selected().map(|t| t.key.clone()))
        })
        .unwrap();
    assert_eq!(selected, Some(key));
    assert!(controls.try_recv().is_err(), "nothing was decided");
}

#[gpui::test]
fn a_question_on_home_opens_my_tasks_on_that_task(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let id = other_session(window, visual);
    window
        .update(visual, |shell, _, cx| {
            shell.sessions[&id].update(cx, |view, cx| {
                view.add_question(
                    gespan_core::agent::Question {
                        id: "q1".into(),
                        title: "A question".into(),
                        auto_resolve_at: None,
                        items: vec![gespan_core::agent::QuestionItem {
                            id: "only".into(),
                            prompt: "Which release branch?".into(),
                            multiple: false,
                            allow_custom: false,
                            options: vec![gespan_core::agent::QuestionOption {
                                id: "a".into(),
                                label: "main".into(),
                                description: String::new(),
                            }],
                        }],
                    },
                    cx,
                );
            });
        })
        .unwrap();
    open_home(window, visual);
    let key = format!("question:{id}:q1");
    // A question has no one-click answer here: Answer opens it in My tasks.
    assert!(!drawn(visual, &format!("home-allow-{key}")));
    click(visual, &format!("home-answer-{key}"));
    assert_eq!(view(window, visual), Some(AppView::MyTasks));
    let selected = window
        .read_with(visual, |shell, cx| {
            shell
                .my_tasks
                .as_ref()
                .and_then(|view| view.read(cx).selected().map(|t| t.key.clone()))
        })
        .unwrap();
    assert_eq!(selected, Some(key));
}

#[gpui::test]
fn a_running_chat_is_listed_under_its_project_and_opens_from_home(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let id = other_session(window, visual);
    window
        .update(visual, |shell, _, cx| {
            shell.sessions[&id].update(cx, |view, cx| {
                view.busy = true;
                cx.emit(SessionChanged);
            })
        })
        .unwrap();
    open_home(window, visual);
    // Listed under the project its folder is in, not the open one.
    let label = window
        .read_with(visual, |shell, cx| {
            shell.project_label(&shell.sessions[&id].read(cx).summary.cwd)
        })
        .unwrap();
    let group = visual
        .debug_bounds(Box::leak(format!("home-project-{label}").into_boxed_str()))
        .expect("the project group");
    let row = visual
        .debug_bounds(Box::leak(format!("home-agent-{id}").into_boxed_str()))
        .expect("the running chat's row");
    assert!(
        group.contains(&row.center()),
        "the chat sits inside its project"
    );
    click(visual, &format!("home-agent-{id}"));
    let (active, page) = window
        .read_with(visual, |shell, _| {
            (shell.workspace.active, shell.active_app_view)
        })
        .unwrap();
    assert_eq!(active, Some(id), "the chat opens");
    assert_eq!(page, None, "and replaces Home");
}

fn other_session(window: WindowHandle<Shell>, visual: &mut VisualTestContext) -> i64 {
    window
        .read_with(visual, |shell, _| {
            *shell
                .sessions
                .keys()
                .find(|id| Some(**id) != shell.workspace.active)
                .expect("a second session")
        })
        .unwrap()
}

#[gpui::test]
fn home_caps_its_width_on_a_big_screen_and_stacks_on_a_narrow_one(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let bounds = |visual: &mut VisualTestContext, selector: &'static str| {
        visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector}"))
    };
    let lay_out = |visual: &mut VisualTestContext, width: f32, height: f32| {
        visual.simulate_resize(gpui::size(px(width), px(height)));
        // One frame measures the new width, the next lays out for it.
        visual.run_until_parked();
        visual.refresh().unwrap();
        visual.run_until_parked();
    };
    open_home(window, visual);

    lay_out(visual, 2600., 1400.);
    let waiting = bounds(visual, "home-waiting");
    let needs = bounds(visual, "home-tile-needs-you");
    let working_tile = bounds(visual, "home-tile-working");
    let content = (working_tile.right() - waiting.left()).as_f32();
    assert!(
        (crate::home::MAX_WIDTH - 1.0..=crate::home::MAX_WIDTH + 1.).contains(&content),
        "content stops at the cap on a big screen, got {content}"
    );
    // The lists on the left, the tiles two by two on the right, 1.6 : 1.
    assert!(needs.left() > waiting.right(), "two columns side by side");
    assert_eq!(needs.top(), working_tile.top());
    assert!(bounds(visual, "home-tile-runs").top() > needs.bottom());
    let projects = bounds(visual, "home-working");
    assert!(
        projects.top() >= waiting.bottom(),
        "projects under Needs you"
    );
    let left = projects.size.width.as_f32();
    let right = (working_tile.right() - needs.left()).as_f32();
    assert!((1.45..=1.75).contains(&(left / right)), "{left} : {right}");
    let today = bounds(visual, "home-today");
    assert!(today.top() > bounds(visual, "home-tile-inbox").bottom());
    assert!(
        today.bottom().as_f32() < 1400. - 200.,
        "panels are as tall as what they show, not stretched to the window"
    );

    // A wider window only widens the margins, half on each side.
    lay_out(visual, 3000., 1400.);
    let moved = (bounds(visual, "home-waiting").left() - waiting.left()).as_f32();
    assert!(
        (199.0..=201.).contains(&moved),
        "content stays centred, moved {moved}"
    );

    // Narrow: one column; the tiles follow the lists, two to a row, and
    // Today comes last.
    lay_out(visual, 900., 1400.);
    let waiting = bounds(visual, "home-waiting");
    let needs = bounds(visual, "home-tile-needs-you");
    assert!(needs.top() > waiting.bottom(), "columns stack when narrow");
    assert_eq!(needs.left(), waiting.left());
    assert!(bounds(visual, "home-today").top() > bounds(visual, "home-tile-runs").bottom());
    assert!(
        bounds(visual, "home-tile-runs").top() > needs.bottom(),
        "tiles wrap two to a row"
    );
    assert_eq!(
        bounds(visual, "home-tile-runs").top(),
        bounds(visual, "home-tile-inbox").top()
    );
}

/// Puts a Pilot named `name` on the roster, working on `project`.
fn add_pilot(
    window: WindowHandle<Shell>,
    visual: &mut VisualTestContext,
    project: &str,
    name: &str,
) -> (String, String) {
    window
        .update(visual, |shell, _, cx| {
            shell.pilot_manager().update(cx, |pilots, cx| {
                let id = pilots.roster.create(vec![project.to_owned()]).id.clone();
                let pilot = pilots.roster.get_mut(&id).unwrap();
                pilot.name = name.to_owned();
                let label = pilot.label();
                cx.notify();
                (id, label)
            })
        })
        .unwrap()
}

#[gpui::test]
fn a_rostered_pilot_heads_its_project_and_a_project_without_one_can_set_one_up(
    cx: &mut TestAppContext,
) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let (pilot, label) = add_pilot(window, visual, "/work/gespan", "Release");
    let chat = window
        .read_with(visual, |shell, _| shell.workspace.active.expect("a chat"))
        .unwrap();
    window
        .update(visual, |shell, _, cx| {
            shell.sessions[&chat].update(cx, |view, cx| {
                view.busy = true;
                cx.emit(SessionChanged);
            })
        })
        .unwrap();
    open_home(window, visual);
    let data = window
        .read_with(visual, |shell, cx| shell.home_data(cx))
        .unwrap();
    assert!(data.pilots_on);
    let (groups, _) = crate::home::groups(&data);
    let gespan = groups
        .iter()
        .find(|g| g.project.label == "gespan")
        .expect("gespan's row");
    assert_eq!(gespan.project.pilots, [(pilot, label.clone())]);
    assert_eq!(
        gespan.working.iter().map(|w| w.id).collect::<Vec<_>>(),
        [chat]
    );
    // The chat is the user's own, not the Pilot's: the Pilot is idle.
    assert_eq!(crate::home::pilot_line(gespan), format!("{label} · idle"));
    let other = groups
        .iter()
        .find(|g| g.project.label == "another-project")
        .expect("the other project's row");
    assert_eq!(crate::home::pilot_line(other), "No Pilot");
    assert!(drawn(visual, "home-pilot-setup-another-project"));
    assert!(!drawn(visual, "home-pilot-setup-gespan"), "it has a Pilot");

    // A chat in a folder no project holds gets a row, but no Pilot to set up.
    let stray = other_session(window, visual);
    window
        .update(visual, |shell, _, cx| {
            shell.sessions[&stray].update(cx, |view, cx| {
                view.summary.cwd = "/elsewhere/scratch".into();
                view.busy = true;
                cx.emit(SessionChanged);
            })
        })
        .unwrap();
    open_home(window, visual);
    assert!(drawn(visual, "home-project-scratch"));
    assert!(!drawn(visual, "home-pilot-setup-scratch"));

    // With Pilots turned off there is nothing to set up.
    window
        .update(visual, |shell, _, cx| {
            shell.workspace.preferences.pilots = false;
            shell.refresh_home(cx);
        })
        .unwrap();
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(!drawn(visual, "home-pilot-setup-another-project"));
}

#[gpui::test]
fn set_one_up_opens_a_new_pilot_for_that_project_on_its_setup(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    open_home(window, visual);
    click(visual, "home-pilot-setup-another-project");
    let (works_on, setup, page) = window
        .read_with(visual, |shell, cx| {
            let pilots = shell.pilot_manager().read(cx);
            let works_on: Vec<bool> = pilots
                .roster
                .listed()
                .map(|pilot| pilot.works_on("/work/another-project"))
                .collect();
            (works_on, shell.pilot_setup_open(cx), shell.active_app_view)
        })
        .unwrap();
    assert_eq!(works_on, [true], "one new Pilot, on that project");
    assert!(setup, "it opens on its Setup");
    assert_eq!(page, None, "and leaves Home");
}

#[gpui::test]
fn each_project_row_carries_its_own_pull_request_and_run_figures(cx: &mut TestAppContext) {
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    open_home(window, visual);
    let home = home(window, visual);
    let today = crate::home::day_start(gespan_core::time::now_ms() as i64, 0);
    let mut data = window
        .read_with(visual, |shell, cx| shell.home_data(cx))
        .unwrap();
    let key = gespan_core::files::path_key;
    data.inbox = Some(crate::home::InboxCounts {
        projects: [
            (
                key("/work/gespan"),
                crate::home::PrTally {
                    open: 4,
                    failing: 1,
                },
            ),
            (
                key("/work/another-project"),
                crate::home::PrTally::default(),
            ),
        ]
        .into(),
        ..Default::default()
    });
    home.update(visual, |home, cx| {
        // Runs from a worktree of gespan count for gespan.
        let nightly = crate::home::AutomationFacts {
            name: "Nightly".into(),
            owner: crate::home::RunOwner::Folder("/work/gespan/.worktrees/a".into()),
        };
        home.set_runs(
            vec![
                run("a", "succeeded", today + 1),
                run("b", "failed", today + 2),
            ],
            [("auto".to_owned(), nightly)].into(),
            cx,
        );
        home.set_data(data, cx);
    });
    visual.run_until_parked();
    visual.refresh().unwrap();
    assert!(drawn(visual, "home-project-prs-gespan"));
    assert!(drawn(visual, "home-project-runs-gespan"));
    assert!(
        drawn(visual, "home-project-prs-another-project"),
        "followed: 0 PRs"
    );
    assert!(
        !drawn(visual, "home-project-runs-another-project"),
        "no runs, no figure"
    );
}

/// Tasks' rows share the rail's project colours: each snapshot carries the
/// colours as they are now, so a recolour or a newly opened project shows
/// on the next refresh.
#[gpui::test]
fn task_rows_follow_a_recolour_and_a_newly_opened_project(cx: &mut TestAppContext) {
    use gespan_core::project_appearance::ProjectAppearance;
    let window = setup(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    let recolour = |visual: &mut VisualTestContext, path: &str, color: u32| {
        window
            .update(visual, |shell, _, cx| {
                if !shell.workspace.projects.iter().any(|p| p == path) {
                    shell.workspace.projects.push(path.into());
                }
                let saved = ProjectAppearance {
                    color: Some(color),
                    ..Default::default()
                };
                shell
                    .workspace
                    .project_appearance
                    .insert(path.into(), saved);
                shell.set_my_tasks(Vec::new(), cx);
            })
            .unwrap();
    };
    let color = |visual: &mut VisualTestContext, project: &str| {
        window
            .read_with(visual, |shell, cx| {
                let view = shell.my_tasks.as_ref().expect("the Tasks page");
                view.read(cx).project_color(project)
            })
            .unwrap()
    };
    let worktree = "/work/colours/.worktrees/fix";
    recolour(visual, "/work/colours", 0x123456);
    assert_eq!(color(visual, worktree), Some(0x123456));
    assert_eq!(color(visual, "/work/fresh"), None, "not open yet");
    recolour(visual, "/work/colours", 0x654321);
    recolour(visual, "/work/fresh", 0x0f0f0f);
    assert_eq!(color(visual, worktree), Some(0x654321), "the new colour");
    assert_eq!(color(visual, "/work/fresh"), Some(0x0f0f0f));
}
