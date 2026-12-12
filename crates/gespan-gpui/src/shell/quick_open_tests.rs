use super::*;
use crate::shell::session_groups::CardTarget;
use crate::tickets::fakes::FakeTickets;
use gespan_core::{session_groups::WorkItem, tickets::Tracker};
use gpui::{TestAppContext, WindowHandle};

#[gpui::test]
fn cmd_p_and_command_palette_preserve_the_composer_draft(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::input::bind(cx);
        super::super::bind_keys(cx);
        crate::popover::bind(cx);
    });
    let (window, _, active) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, w, cx| {
            let input = shell.sessions[&active].read(cx).input.clone();
            input.update(cx, |i, cx| i.set_text("keep this draft".into(), cx));
            w.focus(&input.focus_handle(cx), cx);
        })
        .unwrap();
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.simulate_keystrokes(window.into(), &format!("{modifier}-p"));
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| assert!(shell.quick_open.is_some()))
        .unwrap();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| {
            assert!(shell.quick_open.is_none());
            let input = &shell.sessions[&active].read(cx).input;
            assert_eq!(input.read(cx).content, "keep this draft");
            assert!(input.focus_handle(cx).is_focused(w));
        })
        .unwrap();
    cx.simulate_keystrokes(window.into(), &format!("{modifier}-shift-p"));
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(
                shell
                    .quick_open
                    .as_ref()
                    .unwrap()
                    .picker
                    .read(cx)
                    .search
                    .read(cx)
                    .content,
                ">"
            )
        })
        .unwrap();
}
#[gpui::test]
fn palette_opens_the_report_sheet(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::input::bind(cx);
        super::super::bind_keys(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.simulate_keystrokes(window.into(), &format!("{modifier}-shift-p"));
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let search = shell
                .quick_open
                .as_ref()
                .unwrap()
                .picker
                .read(cx)
                .search
                .clone();
            search.update(cx, |input, cx| {
                input.set_text(">Report an issue".into(), cx)
            });
        })
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            assert!(shell.quick_open.is_none());
            assert!(shell.report.open.is_some());
        })
        .unwrap();
}

/// Run setup again left Settings › General; the palette is where it lives now.
#[gpui::test]
fn palette_runs_setup_again_from_welcome(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::input::bind(cx);
        super::super::bind_keys(cx);
        crate::popover::bind(cx);
        cx.set_reduce_motion(true);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    window
        .update(cx, |shell, _, _| assert!(shell.setup.is_none()))
        .unwrap();
    cx.simulate_keystrokes(window.into(), &format!("{modifier}-shift-p"));
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let search = shell
                .quick_open
                .as_ref()
                .unwrap()
                .picker
                .read(cx)
                .search
                .clone();
            search.update(cx, |input, cx| {
                input.set_text(">Run setup again".into(), cx)
            });
        })
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            assert!(shell.quick_open.is_none());
            let card = shell.setup.as_ref().expect("setup opens").view.read(cx);
            assert_eq!(card.step(), crate::setup::SetupStep::Welcome);
        })
        .unwrap();
}

#[gpui::test]
fn palette_copies_diagnostics_and_reports_a_missing_logs_folder(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::input::bind(cx);
        super::super::bind_keys(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    let run = |query: &str, cx: &mut TestAppContext| {
        cx.simulate_keystrokes(window.into(), &format!("{modifier}-shift-p"));
        cx.run_until_parked();
        window
            .update(cx, |shell, _, cx| {
                let search = shell
                    .quick_open
                    .as_ref()
                    .unwrap()
                    .picker
                    .read(cx)
                    .search
                    .clone();
                search.update(cx, |input, cx| input.set_text(query.into(), cx));
            })
            .unwrap();
        cx.run_until_parked();
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
    };
    run(">Copy diagnostics", cx);
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some(gespan_core::diagnostics::summary())
    );
    // Tests never start diagnostics, so the folder action must say why it
    // did nothing rather than fail silently.
    run(">Open logs folder", cx);
    window
        .update(cx, |shell, _, _| {
            assert!(shell.quick_open.is_none());
            let error = shell.error.clone().unwrap_or_default();
            assert!(error.contains("Diagnostics have not started"), "{error}");
        })
        .unwrap();
}

