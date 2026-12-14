//! Cmd+P's project-file search and `>` command palette.
use crate::{input, theme::*};
use gespan_core::{composer, files::ProjectFile};
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, Window, div,
    prelude::*, px,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy)]
pub(crate) enum Command {
    New,
    Project,
    Model,
    Settings,
    Sidebar,
    Panel,
    Terminal,
    WorkspaceStyle,
    Plan,
    Orchestrator,
    LinkTicket,
    NewSessionFromTicket,
    NewCardFromTicket,
    CreateCard,
    GoToBoard,
    SwitchBoard,
    GoToRuns,
    OpenLogs,
    CopyDiagnostics,
    ReportIssue,
    RunSetup,
    Hold,
}
/// The palette offers Resume once everything is on hold.
pub(crate) fn hold_label(cx: &gpui::App) -> &'static str {
    if crate::hold::phase(cx) == Some(gespan_core::hold::Phase::OnHold) {
        "Resume everything"
    } else {
        "Hold everything"
    }
}
impl Command {
    /// The action whose keys the palette shows for this command, and which it
    /// dispatches. Hold is the exception: it shows `ToggleHold`'s keys but
    /// dispatches `HoldFromMenu`, which asks first.
    pub(crate) fn action(self) -> Option<Box<dyn gpui::Action>> {
        use crate::shell::{
            NewCodex, OpenSettings, SwitchModel, SwitchProject, ToggleHold, ToggleRightPanel,
            ToggleSidebar, ToggleTerminal, ToggleWorkspaceStyle,
        };
        Some(match self {
            Command::New => Box::new(NewCodex),
            Command::Project => Box::new(SwitchProject),
            Command::Model => Box::new(SwitchModel),
            Command::Settings => Box::new(OpenSettings),
            Command::Sidebar => Box::new(ToggleSidebar),
            Command::Panel => Box::new(ToggleRightPanel),
            Command::Terminal => Box::new(ToggleTerminal),
            Command::WorkspaceStyle => Box::new(ToggleWorkspaceStyle),
            Command::ReportIssue => Box::new(crate::report::ReportIssue),
            Command::Hold => Box::new(ToggleHold),
            Command::Plan
            | Command::Orchestrator
            | Command::LinkTicket
            | Command::NewSessionFromTicket
            | Command::NewCardFromTicket
            | Command::CreateCard
            | Command::GoToBoard
            | Command::SwitchBoard
            | Command::GoToRuns
            | Command::OpenLogs
            | Command::CopyDiagnostics
            | Command::RunSetup => return None,
        })
    }
    /// The first key the live keymap binds to this command, or nothing.
    fn shortcut(self, cx: &gpui::App) -> String {
        let Some(action) = self.action() else {
            return String::new();
        };
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        keymap
            .bindings_for_action(action.as_ref())
            .next()
            .map(crate::settings::binding_label)
            .unwrap_or_default()
    }
}
const COMMANDS: &[(Command, &str)] = &[
    (Command::New, "New conversation"),
    (Command::Project, "Switch project"),
    (Command::Model, "Switch model"),
    (Command::Settings, "Open settings"),
    (Command::Sidebar, "Toggle sidebar"),
    (Command::Panel, "Toggle files and changes"),
    (Command::Terminal, "Toggle terminal"),
    (Command::WorkspaceStyle, "Switch rounded or boxy workspace"),
    (Command::Plan, "Toggle Plan mode"),
    (Command::Orchestrator, "Toggle Orchestrator"),
    (Command::LinkTicket, "Link ticket…"),
    (Command::NewSessionFromTicket, "New session from ticket…"),
    (Command::NewCardFromTicket, "New card from ticket…"),
    (Command::CreateCard, "Create card"),
    (Command::GoToBoard, "Go to board"),
    (Command::SwitchBoard, "Switch board…"),
    (Command::GoToRuns, "Go to all runs"),
    (Command::OpenLogs, "Open logs folder"),
    (Command::CopyDiagnostics, "Copy diagnostics"),
    (Command::ReportIssue, "Report an issue"),
    (Command::RunSetup, "Run setup again"),
    (Command::Hold, "Hold everything"),
];
pub(crate) enum Picked {
    File(String),
    Command(Command),
    /// A project action, by id.
    RunAction(String),
    Dismiss,
}
#[derive(Clone)]
struct Row {
    label: String,
    detail: String,
    path: Option<String>,
    command: Option<Command>,
    action: Option<String>,
}
pub(crate) struct QuickOpen {
    pub(crate) search: Entity<input::Input>,
    files: Vec<ProjectFile>,
    /// The runnable project actions as `(id, label, command)`, for `>`
    /// queries. Each row shows the command a pick runs.
    actions: Vec<(String, String, String)>,
    rows: Vec<Row>,
    active: usize,
    scroll: gpui::ScrollHandle,
    loading: bool,
    error: Option<String>,
    cancel: Arc<AtomicBool>,
    _changed: Subscription,
}
impl EventEmitter<Picked> for QuickOpen {}
impl Focusable for QuickOpen {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}
impl Drop for QuickOpen {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl QuickOpen {
    pub(crate) fn new(
        cwd: String,
        palette: bool,
        actions: Vec<(String, String, String)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            input::Input::field(
                "Go to file or run a command",
                "Search files by name…  (> for commands)",
                content(0.35),
                cx,
            )
        });
        if palette {
            search.update(cx, |input, cx| input.set_text(">".into(), cx));
        }
        let changed = cx.subscribe(&search, |this, _, _: &input::Changed, cx| {
            this.active = 0;
            this.rank(cx);
            cx.notify();
        });
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let work = cx.background_executor().spawn(async move {
            gespan_core::files::list_project_files_sync_cancellable(&cwd, Some(&flag))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match result {
                    Ok(files) => this.files = files,
                    Err(e) => this.error = Some(e),
                };
                this.rank(cx);
                cx.notify();
            });
        })
        .detach();
        let mut this = Self {
            search,
            files: Vec::new(),
            actions,
            rows: Vec::new(),
            active: 0,
            scroll: gpui::ScrollHandle::new(),
            loading: true,
            error: None,
            cancel,
            _changed: changed,
        };
        this.rank(cx);
        this
    }
    fn rank(&mut self, cx: &gpui::App) {
        let query = self.search.read(cx).content.trim();
        self.rows = if let Some(query) = query.strip_prefix('>') {
            let mut commands: Vec<_> = COMMANDS
                .iter()
                .map(|&(command, label)| {
                    let label = if matches!(command, Command::Hold) {
                        hold_label(cx)
                    } else {
                        label
                    };
                    (command, label)
                })
                .filter_map(|(command, label)| {
                    composer::score(query.trim(), label).map(|score| {
                        (
                            score,
                            Row {
                                label: label.into(),
                                detail: command.shortcut(cx),
                                path: None,
                                command: Some(command),
                                action: None,
                            },
                        )
                    })
                })
                .collect();
            commands.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            let mut actions: Vec<_> = self
                .actions
                .iter()
                .filter_map(|(id, label, command)| {
                    let label = format!("Run script: {label}");
                    composer::score(query.trim(), &label).map(|score| {
                        (
                            score,
                            Row {
                                label,
                                detail: command.clone(),
                                path: None,
                                command: None,
                                action: Some(id.clone()),
                            },
                        )
                    })
                })
                .collect();
            actions.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            commands
                .into_iter()
                .chain(actions)
                .map(|(_, row)| row)
                .collect()
        } else {
            composer::rank_files(&self.files, query, 80)
                .into_iter()
                .map(|file| Row {
                    label: file.name.clone(),
                    detail: file.relative.clone(),
                    path: Some(file.path.clone()),
                    command: None,
                    action: None,
                })
                .collect()
        };
        self.active = self.active.min(self.rows.len().saturating_sub(1));
        self.scroll.scroll_to_item(self.active);
    }
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if !self.rows.is_empty() {
            self.active =
                (self.active as isize + delta).rem_euclid(self.rows.len() as isize) as usize;
            self.scroll.scroll_to_item(self.active);
            cx.notify();
        }
    }
    #[cfg(test)]
    pub(crate) fn labels(&self) -> Vec<String> {
        self.rows.iter().map(|row| row.label.clone()).collect()
    }
    #[cfg(test)]
    pub(crate) fn details(&self) -> Vec<String> {
        self.rows.iter().map(|row| row.detail.clone()).collect()
    }
    pub(crate) fn pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.search.read(cx).is_composing() {
            return;
        }
        if let Some(row) = self.rows.get(ix) {
            if let Some(path) = &row.path {
                cx.emit(Picked::File(path.clone()));
            } else if let Some(command) = row.command {
                cx.emit(Picked::Command(command));
            } else if let Some(id) = &row.action {
                cx.emit(Picked::RunAction(id.clone()));
            }
        }
    }
}
impl Render for QuickOpen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                div()
                    .id(("quick-open-row", ix))
                    .role(Role::ListItem)
                    .aria_label(row.detail.clone())
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .flex()
                    .gap_2p5()
                    .items_center()
                    .bg(if self.active == ix {
                        content(0.1)
                    } else {
                        content(0.)
                    })
                    .hover(|s| s.bg(content(0.07)))
                    .child(if row.path.is_some() {
                        crate::file_icons::file_type_icon(&row.label, false, false, 18.)
                    } else {
                        icon("sparkles", 16.).into_any_element()
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .child(div().truncate().child(row.label.clone()))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(content(0.4))
                                    .truncate()
                                    .child(row.detail.clone()),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(ix, cx)))
                    .into_any_element()
            })
            .collect();
        div()
            .id("quick-open")
            .role(Role::Dialog)
            .aria_label("Go to file or run a command")
            .w_full()
            .flex()
            .flex_col()
            .capture_action(cx.listener(|this, _: &input::Up, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Down, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Submit, _, cx| {
                this.pick(this.active, cx);
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|_, _: &crate::shell::DismissMenu, _, cx| {
                cx.emit(Picked::Dismiss);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(content(0.08))
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(icon("search", 16.).text_color(content(0.5)))
                    .child(div().flex_1().min_w_0().child(self.search.clone())),
            )
            .child(
                div()
                    .id("quick-open-results")
                    .role(Role::ListBox)
                    .aria_label("Results")
                    .p_1p5()
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .when(self.rows.is_empty(), |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_6()
                                .text_size(px(13.))
                                .text_color(content(0.45))
                                .child(if self.loading {
                                    "Loading project files…".to_owned()
                                } else {
                                    self.error.clone().unwrap_or_else(|| "No results".into())
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(content(0.07))
                    .text_size(px(10.))
                    .text_color(content(0.35))
                    .child("↑ ↓ navigate    ↵ open    Esc close    > commands"),
            )
    }
}
