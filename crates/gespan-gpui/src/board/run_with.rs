//! "Run with…": start an agent session on a card. The drawer's button shows
//! only while the board's `run_with` setting is on (and readable). A click
//! re-reads the card's blockers: a blocked card asks first, and a read that
//! fails starts nothing. The picker offers provider, model and project (or a
//! new worktree), starting on the user's usual provider and model. The shell
//! builds the session with `prepare_run`: its first message is exactly
//! `Service::run_prompt`, it carries the card's cached ticket, and it is
//! linked to the card before anything opens.
use super::{BoardView, Event};
use crate::{
    input::Input,
    modal,
    runtime::{Database, locked},
    theme::*,
};
use gespan_core::{
    board::{Service, extras::SettingsPatch},
    remote::default_connections,
    session_groups::WorkItem,
    store::Session,
    worktree_management,
};
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, Role, SharedString, Toggled, Window, div,
    prelude::*, px,
};
use std::{collections::HashMap, path::Path};

/// Remote session keys change once the session exists on its host, so a
/// card link written at start would go stale (ruling C5-r).
pub(crate) const REMOTE_REFUSED: &str = "Run with… works with local projects for now";
const NOT_A_REPOSITORY: &str =
    "This project isn’t a Git repository. Untick New worktree to run in its folder.";
/// Under the disabled agents, and all the picker says when none is installed.
const SET_UP_AGENTS: &str = "Set one up in Settings → Agent CLIs.";
const NO_AGENTS: &str = "No coding agent is installed.";

fn is_remote(path: &str) -> bool {
    gespan_core::files::remote::is_remote(Path::new(path))
}

/// What the picker asks the shell to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunRequest {
    pub card_id: String,
    pub provider: String,
    pub model: Option<String>,
    pub project: String,
    /// Work in a new worktree of `project`.
    pub new_worktree: bool,
}

/// The providers the picker offers and the user's usual choices, from the
/// shell's preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunOptions {
    /// The installed ones as (id, label), in the order the app lists providers.
    pub providers: Vec<(String, String)>,
    /// The rest, shown disabled.
    pub not_installed: Vec<(String, String)>,
    pub default_provider: Option<String>,
    /// Provider id → the user's default model for it.
    pub default_models: HashMap<String, String>,
    /// Provider id → the models the app knows for it, as (id, name).
    pub models: HashMap<String, Vec<(String, String)>>,
}

impl RunOptions {
    fn can_run(&self, provider: &str) -> bool {
        self.providers.iter().any(|(known, _)| known == provider)
    }
    /// The usual provider if it can run, else the first that can. Empty when
    /// none is installed.
    fn first_provider(&self) -> String {
        self.default_provider
            .clone()
            .filter(|id| self.can_run(id))
            .or_else(|| self.providers.first().map(|(id, _)| id.clone()))
            .unwrap_or_default()
    }
}

/// The open picker.
pub(crate) struct RunPicker {
    pub card_id: String,
    pub provider: String,
    pub model: Entity<Input>,
    pub project: Option<String>,
    pub new_worktree: bool,
    pub error: Option<String>,
    start_focus: FocusHandle,
}

/// "#{n} is blocked by #{a}, #{b}. Run anyway?"
pub(crate) struct RunConfirm {
    pub card_id: String,
    pub number: i64,
    pub blockers: Vec<i64>,
}