#[gpui::test]
fn palette_lists_and_runs_actions(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("package.json"),
        r#"{ "scripts": { "dev": "vite", "lint": "eslint ." } }"#,
    )
    .unwrap();
    // One blocked action, which has to stay out of the palette.
    std::fs::create_dir_all(root.join(".vscode")).unwrap();
    std::fs::write(
        root.join(".vscode/tasks.json"),
        r#"{ "tasks": [ { "label": "Pick", "command": "echo ${input:x}" } ] }"#,
    )
    .unwrap();
    let (window, _, active) = crate::shell::tests::window(cx);
    let project = root.to_string_lossy().into_owned();
    window
        .update(cx, |shell, w, cx| {
            shell.workspace.project = project.clone();
            shell.workspace.active = Some(active);
            shell.ensure_session(active, cx);
            shell.sessions[&active].update(cx, |chat, _| {
                chat.settings.worktree_cwd = Some(project.clone())
            });
            shell.open_quick_open(true, w, cx);
        })
        .unwrap();
    let query = |text: &'static str, cx: &mut TestAppContext| {
        window
            .update(cx, |shell, _, cx| {
                let picker = shell.quick_open.as_ref().unwrap().picker.clone();
                picker.update(cx, |p, cx| {
                    p.search.update(cx, |i, cx| i.set_text(text.into(), cx))
                });
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |shell, _, cx| {
                shell.quick_open.as_ref().unwrap().picker.read(cx).labels()
            })
            .unwrap()
    };
    assert_eq!(
        query(">run script", cx),
        ["Run script: dev", "Run script: lint"],
        "blocked actions stay out"
    );
    // Each row shows the command a pick runs.
    let details = window
        .update(cx, |shell, _, cx| {
            shell.quick_open.as_ref().unwrap().picker.read(cx).details()
        })
        .unwrap();
    let commands = window
        .update(cx, |shell, _, cx| {
            let listing = shell.listing(cx);
            ["package.json:dev", "package.json:lint"].map(|id| {
                let action = listing.actions.iter().find(|a| a.id == id).unwrap();
                action.command.clone()
            })
        })
        .unwrap();
    assert_eq!(details, commands);
    assert!(details[0].ends_with("run dev"), "{details:?}");
    // An ordinary command query still finds its command.
    assert!(query(">terminal", cx).contains(&"Toggle terminal".to_string()));
    query(">run script", cx);
    window
        .update(cx, |shell, _, cx| {
            assert!(shell.terminals.get(&project).is_none_or(Vec::is_empty));
            let picker = shell.quick_open.as_ref().unwrap().picker.clone();
            picker.update(cx, |p, cx| p.pick(0, cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            assert!(shell.quick_open.is_none());
            let terminals = &shell.terminals[&project];
            assert_eq!(terminals.len(), 1);
            assert_eq!(terminals[0].read(cx).cwd, project);
            assert_eq!(shell.workspace.last_actions[&project], "package.json:dev");
            assert!(shell.workspace.docks[&project].open);
        })
        .unwrap();
}

#[gpui::test]
fn palette_rows_show_env_names_but_never_values(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".gespan")).unwrap();
    std::fs::write(
        root.join(".gespan/tasks.json"),
        r#"{ "version": "2.0.0", "tasks": [
             { "label": "Serve", "command": "bun run dev",
               "options": { "env": { "A_PORT": "3000", "B_TOKEN": "s3cret" } } },
             { "label": "Plain", "command": "echo plain" }
           ] }"#,
    )
    .unwrap();
    let (window, _, active) = crate::shell::tests::window(cx);
    let project = root.to_string_lossy().into_owned();
    window
        .update(cx, |shell, w, cx| {
            shell.workspace.project = project.clone();
            shell.workspace.active = Some(active);
            shell.ensure_session(active, cx);
            shell.sessions[&active].update(cx, |chat, _| {
                chat.settings.worktree_cwd = Some(project.clone())
            });
            shell.open_quick_open(true, w, cx);
            let picker = shell.quick_open.as_ref().unwrap().picker.clone();
            picker.update(cx, |p, cx| {
                p.search
                    .update(cx, |i, cx| i.set_text(">run script".into(), cx))
            });
        })
        .unwrap();
    cx.run_until_parked();
    let (labels, details) = window
        .update(cx, |shell, _, cx| {
            let picker = shell.quick_open.as_ref().unwrap().picker.read(cx);
            (picker.labels(), picker.details())
        })
        .unwrap();
    let at = |label: &str| labels.iter().position(|l| l == label).unwrap();
    assert_eq!(
        details[at("Run script: Serve")],
        "bun run dev \u{b7} +env A_PORT,B_TOKEN"
    );
    assert_eq!(details[at("Run script: Plain")], "echo plain");
    assert!(!details.iter().any(|d| d.contains("s3cret")));
}

