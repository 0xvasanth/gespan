use super::*;
use crate::quick_open::{Command, Picked, QuickOpen};
pub(super) struct Open {
    picker: Entity<QuickOpen>,
    restore: Option<FocusHandle>,
    _events: Subscription,
}
#[derive(Clone, Copy)]
enum BoardCommand {
    Show,
    CreateCard,
    SwitchBoard,
}
impl Shell {
    /// A palette command that works on the Board: open it, then act.
    fn board_command(
        &mut self,
        command: BoardCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_board(window, cx);
        let Some(board) = self.board.clone() else {
            self.error = Some("Turn on the Board in Settings to use it".into());
            cx.notify();
            return;
        };
        match command {
            BoardCommand::Show => {}
            BoardCommand::CreateCard => board.update(cx, |board, cx| {
                board.ensure_board(cx);
                board.open_new_card(window, cx)
            }),
            BoardCommand::SwitchBoard => {
                board.update(cx, |board, cx| board.open_switcher(window, cx))
            }
        }
    }
    pub(super) fn close_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.quick_open.take() {
            if let Some(restore) = open.restore {
                window.focus(&restore, cx);
            } else {
                self.focus_active(window, cx);
            }
        }
        cx.notify();
    }
    pub(super) fn open_quick_open(
        &mut self,
        palette: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let restore = self
            .quick_open
            .as_ref()
            .and_then(|o| o.restore.clone())
            .or_else(|| window.focused(cx));
        self.close_menu(cx);
        self.close_preview(cx);
        let actions = self.runnable_actions(cx);
        let picker =
            cx.new(|cx| QuickOpen::new(self.working_copy().to_owned(), palette, actions, cx));
        let events = cx.subscribe_in(&picker, window, |this, _, event: &Picked, window, cx| {
            this.close_quick_open(window, cx);
            match event {
                Picked::File(path) => {
                    let cwd = this.working_copy().to_owned();
                    this.open_review(
                        crate::review::ReviewTab::File {
                            cwd,
                            path: path.clone(),
                        },
                        window,
                        cx,
                    );
                }
                Picked::Command(command) => match command {
                    Command::New
                    | Command::Project
                    | Command::Model
                    | Command::Settings
                    | Command::Sidebar
                    | Command::Panel
                    | Command::Terminal
                    | Command::WorkspaceStyle
                    | Command::ReportIssue => {
                        if let Some(action) = command.action() {
                            window.dispatch_action(action, cx)
                        }
                    }
                    Command::LinkTicket => this.link_ticket_to_active_session(window, cx),
                    Command::NewSessionFromTicket => this.open_new_ticket_dialog(window, cx),
                    Command::NewCardFromTicket => this.open_new_card_ticket_dialog(window, cx),
                    Command::CreateCard => this.board_command(BoardCommand::CreateCard, window, cx),
                    Command::GoToBoard => this.board_command(BoardCommand::Show, window, cx),
                    Command::SwitchBoard => {
                        this.board_command(BoardCommand::SwitchBoard, window, cx)
                    }
                    Command::GoToRuns => this.show_runs(window, cx),
                    Command::Hold => window.dispatch_action(Box::new(HoldFromMenu), cx),
                    Command::OpenLogs => {
                        let open = cx
                            .background_executor()
                            .spawn(async { gespan_core::diagnostics::open_logs_folder() });
                        cx.spawn(async move |this, cx| {
                            if let Err(error) = open.await {
                                let _ = this.update(cx, |this, cx| {
                                    this.error = Some(format!("Open logs folder: {error}"));
                                    cx.notify();
                                });
                            }
                        })
                        .detach();
                    }
                    Command::RunSetup => this.run_setup_again(window, cx),
                    Command::CopyDiagnostics => {
                        // It scans the log and crash folders: keep that off
                        // the UI thread.
                        let summary = cx
                            .background_executor()
                            .spawn(async { gespan_core::diagnostics::summary() });
                        cx.spawn(async move |_, cx| {
                            let summary = summary.await;
                            cx.update(|cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(summary))
                            })
                        })
                        .detach();
                    }
                    Command::Plan | Command::Orchestrator => {
                        if let Some(view) =
                            this.workspace.active.and_then(|id| this.sessions.get(&id))
                        {
                            view.update(cx, |v, cx| {
                                v.toggle_mode(
                                    match command {
                                        Command::Plan => "plan",
                                        _ => "orchestrator",
                                    },
                                    cx,
                                )
                            });
                        }
                    }
                },
                Picked::RunAction(id) => this.run_action(id, window, cx),
                Picked::Dismiss => (),
            }
        });
        window.focus(&picker.focus_handle(cx), cx);
        self.quick_open = Some(Open {
            picker,
            restore,
            _events: events,
        });
        cx.notify();
    }
    pub(super) fn quick_open_modal(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self.quick_open.as_ref()?;
        let viewport = window.viewport_size();
        let width = 560f32.min(viewport.width.as_f32() - 32.);
        let anchor = Anchor::Point(gpui::point(
            px((viewport.width.as_f32() - width) / 2.),
            px((viewport.height.as_f32() * 0.16).max(32.)),
        ));
        let weak = cx.weak_entity();
        Some(
            div()
                .absolute()
                .size_full()
                .child(crate::modal::scrim("quick-open-scrim"))
                .child(
                    popover("quick-open-modal", anchor)
                        .modal_surface(self.workspace.boxy_layout())
                        .width(width)
                        .gap(0.)
                        .priority(80)
                        .on_dismiss(move |window, cx| {
                            let _ = weak.update(cx, |this, cx| this.close_quick_open(window, cx));
                        })
                        .child(open.picker.clone()),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[path = "quick_open_tests.rs"]
mod tests;