impl RunConfirm {
    pub(crate) fn message(&self) -> String {
        let blockers = self
            .blockers
            .iter()
            .map(|n| format!("#{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("#{} is blocked by {blockers}. Run anyway?", self.number)
    }
}

/// A session made for a run, ready to open: the summary (with its ticket),
/// the settings and the first message.
pub(crate) struct PreparedRun {
    pub summary: Session,
    pub settings: gespan_core::agent::Settings,
    pub prompt: String,
}

/// Make the session for `request` and link it to the card. The prompt is
/// exactly `run_prompt(card)`; the ticket is the card's cached snapshot (no
/// tracker call, so a disconnected tracker still starts). The session's
/// access and intent are the ones `settings` already carries. A new worktree
/// is made here, named after the card and linked to it, so its Setup script
/// finishes before there's a session to start. If the link can't be written,
/// the session and an unused worktree go again: no empty session is left
/// behind. Blocking, for as long as Setup runs; call it off the UI thread.
pub(crate) fn prepare_run(
    store: &Database,
    db_path: &Path,
    request: &RunRequest,
    settings: gespan_core::agent::Settings,
) -> Result<PreparedRun, String> {
    prepare_run_with(
        store,
        db_path,
        request,
        settings,
        |service, card_id, key| service.add_link(card_id, "session", key, None),
    )
}

/// `prepare_run` with the card link written by `link`, so a test can make
/// it fail.
pub(crate) fn prepare_run_with(
    store: &Database,
    db_path: &Path,
    request: &RunRequest,
    mut settings: gespan_core::agent::Settings,
    link: impl FnOnce(&mut Service, &str, &str) -> Result<(), String>,
) -> Result<PreparedRun, String> {
    let mut service = Service::open(db_path)?;
    let prompt = service.run_prompt(&request.card_id)?;
    let ticket = service.card_ticket(&request.card_id)?;
    if is_remote(&request.project) {
        return Err(REMOTE_REFUSED.into());
    }
    if !Path::new(&request.project).is_dir() {
        return Err("Choose a project folder before running this card".into());
    }
    let project = Path::new(&request.project);
    let worktree = if settings.new_worktree && settings.worktree_cwd.is_none() {
        let card = service.card(&request.card_id)?;
        if let Err(error) = gespan_core::git::worktrees(project) {
            let missing = error.to_lowercase().contains("not a git repository");
            return Err(if missing {
                NOT_A_REPOSITORY.into()
            } else {
                error
            });
        }
        let tree = gespan_core::git::create_card_worktree(project, card.number, &card.title)?;
        settings.worktree_cwd = Some(tree.path.clone());
        settings.new_worktree = false;
        settings.worktree_base = None;
        Some(tree.path)
    } else {
        None
    };
    let undo_worktree = || {
        if let Some(path) = &worktree
            && let Err(undo) = worktree_management::remove_unused(project, Path::new(path))
        {
            tracing::warn!(%undo, "removing the unlinked run worktree failed");
        }
    };
    let db = store;
    let store = match locked(db) {
        Ok(store) => store,
        Err(error) => {
            undo_worktree();
            return Err(error);
        }
    };
    let mut summary = match store.create(&request.provider, &request.project) {
        Ok(summary) => summary,
        Err(error) => {
            drop(store);
            undo_worktree();
            return Err(error);
        }
    };
    let id = summary.id;
    let made = (|| {
        if let Some(ticket) = ticket {
            let item = WorkItem::Ticket(Box::new(ticket));
            store.set_work_item(id, Some(&item))?;
            summary.work_item = Some(item);
        }
        store.save_agent_settings(id, &settings)?;
        let key = store.persisted_session_id(id)?;
        link(&mut service, &request.card_id, &key)?;
        let Some(path) = &worktree else {
            return Ok(());
        };
        service
            .add_link(&request.card_id, "worktree", path, None)
            .inspect_err(|_| {
                if let Err(undo) = service.remove_link(&request.card_id, "session", &key) {
                    tracing::warn!(%undo, "removing the run's session link failed");
                }
            })
    })();
    if let Err(error) = made {
        drop(store);
        if let Err(undo) = gespan_core::store::delete(db, default_connections, id) {
            tracing::warn!(%undo, "removing the unlinked run session failed");
        }
        undo_worktree();
        return Err(error);
    }
    Ok(PreparedRun {
        summary,
        settings,
        prompt,
    })
}

impl BoardView {
    /// Whether the drawer offers "Run with…": the board's setting is on and
    /// was read. Unreadable settings hide it.
    pub(crate) fn run_with_shown(&self) -> bool {
        self.settings_loaded && self.board_settings.run_with
    }

    /// The providers and default choices the picker starts from.
    pub(crate) fn set_run_options(&mut self, options: RunOptions) {
        self.run_options = options;
    }

    /// "Run with…" pressed: re-read the blockers now. A blocked card asks
    /// first; a read that fails shows why and starts nothing.
    pub(crate) fn run_with(&mut self, card_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.run_with_shown() {
            return;
        }
        let Some(board_id) = self.open_board_id.clone() else {
            return;
        };
        let Some(number) = self.card(card_id).map(|card| card.number) else {
            return;
        };
        let blocked = self
            .service()
            .and_then(|service| service.blocked(&board_id));
        match blocked {
            Err(error) => {
                self.error = Some(format!("Couldn't check what blocks #{number}: {error}"));
                cx.notify();
            }
            Ok(blocked) => match blocked.get(card_id).filter(|b| !b.is_empty()) {
                Some(blockers) => {
                    self.blocked = blocked.clone();
                    self.run_confirm = Some(RunConfirm {
                        card_id: card_id.to_string(),
                        number,
                        blockers: blockers.clone(),
                    });
                    cx.notify();
                }
                None => {
                    self.blocked = blocked;
                    self.open_run_picker(card_id.to_string(), window, cx);
                }
            },
        }
    }

    pub(super) fn run_anyway(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(confirm) = self.run_confirm.take() {
            self.open_run_picker(confirm.card_id, window, cx);
        }
    }

    pub(super) fn cancel_run_confirm(&mut self, cx: &mut Context<Self>) -> bool {
        if self.run_confirm.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }

    fn open_run_picker(&mut self, card_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let provider = self.run_options.first_provider();
        let model = cx.new(|cx| Input::field("Model", "Default model", content(0.4), cx));
        if let Some(default) = self.run_options.default_models.get(&provider) {
            let default = default.clone();
            model.update(cx, |input, cx| input.set_text(default, cx));
        }
        // The default is always one of the options shown: the card's first
        // local workspace project, else the first local project.
        let options = self.run_projects();
        let project = self
            .card_projects(&card_id)
            .iter()
            .find(|path| options.iter().any(|(known, _)| known == *path))
            .cloned()
            .or_else(|| options.first().map(|(path, _)| path.clone()));
        let start_focus = cx.focus_handle();
        window.focus(&start_focus, cx);
        self.run_picker = Some(RunPicker {
            card_id,
            provider,
            model,
            project,
            new_worktree: self.board_settings.starts_in_worktree(),
            error: None,
            start_focus,
        });
        cx.notify();
    }

    pub(super) fn close_run_picker(
        &mut self,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.run_picker.take().is_none() {
            return false;
        }
        if let Some(window) = window {
            window.focus(&self.focus, cx);
        }
        cx.notify();
        true
    }

    /// The projects the picker offers: the workspace's local ones.
    pub(crate) fn run_projects(&self) -> Vec<(String, String)> {
        self.projects
            .iter()
            .filter(|(path, _)| !is_remote(path))
            .cloned()
            .collect()
    }

    fn pick_model(&mut self, model: String, cx: &mut Context<Self>) {
        if let Some(picker) = &self.run_picker {
            picker
                .model
                .update(cx, |input, cx| input.set_text(model, cx));
        }
        cx.notify();
    }

    fn pick_provider(&mut self, provider: String, cx: &mut Context<Self>) {
        let default = self.run_options.default_models.get(&provider).cloned();
        if let Some(picker) = &mut self.run_picker {
            picker.provider = provider;
            let model = default.unwrap_or_default();
            picker
                .model
                .update(cx, |input, cx| input.set_text(model, cx));
        }
        cx.notify();
    }

    fn pick_project(&mut self, project: String, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.run_picker {
            picker.project = Some(project);
            picker.error = None;
        }
        cx.notify();
    }

    fn toggle_run_worktree(&mut self, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.run_picker {
            picker.new_worktree = !picker.new_worktree;
        }
        cx.notify();
    }

    /// Start: hand the request to the shell, which makes the session.
    pub(super) fn submit_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = &mut self.run_picker else {
            return;
        };
        let Some(project) = picker.project.clone() else {
            picker.error = Some("Choose a project".into());
            cx.notify();
            return;
        };
        if is_remote(&project) {
            picker.error = Some(REMOTE_REFUSED.into());
            cx.notify();
            return;
        }
        if !self.run_options.can_run(&picker.provider) {
            picker.error = Some(format!("{NO_AGENTS} {SET_UP_AGENTS}"));
            cx.notify();
            return;
        }
        let model = picker.model.read(cx).content.trim().to_string();
        let request = RunRequest {
            card_id: picker.card_id.clone(),
            provider: picker.provider.clone(),
            model: (!model.is_empty()).then_some(model),
            project,
            new_worktree: picker.new_worktree,
        };
        let ticked = request.new_worktree;
        self.close_run_picker(Some(window), cx);
        self.remember_run_worktree(ticked, cx);
        cx.emit(Event::RunWith(request));
    }

    /// The picker opens on what was ticked last time on this board.
    fn remember_run_worktree(&mut self, ticked: bool, cx: &mut Context<Self>) {
        if self.board_settings.run_worktree_choice != Some(ticked) {
            self.patch_settings(
                SettingsPatch {
                    run_worktree_choice: Some(Some(ticked)),
                    ..Default::default()
                },
                cx,
            );
        }
    }

    pub(super) fn render_run_confirm(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let confirm = self.run_confirm.as_ref()?;
        let message = confirm.message();
        let weak = cx.weak_entity();
        let body = modal::card_body()
            .id("board-run-blocked")
            .debug_selector(|| "board-run-blocked".into())
            .role(Role::AlertDialog)
            .aria_label(message.clone())
            .child(modal::title("Card is blocked"))
            .child(div().mt(px(8.)).child(modal::body(message)))
            .child(
                modal::actions()
                    .child(
                        modal::ghost_button("board-run-blocked-cancel", "Cancel")
                            .debug_selector(|| "board-run-blocked-cancel".into())
                            .cursor_pointer()
                            .tab_index(0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_run_confirm(cx);
                            })),
                    )
                    .child(
                        modal::primary_button("board-run-anyway", "Run anyway")
                            .debug_selector(|| "board-run-anyway".into())
                            .cursor_pointer()
                            .tab_index(0)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.run_anyway(window, cx)),
                            ),
                    ),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .child(modal::overlay(
                    "board-run-blocked",
                    modal::card().w(px(400.)).child(body),
                    move |_, cx| {
                        let _ = weak.update(cx, |this, cx| this.cancel_run_confirm(cx));
                    },
                ))
                .into_any_element(),
        )
    }

    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    pub(super) fn render_run_picker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.run_picker.as_ref()?;
        let number = self.card(&picker.card_id).map_or(0, |card| card.number);
        let option = |id: String, label: String, selected: bool| {
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .aria_selected(selected)
                .tab_index(0)
                .px(px(10.))
                .py(px(4.))
                .rounded(px(6.))
                .border_1()
                .border_color(if selected {
                    accent_color()
                } else {
                    content(0.1)
                })
                .text_size(px(12.))
                .text_color(content(if selected { 0.95 } else { 0.6 }))
                .cursor_pointer()
                .hover(|s| s.bg(content(0.06)))
                .focus_visible(|s| s.border_color(accent_color()))
                .child(label)
        };
        let group = |label: &'static str| {
            div().flex().flex_col().gap(px(6.)).child(
                div()
                    .text_size(px(12.))
                    .text_color(content(0.5))
                    .child(label),
            )
        };
        let providers = self
            .run_options
            .providers
            .iter()
            .enumerate()
            .map(|(index, (id, label))| {
                let pick = id.clone();
                option(
                    format!("board-run-provider-{index}"),
                    label.clone(),
                    *id == picker.provider,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_provider(pick.clone(), cx)))
                .on_key_down(cx.listener({
                    let pick = id.clone();
                    move |this, event: &gpui::KeyDownEvent, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.pick_provider(pick.clone(), cx)
                        }
                    }
                }))
            })
            .collect::<Vec<_>>();
        let no_agents = self.run_options.providers.is_empty();
        let missing = self
            .run_options
            .not_installed
            .iter()
            .enumerate()
            .map(|(index, (_, label))| {
                let selector = format!("board-run-missing-{index}");
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Label)
                    .aria_label(format!("{label}, not installed"))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(content(0.06))
                    .text_size(px(12.))
                    .text_color(content(0.35))
                    .child(label.clone())
            })
            .collect::<Vec<_>>();
        let run_projects = self.run_projects();
        let projects = run_projects
            .iter()
            .enumerate()
            .map(|(index, (path, name))| {
                let pick = path.clone();
                option(
                    format!("board-run-project-{index}"),
                    name.clone(),
                    picker.project.as_deref() == Some(path.as_str()),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_project(pick.clone(), cx)))
                .on_key_down(cx.listener({
                    let pick = path.clone();
                    move |this, event: &gpui::KeyDownEvent, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.pick_project(pick.clone(), cx)
                        }
                    }
                }))
            })
            .collect::<Vec<_>>();
        let typed = picker.model.read(cx).content.trim().to_string();
        let models = self
            .run_options
            .models
            .get(&picker.provider)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(index, (id, name))| {
                let pick = id.clone();
                option(format!("board-run-model-{index}"), name, typed == id)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_model(pick.clone(), cx)))
                    .on_key_down(cx.listener({
                        let pick = id.clone();
                        move |this, event: &gpui::KeyDownEvent, _, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                cx.stop_propagation();
                                this.pick_model(pick.clone(), cx)
                            }
                        }
                    }))
            })
            .collect::<Vec<_>>();
        let worktree = picker.new_worktree;
        let checkbox = div()
            .id("board-run-worktree")
            .debug_selector(|| "board-run-worktree".into())
            .role(Role::CheckBox)
            .aria_label("New worktree")
            .aria_toggled(if worktree {
                Toggled::True
            } else {
                Toggled::False
            })
            .tab_index(0)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .text_color(content(0.7))
            .cursor_pointer()
            .focus_visible(|s| s.text_color(content(1.)))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "space" {
                    cx.stop_propagation();
                    this.toggle_run_worktree(cx);
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_run_worktree(cx)))
            .child(
                div()
                    .size(px(14.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(content(0.3))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(worktree, |d| {
                        d.bg(content(0.9))
                            .child(icon("check", 9.).text_color(pane_fill()))
                    }),
            )
            .child("New worktree");
        let body = modal::card_body()
            .gap(px(14.))
            .child(modal::title(format!("Run #{number} with…")))
            .child(
                group("Provider").child(
                    div()
                        .id("board-run-providers")
                        .role(Role::RadioGroup)
                        .aria_label("Provider")
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(providers)
                        .when(no_agents, |d| {
                            d.child(
                                div()
                                    .id("board-run-no-agent")
                                    .debug_selector(|| "board-run-no-agent".into())
                                    .text_size(px(12.))
                                    .text_color(content(0.45))
                                    .child(NO_AGENTS),
                            )
                        }),
                ),
            )
            .when(!missing.is_empty(), |body| {
                body.child(
                    group("Not installed")
                        .child(
                            div()
                                .id("board-run-not-installed")
                                .debug_selector(|| "board-run-not-installed".into())
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(missing),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(content(0.45))
                                .child(SET_UP_AGENTS),
                        ),
                )
            })
            .child(
                group("Model")
                    .when(!models.is_empty(), |d| {
                        d.child(
                            div()
                                .id("board-run-models")
                                .role(Role::RadioGroup)
                                .aria_label("Model")
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(models),
                        )
                    })
                    .child(
                        div()
                            .id("board-run-model")
                            .debug_selector(|| "board-run-model".into())
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(content(0.12))
                            .flex()
                            .items_center()
                            .on_click({
                                let focus = picker.model.focus_handle(cx);
                                move |_, window, cx| window.focus(&focus, cx)
                            })
                            .child(picker.model.clone()),
                    ),
            )
            .child(
                group("Project").child(
                    div()
                        .id("board-run-projects")
                        .role(Role::RadioGroup)
                        .aria_label("Project")
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(projects)
                        .when(run_projects.is_empty(), |d| {
                            d.child(
                                div()
                                    .id("board-run-no-project")
                                    .debug_selector(|| "board-run-no-project".into())
                                    .text_size(px(12.))
                                    .text_color(content(0.45))
                                    .child(if self.projects.is_empty() {
                                        "Add a project to the workspace first"
                                    } else {
                                        REMOTE_REFUSED
                                    }),
                            )
                        }),
                ),
            )
            .child(checkbox)
            .children(picker.error.clone().map(|error| {
                div()
                    .id("board-run-error")
                    .debug_selector(|| "board-run-error".into())
                    .text_size(px(12.))
                    .text_color(diff_foreground(false))
                    .child(error)
            }))
            .child(
                modal::actions()
                    .mt(px(4.))
                    .child(
                        modal::ghost_button("board-run-cancel", "Cancel")
                            .debug_selector(|| "board-run-cancel".into())
                            .cursor_pointer()
                            .tab_index(0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_run_picker(Some(window), cx);
                            })),
                    )
                    .child(
                        modal::primary_button("board-run-start", "Start")
                            .debug_selector(|| "board-run-start".into())
                            .cursor_pointer()
                            .track_focus(&picker.start_focus)
                            .tab_index(0)
                            .focus_visible(|s| s.border_1().border_color(accent_color()))
                            .on_key_down(cx.listener(
                                |this, event: &gpui::KeyDownEvent, window, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                        cx.stop_propagation();
                                        this.submit_run(window, cx);
                                    }
                                },
                            ))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.submit_run(window, cx)),
                            ),
                    ),
            );
        let weak = cx.weak_entity();
        Some(
            div()
                .id("board-run-picker")
                .debug_selector(|| "board-run-picker".into())
                .role(Role::Dialog)
                .aria_label(format!("Run #{number} with"))
                .absolute()
                .inset_0()
                .child(modal::overlay(
                    "board-run-picker",
                    modal::card().w(px(480.)).child(body),
                    move |window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.close_run_picker(Some(window), cx);
                        });
                    },
                ))
                .into_any_element(),
        )
    }
}