fn palette_pick(
    cx: &mut TestAppContext,
    window: WindowHandle<Shell>,
    query: &str,
    connected: &[Tracker],
) -> Arc<FakeTickets> {
    let fake = Arc::new(FakeTickets::new(connected));
    let query = query.to_string();
    window
        .update(cx, |shell, w, cx| {
            shell.tickets = fake.clone();
            shell.open_quick_open(true, w, cx);
            shell
                .quick_open
                .as_ref()
                .unwrap()
                .picker
                .update(cx, |picker, cx| {
                    picker
                        .search
                        .update(cx, |input, cx| input.set_text(query, cx))
                });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            shell
                .quick_open
                .as_ref()
                .unwrap()
                .picker
                .update(cx, |picker, cx| picker.pick(0, cx));
        })
        .unwrap();
    cx.run_until_parked();
    fake
}

fn start_from_ticket(
    cx: &mut TestAppContext,
    window: WindowHandle<Shell>,
    key: &str,
) -> (i64, Option<WorkItem>, String) {
    let key = key.to_string();
    let before = window
        .update(cx, |shell, _, _| shell.session_summaries.len())
        .unwrap();
    window
        .update(cx, |shell, _, cx| {
            let dialog = shell.link_dialog.as_ref().expect("the ticket dialog opens");
            assert_eq!(dialog.id, None, "no session is linked yet");
            dialog.input.update(cx, |input, cx| input.set_text(key, cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| shell.save_link(true, w, cx))
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(shell.session_summaries.len(), before + 1);
            let id = shell.workspace.active.expect("the new session opens");
            let item = shell.session_metadata(id, cx).summary.work_item.clone();
            (id, item, shell.sessions[&id].read(cx).draft_text(cx))
        })
        .unwrap()
}

#[gpui::test]
fn palette_lists_the_ticket_commands(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, w, cx| {
            shell.open_quick_open(true, w, cx);
            shell
                .quick_open
                .as_ref()
                .unwrap()
                .picker
                .update(cx, |picker, cx| {
                    picker
                        .search
                        .update(cx, |input, cx| input.set_text(">ticket".into(), cx))
                });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let labels = shell.quick_open.as_ref().unwrap().picker.read(cx).labels();
            assert!(labels.contains(&"Link ticket…".to_string()), "{labels:?}");
            assert!(
                labels.contains(&"New session from ticket…".to_string()),
                "{labels:?}"
            );
            assert!(
                labels.contains(&"New card from ticket…".to_string()),
                "{labels:?}"
            );
        })
        .unwrap();
}

#[gpui::test]
fn palette_link_ticket_opens_the_dialog_for_the_active_session(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, a, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, w, cx| shell.open(a, w, cx))
        .unwrap();
    cx.run_until_parked();
    palette_pick(cx, window, ">link ticket", &[Tracker::Linear]);
    window
        .update(cx, |shell, _, _| {
            assert_eq!(shell.link_dialog.as_ref().unwrap().id, Some(a));
        })
        .unwrap();
}

fn board_cards(
    cx: &mut TestAppContext,
    window: WindowHandle<Shell>,
) -> Vec<(String, Option<String>)> {
    window
        .update(cx, |shell, _, cx| {
            let board = shell.board.as_ref().expect("the board is open").read(cx);
            board
                .detail
                .iter()
                .flat_map(|detail| &detail.cards)
                .map(|card| {
                    (
                        card.title.clone(),
                        board.card_ticket(&card.id).map(|t| t.key.clone()),
                    )
                })
                .collect()
        })
        .unwrap()
}

#[gpui::test]
fn palette_new_card_from_ticket_creates_a_linked_card_on_the_board(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, _| shell.workspace.preferences.board = true)
        .unwrap();
    let fake = palette_pick(cx, window, ">new card from", &[Tracker::Linear]);
    window
        .update(cx, |shell, _, cx| {
            let dialog = shell.link_dialog.as_ref().expect("the ticket dialog opens");
            assert_eq!(dialog.card, Some(CardTarget::New));
            assert_eq!(dialog.id, None);
            dialog
                .input
                .update(cx, |input, cx| input.set_text("ENG-7".into(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| shell.save_link(true, w, cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        board_cards(cx, window),
        [("Fix login".to_string(), Some("ENG-7".to_string()))]
    );
    assert_eq!(fake.fetch_count(), 1);
    window
        .update(cx, |shell, _, _| assert!(shell.link_dialog.is_none()))
        .unwrap();
}

#[gpui::test]
fn palette_new_card_from_ticket_refuses_a_github_url_and_creates_nothing(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, _| shell.workspace.preferences.board = true)
        .unwrap();
    palette_pick(cx, window, ">new card from", &[Tracker::Linear]);
    window
        .update(cx, |shell, _, cx| {
            shell
                .link_dialog
                .as_ref()
                .unwrap()
                .input
                .update(cx, |input, cx| {
                    input.set_text("https://github.com/acme/app/pull/3".into(), cx)
                });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| shell.save_link(true, w, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(board_cards(cx, window).is_empty());
    window
        .update(cx, |shell, _, _| {
            assert!(shell.link_dialog.as_ref().unwrap().error.is_some());
        })
        .unwrap();
}

#[gpui::test]
fn the_drawers_ticket_row_edits_and_removes_the_cards_link_through_the_dialog(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    let fake = Arc::new(FakeTickets::new(&[Tracker::Linear]));
    window
        .update(cx, |shell, w, cx| {
            shell.tickets = fake.clone();
            shell.workspace.preferences.board = true;
            shell.open_board(w, cx);
        })
        .unwrap();
    let ticket = |key: &str| gespan_core::tickets::TicketRef {
        tracker: Tracker::Linear,
        key: key.into(),
        url: None,
        title: None,
        status: None,
        status_group: None,
        fetched_at: None,
    };
    let card_id = window
        .update(cx, |shell, _, cx| {
            shell.board.as_ref().unwrap().update(cx, |board, cx| {
                board.set_tickets(fake.clone());
                board.create_card_from_ticket(ticket("ENG-7"), cx).unwrap()
            })
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| {
            shell.open_card_ticket_dialog(CardTarget::Card(card_id.clone()), w, cx);
            let dialog = shell.link_dialog.as_ref().unwrap();
            assert!(dialog.editing);
            assert_eq!(dialog.input.read(cx).content, "https://tracker.test/ENG-7");
            dialog
                .input
                .update(cx, |input, cx| input.set_text("ENG-9".into(), cx));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| shell.save_link(true, w, cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        board_cards(cx, window),
        [("Fix login".to_string(), Some("ENG-9".to_string()))],
        "the new ticket replaces the old and the fetched title stays"
    );
    window
        .update(cx, |shell, w, cx| {
            shell.open_card_ticket_dialog(CardTarget::Card(card_id.clone()), w, cx);
            shell.save_link(false, w, cx);
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(board_cards(cx, window), [("Fix login".to_string(), None)]);
}

#[gpui::test]
fn palette_new_session_from_ticket_links_and_drafts_title(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    let fake = palette_pick(cx, window, ">new session from", &[Tracker::Linear]);
    let (id, item, draft) = start_from_ticket(cx, window, "ENG-7");
    let Some(WorkItem::Ticket(ticket)) = item else {
        panic!("the new session links the ticket")
    };
    assert_eq!(
        (ticket.tracker, ticket.key.as_str()),
        (Tracker::Linear, "ENG-7")
    );
    assert_eq!(ticket.title.as_deref(), Some("Fix login"));
    assert_eq!(
        draft, "Fix login",
        "the title replaces the key once fetched"
    );
    assert_eq!(fake.fetch_count(), 1);
    window
        .update(cx, |shell, _, _| {
            let saved = gespan_core::store::Store::sessions(&locked(&shell.store).unwrap())
                .unwrap()
                .into_iter()
                .find(|s| s.id == id)
                .unwrap();
            assert!(matches!(saved.work_item, Some(WorkItem::Ticket(_))));
        })
        .unwrap();
}

#[gpui::test]
fn new_session_from_ticket_keeps_the_key_draft_when_the_fetch_fails(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    let fake = palette_pick(cx, window, ">new session from", &[Tracker::Linear]);
    *fake.offline.lock().unwrap() = true;
    let (_, item, draft) = start_from_ticket(cx, window, "ENG-7");
    let Some(WorkItem::Ticket(ticket)) = item else {
        panic!("the ticket is still linked")
    };
    assert_eq!(ticket.title, None);
    assert_eq!(draft, "ENG-7");
}

#[gpui::test]
fn new_session_from_ticket_refuses_a_github_url_and_creates_nothing(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    palette_pick(cx, window, ">new session from", &[Tracker::Linear]);
    let before = window
        .update(cx, |shell, _, cx| {
            let before = shell.session_summaries.len();
            shell
                .link_dialog
                .as_ref()
                .unwrap()
                .input
                .update(cx, |input, cx| {
                    input.set_text("https://github.com/acme/app/issues/5".into(), cx)
                });
            before
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, w, cx| shell.save_link(true, w, cx))
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, _| {
            assert!(shell.link_dialog.as_ref().unwrap().error.is_some());
            assert_eq!(shell.session_summaries.len(), before);
        })
        .unwrap();
}

#[gpui::test]
fn palette_create_card_opens_board_and_modal(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, _| {
            shell.workspace.preferences.board = true;
            assert!(shell.board.is_none());
        })
        .unwrap();
    palette_pick(cx, window, ">create card", &[]);
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(
                shell.active_app_view,
                Some(crate::workspace::AppView::Board)
            );
            let board = shell.board.as_ref().expect("the board opened");
            assert!(board.read(cx).new_card_open(), "the New card modal opens");
            assert!(shell.quick_open.is_none());
        })
        .unwrap();
}

#[gpui::test]
fn palette_create_card_with_the_board_off_opens_nothing(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, _| shell.workspace.preferences.board = false)
        .unwrap();
    palette_pick(cx, window, ">create card", &[]);
    window
        .update(cx, |shell, _, _| {
            assert!(shell.board.is_none());
            assert_ne!(
                shell.active_app_view,
                Some(crate::workspace::AppView::Board)
            );
            assert!(shell.error.is_some());
        })
        .unwrap();
}

#[gpui::test]
fn palette_go_to_board_and_switch_board(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::shell::bind_keys(cx);
        crate::input::bind(cx);
        crate::popover::bind(cx);
    });
    let (window, _, _) = crate::shell::tests::window(cx);
    window
        .update(cx, |shell, _, _| shell.workspace.preferences.board = true)
        .unwrap();
    palette_pick(cx, window, ">go to board", &[]);
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(
                shell.active_app_view,
                Some(crate::workspace::AppView::Board)
            );
            let board = shell.board.as_ref().unwrap().read(cx);
            assert!(!board.switcher_open(), "go to board only shows it");
            assert!(!board.new_card_open());
        })
        .unwrap();
    palette_pick(cx, window, ">switch board", &[]);
    window
        .update(cx, |shell, _, cx| {
            assert_eq!(
                shell.active_app_view,
                Some(crate::workspace::AppView::Board)
            );
            let board = shell.board.as_ref().unwrap().read(cx);
            assert!(board.switcher_open(), "the board list is open");
        })
        .unwrap();
}

/// The palette's `(label, shortcut)` rows for `query`, with the keymap bound.
fn palette_rows(
    window: WindowHandle<Shell>,
    query: &str,
    cx: &mut TestAppContext,
) -> Vec<(String, String)> {
    window
        .update(cx, |shell, w, cx| {
            shell.open_quick_open(true, w, cx);
            let picker = shell.quick_open.as_ref().unwrap().picker.clone();
            picker.update(cx, |p, cx| {
                p.search.update(cx, |i, cx| i.set_text(query.into(), cx))
            });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |shell, _, cx| {
            let picker = shell.quick_open.as_ref().unwrap().picker.read(cx);
            picker.labels().into_iter().zip(picker.details()).collect()
        })
        .unwrap()
}

fn modifier() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    }
}

/// ⌘O switches project; the row says so and shows the key the keymap gives it.
#[gpui::test]
fn the_palette_shows_switch_project_with_its_key(cx: &mut TestAppContext) {
    cx.update(super::super::bind_keys);
    let (window, _, _) = crate::shell::tests::window(cx);
    let label = crate::settings::shortcut_label;
    let rows = palette_rows(window, ">switch project", cx);
    assert_eq!(
        rows.first(),
        Some(&("Switch project".into(), label(&format!("{}-o", modifier())))),
        "{rows:?}"
    );
    assert!(
        !rows.iter().any(|(row, _)| row == "Open project"),
        "{rows:?}"
    );
    // New has two chords: the first one shows.
    let rows = palette_rows(window, ">new conversation", cx);
    assert_eq!(rows[0].1, label(&format!("{}-n", modifier())));
    // Hold shows the keys of the shortcut that holds.
    let rows = palette_rows(window, ">hold everything", cx);
    assert_eq!(rows[0].1, label(&format!("{}-shift-h", modifier())));
    // A command with no binding shows none.
    let rows = palette_rows(window, ">go to board", cx);
    assert_eq!(rows[0], ("Go to board".into(), String::new()));
}

#[gpui::test]
fn a_rebound_shortcut_shows_in_the_palette(cx: &mut TestAppContext) {
    cx.update(super::super::bind_keys);
    let (window, _, _) = crate::shell::tests::window(cx);
    cx.update(|cx| {
        let mut prefs = crate::settings::Preferences::default();
        prefs
            .keybindings
            .insert("App: Toggle Sidebar".into(), Some("alt-j".into()));
        crate::settings::apply_keybindings(&prefs, cx);
    });
    let rows = palette_rows(window, ">toggle sidebar", cx);
    assert_eq!(
        rows[0],
        (
            "Toggle sidebar".into(),
            crate::settings::shortcut_label("alt-j")
        )
    );
}
