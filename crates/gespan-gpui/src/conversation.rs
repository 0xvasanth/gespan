mod accounts;
pub(crate) mod approval_card;
mod approvals;
mod attachment_drop;
mod background_tasks;
mod btw;
mod commands;
mod continue_outside;
pub(crate) use continue_outside::ContinueOutside;
pub(crate) mod composer_card;
pub(crate) mod composer_features;
mod composer_shelf;
pub(crate) mod dictation;
mod edit_last_turn;
#[cfg(test)]
mod empty_arcade_tests;
pub(crate) mod find;
mod follow_up;
pub(crate) mod git_actions;
mod history;
mod hold;
mod orchestration_card;
pub(crate) use browser::BrowserTabOpened;
pub(crate) use hold::HoldChanged;
mod browser;
#[cfg(test)]
mod browser_launch_tests;
#[cfg(test)]
mod browser_tests;
#[cfg(test)]
mod composer_card_tests;
mod mobile;
#[cfg(test)]
mod model_welcome_tests;
#[cfg(test)]
mod new_worktree_base_tests;
mod notifications;
mod pilot;
mod remote;
pub(crate) mod remote_plans;
mod response_menu;
mod sign_in;
#[cfg(test)]
mod submission_tests;
mod title;
mod watching;
use crate::{
    composer_motion::ComposerMotion,
    git_picker::{GitPicker, Mode as GitMode, Picked as GitPicked},
    input,
    pickers::{
        ModelList, ModelPicked, cached_model_name, model_display_name, model_name, remember_model,
    },
    popover::{
        Align, Anchor, AnchorSlot, Flyout, Menu, MenuAction, MenuEvent, MenuItem, MenuStyle, Side,
        menu_popover, popover,
    },
    response_actions::{Request as ResponseRequest, Transfer},
    runtime::{Database, locked, run_turn},
    theme::*,
    transcript::TranscriptView,
};
pub(crate) use accounts::UsageResumed;
use gespan_core::{
    agent::{AccessMode, Approval, Control, Decision, Settings},
    catalog::{self, Model},
};
use gespan_core::{provider::Kind, store::Session};
use gpui::{
    AnyElement, Context, CursorStyle, Entity, EventEmitter, Focusable, MouseButton, Role,
    SharedString, StyleRefinement, Subscription, Window, canvas, div, prelude::*, px,
};
pub(crate) use mobile::{Waiting as MobileWaiting, mobile_access_modes};
pub(crate) use pilot::QueueChanged as PilotQueueChanged;
pub(crate) use pilot::Submitted as PilotSubmitted;
#[cfg(test)]
pub(crate) use pilot::internal_header;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
pub(crate) use watching::StopWatching;
/// The yellow of anything waiting on the user: a watch chip, a decision card.
pub(crate) use watching::WAITING as WATCH_WAITING;
// Keep empty and docked composers aligned with the transcript column. Below
// this width the empty session drops its title.
const COMPOSER_COLUMN: f32 = COLUMN;
// RUNTIME_MODE_LABEL and RUNTIME_MODE_HINT from the React session model,
// with AccessPicker's icons; Full access is amber.
const ACCESS_MODES: &[(&str, &str, &str, &str)] = &[
    (
        "supervised",
        "Supervised",
        "Ask before commands and file changes.",
        "square-lock",
    ),
    (
        "auto-accept-edits",
        "Auto-accept edits",
        "Auto-approve edits, ask before other actions.",
        "pencil-edit",
    ),
    (
        "auto",
        "Auto",
        "An AI reviewer can approve or deny actions.",
        "sparkles",
    ),
    (
        "full-access",
        "Full access",
        "Allow commands, edits, and supported MCP confirmations in non-plan turns without prompts.",
        "shield-alert",
    ),
];
gpui::actions!(
    conversation,
    [
        /// Opens Settings at the providers page (Agent CLIs).
        OpenAgentSettings
    ]
);

/// The access-mode menu's rows, without provider-specific hints, for pickers
/// outside a session: Read-only, then `ACCESS_MODES`, `checked` ticked.
pub(crate) fn access_menu_items(checked: &str) -> Vec<MenuItem> {
    let mut items = vec![
        MenuAction::new("access:read-only", "Read-only")
            .icon("square-lock")
            .description("Inspect without changing files.")
            .checked(checked == "read-only")
            .into(),
    ];
    items.extend(ACCESS_MODES.iter().map(|(id, label, hint, glyph)| {
        let action = MenuAction::new(format!("access:{id}"), *label)
            .icon(glyph)
            .description(*hint)
            .checked(checked == *id);
        MenuItem::from(if *id == "full-access" {
            action.icon_color(tint(AMBER_400, 0.9))
        } else {
            action
        })
    }));
    items
}
// Tailwind v4 accents the composer menus tint their icons with.
const YELLOW_300: u32 = 0xffdf20;
const FUCHSIA_300: u32 = 0xf4a8ff;
const AMBER_400: u32 = 0xffb900;
fn tint(color: u32, alpha: f32) -> gpui::Hsla {
    let mut c: gpui::Hsla = gpui::rgb(color).into();
    c.a = alpha;
    c
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComposerMenu {
    Add,
    Model,
    /// ModelPicker's recent models, on right-click or `App: Switch Model`.
    Recent,
    Access,
    Account,
    Workspace,
    /// A Pilot's model setting pill: 0 is effort, then each model control.
    Setting(usize),
    /// The commit pill's chevron above the composer.
    GitActions,
}
struct OpenMenu {
    kind: ComposerMenu,
    menu: Entity<Menu>,
    _events: Vec<Subscription>,
}
use response_menu::ResponseMenu;
pub(crate) struct SessionChanged;
/// The chat moved into the worktree it was asked to make: its path.
pub(crate) struct WorktreeCreated(pub(crate) String);
/// The branch of the chat's worktree, at this path, took a generated name.
pub(crate) struct WorktreeRenamed(pub(crate) String);
/// The agent changed the linked ticket through its ticket tools.
pub(crate) struct TicketChanged(pub(crate) crate::runtime::TicketChange);
pub(crate) struct ChooseFolder(pub(crate) AnchorSlot);
/// The review card asked to open the session's recorded changes.
pub(crate) struct OpenSessionChanges(pub(crate) crate::review::ReviewTab);
#[expect(clippy::struct_excessive_bools, reason = "older than the limit")]
pub(crate) struct Conversation {
    /// The thread's browser tabs, for the globe beside the pills.
    browser: browser::State,
    _browser: Option<Subscription>,
    editing_last_turn: edit_last_turn::State,
    find: find::State,
    sign_in: sign_in::State,
    btw: Option<Entity<btw::Btw>>,
    /// The composer box the /btw sheet morphs out of, and how visible the
    /// composer is under the sheet.
    btw_home: (AnchorSlot, f32),
    _btw_observer: Option<Subscription>,
    pub(crate) summary: Session,
    remote_state: remote::State,
    remote_plans: remote_plans::State,
    store: Database,
    pub(crate) transcript: Entity<TranscriptView>,
    pub(crate) review: Entity<crate::session_review::SessionReview>,
    _review_events: Subscription,
    _review_observation: Subscription,
    pub(crate) input: Entity<input::Input>,
    completion: Entity<crate::composer_completion::Completion>,
    _completion_event: Subscription,
    _command_removal: Subscription,
    _draft_observation: Subscription,
    _input_focus: Option<[Subscription; 2]>,
    pub(crate) dictation: Entity<dictation::Dictation>,
    _dictation: Subscription,
    draft_has_value: bool,
    folder_selected: bool,
    follow_ups: follow_up::FollowUps,
    background: background_tasks::BackgroundTasks,
    watching: watching::Watching,
    attachments: Vec<std::path::PathBuf>,
    pending_attachments: Vec<std::path::PathBuf>,
    attachment_photos: std::collections::HashMap<
        std::path::PathBuf,
        Entity<crate::transcript::attachments::Photo>,
    >,
    attaching: bool,
    /// A send is waiting to learn where this chat's project folder went.
    locating_project: bool,
    /// This chat's folder identity was recorded, so a later rename is found.
    project_remembered: bool,
    folder_is_missing: fn(&str) -> bool,
    file_drag: bool,
    attachment_error: Option<String>,
    app_environment: std::collections::HashMap<String, String>,
    /// The sibling roster the next turn would carry, kept current by the shell.
    roster: Option<String>,
    /// The fingerprint of the roster this chat's agent was last told.
    last_roster: Option<u64>,
    /// The roster the running turn carries, until the agent finishes it.
    roster_in_flight: Option<u64>,
    /// How many turns have ended, and how the last one did, for the
    /// session that started this one.
    pub(crate) turn_ends: u64,
    /// Turns the user typed, which start a fresh hop count for messages.
    pub(crate) typed_turns: u64,
    /// How the last turn ended, until the next one starts. `None` before
    /// any turn, and for work that is not a turn (`/compact`).
    pub(crate) last_outcome: Option<crate::runtime::outcome::TurnOutcome>,
    /// The running turn's policy, independent of the next composer's mode.
    pub(crate) app_read_only: bool,
    planning_orchestration: bool,
    orchestration_plan_checked: bool,
    pub(crate) orchestration_plan: Option<gespan_core::orchestration::Plan>,
    plan_card: orchestration_card::PlanCard,
    orchestration_paused: bool,
    orchestration_error: Option<String>,
    pub(crate) orchestration_progress: Option<String>,
    status: String,
    loaded: bool,
    history_unloaded: bool,
    /// A turn's update skipped rows this view never got; reload once it ends.
    history_out_of_sync: bool,
    history_actions: std::collections::VecDeque<history::HistoryAction>,
    pending_search: Option<(usize, String)>,
    /// A background row clicked before the session finished loading.
    pending_tool: Option<String>,
    loading: bool,
    pub(crate) busy: bool,
    /// The provider the running turn launched on. During a handoff it is the
    /// incoming provider, while the pending switch still names the outgoing one.
    pub(crate) turn_provider: Option<String>,
    /// The UI is idle; serialize the next launch behind the worker's last save.
    stopping: bool,
    /// Alive while this chat's turn is running, agent included.
    turn_alive: std::sync::Weak<()>,
    notification_cancelled: bool,
    /// The store's saved-draft flag, until the conversation loads its own.
    pub(crate) draft_hint: bool,
    /// The provider model for the next turn; `None` uses its configured default.
    model: Option<String>,
    resolved_model: Option<String>,
    pub(crate) settings: Settings,
    pub(crate) pilot_turn: u64,
    pub(crate) submission_generation: u64,
    pilot_ui: pilot::ChatState,
    project_appearance: gespan_core::project_appearance::ProjectAppearance,
    classic_layout: bool,
    catalog: Vec<Model>,
    catalog_epoch: u64,
    account_switching: bool,
    _usage_clock: gpui::Task<()>,
    /// Re-renders when CLI detection lands, so the no-agent state clears.
    _installed: Subscription,
    _account_usage: Option<Subscription>,
    approvals: std::collections::VecDeque<Approval>,
    approval_ui: approvals::State,
    questions:
        std::collections::VecDeque<(Entity<crate::questions::QuestionCard>, Vec<Subscription>)>,
    question_overlay: crate::questions::Overlay,
    pub(crate) controls: Option<std::sync::mpsc::Sender<Control>>,
    /// Where this session rests while the app is on hold.
    pub(crate) held: Option<gespan_core::hold::Reason>,
    /// Hold was sent to the running turn and its safe point is pending.
    pub(crate) hold_requested: bool,
    /// The held turn was interrupted and is draining.
    hold_interrupted: bool,
    branch: Option<String>,
    git: Option<gespan_core::git::Snapshot>,
    git_picker: Option<Entity<GitPicker>>,
    git_events: Option<Subscription>,
    preparing_worktree: bool,
    context: Option<gespan_core::context::Usage>,
    context_hovered: bool,
    /// The submit button's morph between square and labelled pill.
    send_morph: std::cell::RefCell<crate::send_morph::Morph>,
    menu: Option<OpenMenu>,
    add_anchor: AnchorSlot,
    model_anchor: AnchorSlot,
    /// What the next message starts from, shown above the input.
    composer_card: Option<composer_card::ComposerCard>,
    composer_placeholder: SharedString,
    /// The note the next launched turn carries as a card.
    pending_note: Option<Box<gespan_core::notes::Note>>,
    /// The composer box, which places the Opus welcome scene beside it.
    composer_box_anchor: AnchorSlot,
    /// The welcome scene for a just-picked model, cleared when it ends.
    model_welcome: Option<(crate::model_welcome::Run, gpui::Task<()>)>,
    access_anchor: AnchorSlot,
    account_anchor: AnchorSlot,
    workspace_anchor: AnchorSlot,
    git_action_anchor: AnchorSlot,
    /// Files this session's edit tools changed, across its whole history.
    session_edits: Vec<String>,
    /// Where `session_edits` stand in Git: uncommitted ones show the pill.
    session_git: gespan_core::git::SessionChanges,
    /// The session's latest action commit is on no remote yet: the pill offers Push.
    session_unpushed: bool,
    session_edits_generation: u64,
    branch_anchor: AnchorSlot,
    context_anchor: AnchorSlot,
    continue_anchor: AnchorSlot,
    composer_anchor: AnchorSlot,
    composer_motion: ComposerMotion,
    narrow: bool,
    // A split or review pane sits beside this chat; only then does a narrow
    // pane rest the composer where it docks.
    beside_pane: bool,
    /// Set on an inbox item's Ask conversation: messages reach the agent
    /// wrapped in this item's context, and cannot be saved as drafts.
    inbox_ask: Option<gespan_core::inbox::ask::Context>,
    arcade: Option<(Entity<crate::arcade::Arcade>, Subscription)>,
    runner: Option<Entity<crate::composer_runner::Runner>>,
    cancel: Arc<AtomicBool>,
    title_cancel: Option<Arc<AtomicBool>>,
    /// The message a worktree being created is named after, once it exists.
    branch_seed: Option<String>,
    branch_cancel: Option<Arc<AtomicBool>>,
    /// Stands in for the provider's branch name suggestion in tests.
    #[cfg(test)]
    test_branch_name: Option<String>,
    _submission: Subscription,
    _alternate_submission: Subscription,
    response_events: Option<Subscription>,
    response_menu: Option<ResponseMenu>,
    response_request: Option<(usize, gespan_core::response::TransferKind, Instant)>,
}
impl Drop for Conversation {
    fn drop(&mut self) {
        if !self.summary.cwd.starts_with("remote://") {
            self.cancel.store(true, Ordering::Relaxed);
        }
        self.cancel_title_generation();
        if let Some(cancel) = self.branch_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}
impl Conversation {
    /// Seed workspace metadata before an unloaded blank can render or submit.
    /// Loaded/running conversations keep their current agent settings.
    pub(crate) fn restore_worktree(
        &mut self,
        path: Option<String>,
        branch: Option<String>,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if !self.loaded && self.settings.revision == 0 && self.settings.worktree_cwd != path {
            self.settings.worktree_cwd = path;
            self.git = self
                .settings
                .worktree_cwd
                .as_deref()
                .and_then(crate::git_cache::get);
            self.branch = branch.or_else(|| self.git.as_ref().and_then(|s| s.current.clone()));
            self.sync_tool_paths(cx);
            cx.notify();
        } else if !self.loaded && branch.is_some() && self.branch != branch {
            self.branch = branch;
            cx.notify();
        }
        self.settings.worktree_cwd.clone()
    }
    pub(crate) fn settings_models(&self) -> Vec<(String, String)> {
        self.catalog
            .iter()
            .map(|model| {
                (
                    model.id.clone(),
                    model_display_name(
                        Kind::from_id(&self.summary.provider),
                        &model.id,
                        &model.name,
                    )
                    .to_string(),
                )
            })
            .collect()
    }
    pub(crate) fn set_classic_layout(&mut self, classic: bool, cx: &mut Context<Self>) {
        if self.classic_layout != classic {
            self.classic_layout = classic;
            cx.notify();
        }
    }
    /// Marks this as an inbox item's Ask conversation.
    pub(crate) fn set_inbox_ask(&mut self, context: gespan_core::inbox::ask::Context) {
        self.inbox_ask = Some(context);
    }
    pub(crate) fn inbox_ask_key(&self) -> Option<String> {
        self.inbox_ask.as_ref().map(|context| context.key.clone())
    }
    /// What the agent receives for a prepared message. A raw native command
    /// must stay first in the prompt, so it goes unwrapped.
    pub(super) fn ask_prompt(&self, prepared: String) -> String {
        match &self.inbox_ask {
            Some(context)
                if !gespan_core::provider::is_raw_command(
                    Kind::from_id(&self.summary.provider),
                    &prepared,
                ) =>
            {
                gespan_core::inbox::ask::prompt(context, &prepared)
            }
            _ => prepared,
        }
    }
    pub(crate) fn set_beside_pane(&mut self, beside: bool, cx: &mut Context<Self>) {
        if self.beside_pane != beside {
            self.beside_pane = beside;
            cx.notify();
        }
    }
    pub(crate) fn set_project_appearance(
        &mut self,
        appearance: gespan_core::project_appearance::ProjectAppearance,
        cx: &mut Context<Self>,
    ) {
        if self.project_appearance != appearance {
            self.project_appearance = appearance;
            cx.notify();
        }
    }
    /// The session card's compact model/status header and workspace details.
    /// Its latest message is saved as a draft, not sent (`session.draft`).
    pub(crate) fn has_saved_draft(&self) -> bool {
        if self.loaded {
            self.follow_ups.state.draft.is_some()
        } else {
            self.draft_hint
        }
    }
    pub(crate) fn draft_text(&self, cx: &gpui::App) -> String {
        self.input.read(cx).content.to_string()
    }
    pub(crate) fn set_draft_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_text(text, cx));
    }
    pub(crate) fn archive_shortcut_blocked(&self, cx: &gpui::App) -> bool {
        self.menu.is_some()
            || self.response_menu.is_some()
            || self.git_picker.is_some()
            || self.needs_approval()
            || self.input.read(cx).is_composing()
    }
    pub(crate) fn needs_approval(&self) -> bool {
        !self.approvals.is_empty() || !self.questions.is_empty()
    }
    /// Shows a provider question and routes its answer back to the provider.
    pub(crate) fn add_question(
        &mut self,
        request: gespan_core::agent::Question,
        cx: &mut Context<Self>,
    ) {
        let card = cx.new(|cx| crate::questions::QuestionCard::new(request, cx));
        let events = cx.subscribe(
            &card,
            |this, card, reply: &crate::questions::Answered, cx| {
                if this
                    .questions
                    .front()
                    .is_none_or(|(card, _)| card.read(cx).id() != reply.id)
                {
                    return;
                }
                let before = this.needs_approval();
                let decision = reply
                    .answers
                    .clone()
                    .map_or(Decision::Deny, Decision::Answer);
                if this.controls.as_ref().is_none_or(|controls| {
                    controls
                        .send(Control {
                            id: reply.id.clone(),
                            decision,
                        })
                        .is_err()
                }) {
                    this.status = "The provider is no longer waiting for this answer".into();
                    cx.notify();
                    return;
                }
                // The user's own words, for checking the agent's decision proposals.
                if let Some(answers) = &reply.answers
                    && gespan_core::decisions::enabled()
                {
                    crate::decision_log::record_answers(this.summary.id, answers);
                }
                let record = {
                    let question = card.read(cx);
                    this.task_record(
                        crate::my_tasks::record::question_key(this.summary.id, &reply.id),
                        gespan_core::tasks::Kind::Question,
                        question.headline().to_owned(),
                        crate::my_tasks::record::question_request(question.request()),
                    )
                    .answered(
                        crate::my_tasks::record::question_answer(
                            question.request(),
                            reply.answers.as_deref(),
                        ),
                        serde_json::json!(reply.answers),
                        gespan_core::time::now_ms(),
                    )
                };
                this.keep_task_answer(record);
                if let Some((card, _)) = this.questions.pop_front() {
                    this.question_overlay.release(card, cx);
                }
                this.status = if !this.approvals.is_empty() {
                    "Waiting for approval"
                } else if !this.questions.is_empty() {
                    "Waiting for your answer"
                } else {
                    "Working…"
                }
                .into();
                if before != this.needs_approval() {
                    cx.emit(SessionChanged);
                }
                cx.notify();
            },
        );
        let keep_open = cx.subscribe(
            &card,
            |this, _, request: &crate::questions::KeptOpen, cx| {
                if let Some(controls) = &this.controls {
                    let _ = controls.send(Control {
                        id: request.id.clone(),
                        decision: Decision::KeepOpen,
                    });
                }
                cx.emit(SessionChanged);
                cx.notify();
            },
        );
        self.questions.push_back((card, vec![events, keep_open]));
        self.status = "Waiting for your answer".into();
    }
    #[cfg(test)]
    pub(crate) fn set_approvals_for_test(&mut self, approvals: Vec<Approval>) {
        self.approvals = approvals.into();
    }
    /// Ends once the running turn's agent has exited.
    pub(crate) fn turn_exit(&self) -> std::sync::Weak<()> {
        self.turn_alive.clone()
    }
    #[cfg(test)]
    pub(crate) fn set_turn_exit_for_test(&mut self, turn: std::sync::Weak<()>) {
        self.turn_alive = turn;
    }
    pub(crate) fn responding(&self) -> bool {
        self.busy && !self.stopping
    }
    pub(crate) fn preview(&self, done: bool) -> AnyElement {
        let kind = Kind::from_id(&self.summary.provider);
        let model = self.resolved_model.as_deref().or(self.model.as_deref());
        let name = self
            .catalog
            .iter()
            .find(|entry| Some(entry.id.as_str()) == model)
            .map(|entry| model_display_name(kind, &entry.id, &entry.name))
            .unwrap_or_else(|| model_name(kind, model));
        let cwd = self
            .settings
            .worktree_cwd
            .as_deref()
            .unwrap_or(&self.summary.cwd);
        let directory = std::env::var_os("HOME")
            .and_then(|home| {
                Path::new(cwd).strip_prefix(home).ok().map(|path| {
                    if path.as_os_str().is_empty() {
                        "~".to_owned()
                    } else {
                        format!("~/{}", path.display())
                    }
                })
            })
            .unwrap_or_else(|| cwd.to_owned());
        let linked =
            self.settings.worktree_cwd.is_some() || self.git.as_ref().is_some_and(|git| git.linked);
        let detail = |label: &'static str, value: String| {
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .w(px(72.))
                        .flex_shrink_0()
                        .text_color(content(0.45))
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(content(0.8))
                        .child(value),
                )
        };
        div()
            .px_3()
            .py_2p5()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(11.))
                            .text_color(content(0.55))
                            .child(provider_icon(&self.summary.provider, 14.))
                            .child(div().min_w_0().truncate().child(name)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .text_color(if self.needs_approval() {
                                gpui::rgb(0xfbbf24).into()
                            } else if self.responding() {
                                accent_color()
                            } else if done {
                                gpui::rgb(0x34d399).into()
                            } else {
                                content(0.45)
                            })
                            .child(if self.needs_approval() {
                                "Needs approval".to_owned()
                            } else if self.busy {
                                "Working…".to_owned()
                            } else if done {
                                "Done".to_owned()
                            } else if self.loading {
                                "Loading…".to_owned()
                            } else {
                                gespan_core::time::relative(
                                    self.summary.updated_at,
                                    gespan_core::time::now_ms(),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .mt_1p5()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(content(1.))
                    .child(self.display_title()),
            )
            .child(
                div()
                    .mt_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(content(0.08))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when_some(self.branch.clone(), |d, branch| {
                        d.child(detail("Branch", branch))
                    })
                    .child(detail(
                        if linked { "Worktree" } else { "Directory" },
                        directory,
                    )),
            )
            .into_any_element()
    }

    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    pub(crate) fn new(summary: Session, store: Database, cx: &mut Context<Self>) -> Self {
        let input = cx.new(input::Input::session_composer);
        // A new tab shows its folder's checkout from the first frame; the
        // load below confirms it rather than popping it in.
        let git = (!summary.has_messages)
            .then(|| crate::git_cache::get(&summary.cwd))
            .flatten();
        let completion = cx.new(|cx| {
            crate::composer_completion::Completion::new(input.clone(), summary.cwd.clone(), cx)
                .with_store(store.clone())
        });
        completion.update(cx, |completion, cx| {
            completion.set_provider(&summary.provider, cx)
        });
        let completion_event = cx.subscribe(
            &completion,
            |this, _, event: &crate::composer_completion::ModePicked, cx| {
                if event.0 == "add-to-folder" {
                    this.request_folder(cx);
                } else {
                    this.enable_mode(event.0, cx);
                }
            },
        );
        let command_removal = cx.subscribe(&input, |this, _, event: &input::CommandRemoved, cx| {
            this.clear_mode(event.0, cx)
        });
        let draft_observation = cx.observe(&input, |this, input, cx| {
            let content = input.read(cx).content.clone();
            let folder = gespan_core::composer::consume_command(&content, "add-to-folder");
            if folder.is_none() {
                this.folder_selected = false;
            }
            if !this.folder_selected
                && folder == Some("")
                && content.ends_with(' ')
                && !input.read(cx).is_composing()
            {
                input.update(cx, |input, cx| {
                    input.set_text(content.trim_end().into(), cx)
                });
                this.request_folder(cx);
            }
            let has_value = input.read(cx).has_message_text();
            if this.draft_has_value != has_value {
                this.draft_has_value = has_value;
                cx.notify();
            }
            this.open_typed_btw(cx);
        });
        input.update(cx, |input, _| input.set_alternate_submit(true));
        let submission = cx.subscribe(&input, |this, _, _: &input::Submitted, cx| {
            this.send_typed(cx)
        });
        let dictation = cx.new(|cx| dictation::Dictation::new(input.downgrade(), cx));
        let dictation_observation = cx.observe(&dictation, |_, _, cx| cx.notify());
        let alternate_submission = cx
            .subscribe(&input, |this, _, _: &input::AlternateSubmitted, cx| {
                this.send_follow_up(true, true, cx)
            });
        let review =
            cx.new(|_| crate::session_review::SessionReview::new(summary.id, summary.cwd.clone()));
        let review_events = cx.subscribe(&review, |this, review, event, cx| match event {
            crate::session_review::SessionReviewEvent::Open { path } => {
                let (session, cwd) = review.read(cx).session();
                cx.emit(OpenSessionChanges(crate::review::ReviewTab::Session {
                    cwd: cwd.to_owned(),
                    session,
                    path: path.clone(),
                }));
            }
            // Undo and Keep may rewrite files; the checkout's views reread.
            crate::session_review::SessionReviewEvent::Changed => {
                this.refresh_git(cx);
                cx.emit(SessionChanged);
            }
        });
        let review_observation = cx.observe(&review, |this, review, cx| {
            let shown = review.read(cx).shown();
            this.transcript
                .update(cx, |view, cx| view.set_review_shown(shown, cx));
            cx.notify();
        });
        let transcript = cx.new(|_| {
            let mut view = TranscriptView::new();
            view.identity(&summary.provider, Kind::from_id(&summary.provider).label());
            view.file_link_base = Some(summary.cwd.clone());
            view.thread = Some(summary.id);
            view.set_review(review.clone().into());
            view
        });
        let account = crate::accounts::get(cx)
            .map(|center| {
                center
                    .read(cx)
                    .selected(Kind::from_id(&summary.provider), &summary.cwd)
            })
            .unwrap_or_default();
        let usage_clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(30))
                    .await;
                if this.update(cx, |this, cx| this.tick_usage(cx)).is_err() {
                    break;
                }
            }
        });
        let account_usage = crate::accounts::get(cx).map(|center| {
            cx.observe(&center, |this, _, cx| {
                if this.settings.usage_limit.is_some() {
                    this.tick_usage(cx);
                }
            })
        });
        let browser = browser::State::new(summary.id, cx);
        let browser_observation = Self::observe_browser(cx);
        Self {
            browser,
            _browser: browser_observation,
            editing_last_turn: Default::default(),
            find: Default::default(),
            sign_in: Default::default(),
            btw: None,
            btw_home: (AnchorSlot::default(), 1.),
            _btw_observer: None,
            store,
            pilot_turn: 0,
            submission_generation: 0,
            pilot_ui: pilot::ChatState::default(),
            transcript,
            review,
            _review_events: review_events,
            _review_observation: review_observation,
            input,
            completion,
            _completion_event: completion_event,
            _command_removal: command_removal,
            _draft_observation: draft_observation,
            _input_focus: None,
            dictation,
            _dictation: dictation_observation,
            draft_has_value: false,
            folder_selected: false,
            follow_ups: Default::default(),
            background: Default::default(),
            watching: Default::default(),
            attachments: Vec::new(),
            pending_attachments: Vec::new(),
            attachment_photos: Default::default(),
            attaching: false,
            locating_project: false,
            project_remembered: false,
            // Test chats use made-up folders.
            folder_is_missing: if cfg!(test) {
                |_| false
            } else {
                gespan_core::project_location::folder_is_missing
            },
            file_drag: false,
            attachment_error: None,
            app_environment: Default::default(),
            roster: None,
            last_roster: None,
            roster_in_flight: None,
            turn_ends: 0,
            typed_turns: 0,
            last_outcome: None,
            app_read_only: false,
            planning_orchestration: false,
            orchestration_plan_checked: false,
            orchestration_plan: None,
            plan_card: Default::default(),
            orchestration_paused: false,
            orchestration_error: None,
            orchestration_progress: None,
            status: "Loading conversation…".into(),
            loaded: false,
            history_unloaded: false,
            history_out_of_sync: false,
            history_actions: Default::default(),
            pending_search: None,
            pending_tool: None,
            loading: false,
            busy: false,
            stopping: false,
            turn_alive: std::sync::Weak::new(),
            notification_cancelled: false,
            draft_hint: false,
            model: std::env::var(format!("GESPAN_{}_MODEL", summary.provider.to_uppercase())).ok(),
            resolved_model: None,
            settings: Settings {
                account,
                // The app's last-used access is for new chats. A conversation
                // that exists has its own, which this must never stand in for.
                access: if summary.has_messages {
                    AccessMode::Supervised
                } else {
                    default_access(cx)
                },
                effort: preferred_effort(&summary.provider, cx),
                ..Default::default()
            },
            project_appearance: Default::default(),
            classic_layout: false,
            catalog: Vec::new(),
            catalog_epoch: 0,
            account_switching: false,
            _usage_clock: usage_clock,
            _installed: cx.observe_global::<crate::installed_providers::InstalledProviders>(
                |_, cx| cx.notify(),
            ),
            _account_usage: account_usage,
            approvals: Default::default(),
            approval_ui: Default::default(),
            questions: Default::default(),
            question_overlay: Default::default(),
            controls: None,
            held: None,
            hold_requested: false,
            hold_interrupted: false,
            branch: git.as_ref().and_then(|s| s.current.clone()),
            git,
            git_picker: None,
            git_events: None,
            preparing_worktree: false,
            context: None,
            context_hovered: false,
            send_morph: Default::default(),
            menu: None,
            add_anchor: AnchorSlot::default(),
            model_anchor: AnchorSlot::default(),
            composer_card: None,
            composer_placeholder: SharedString::default(),
            pending_note: None,
            composer_box_anchor: AnchorSlot::default(),
            model_welcome: None,
            access_anchor: AnchorSlot::default(),
            account_anchor: AnchorSlot::default(),
            workspace_anchor: AnchorSlot::default(),
            git_action_anchor: AnchorSlot::default(),
            session_edits: Vec::new(),
            session_git: Default::default(),
            session_unpushed: false,
            session_edits_generation: 0,
            branch_anchor: AnchorSlot::default(),
            context_anchor: AnchorSlot::default(),
            continue_anchor: AnchorSlot::default(),
            composer_anchor: AnchorSlot::default(),
            composer_motion: ComposerMotion::default(),
            narrow: false,
            beside_pane: false,
            inbox_ask: None,
            arcade: None,
            runner: None,
            cancel: Arc::new(AtomicBool::new(false)),
            turn_provider: None,
            title_cancel: None,
            branch_seed: None,
            branch_cancel: None,
            #[cfg(test)]
            test_branch_name: None,
            _submission: submission,
            _alternate_submission: alternate_submission,
            response_events: None,
            response_menu: None,
            response_request: None,
            summary,
            remote_state: remote::State::default(),
            remote_plans: remote_plans::State::default(),
        }
    }
    pub(crate) fn reveal_search(&mut self, row: usize, query: String, cx: &mut Context<Self>) {
        if !self.loaded || self.history_unloaded {
            self.pending_search = Some((row, query));
            self.load(cx);
            return;
        }
        self.transcript
            .update(cx, |view, cx| view.reveal_saved_search(row, &query, cx));
    }
    /// Reads this conversation's older turns for the transcript as it scrolls.
    pub(crate) fn history_pager(&self) -> crate::transcript::HistoryPager {
        let store = self.store.clone();
        let id = self.summary.id;
        Arc::new(move |before, all| locked(&store)?.load_before(id, before, all))
    }
    /// Scrolls the transcript to a sub-agent block and opens it.
    pub(crate) fn reveal_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        if !self.loaded || self.history_unloaded {
            self.pending_tool = Some(tool_id.to_owned());
            self.load(cx);
            return;
        }
        self.transcript
            .update(cx, |view, cx| view.reveal_tool(tool_id, cx));
    }
    /// Completes the reveals asked for while the session was loading.
    fn finish_pending_reveals(&mut self, cx: &mut Context<Self>) {
        if let Some((row, query)) = self.pending_search.take() {
            self.reveal_search(row, query, cx);
        }
        if let Some(tool_id) = self.pending_tool.take() {
            self.reveal_tool(&tool_id, cx);
        }
    }
    pub(crate) fn load(&mut self, cx: &mut Context<Self>) {
        if self.is_remote() {
            self.load_remote(cx);
            return;
        }
        if self.history_unloaded {
            self.reload_history(cx);
            return;
        }
        if self.loaded || self.loading {
            return;
        }
        self.loading = true;
        self.refresh_catalog(cx);
        let store = self.store.clone();
        let id = self.summary.id;
        let cwd = self.summary.cwd.clone();
        let pilot = self.settings.pilot.is_some();
        let provider = self.summary.provider.clone();
        let provider_id = self.summary.provider_id.clone();
        let work = cx.background_executor().spawn(async move {
            let settings = locked(&store).and_then(|s| s.agent_settings(id));
            let execution_cwd = settings
                .as_ref()
                .ok()
                .and_then(|s| s.as_ref())
                .and_then(|s| s.worktree_cwd.as_deref())
                .unwrap_or(&cwd);
            let git = crate::git_cache::load(Path::new(execution_cwd)).ok();
            (
                locked(&store)
                    .and_then(|s| {
                        let history = s.load(id)?;
                        let edits = if pilot {
                            Vec::new()
                        } else {
                            git_actions::restored_session_edits(&s, id, &history.rows)?
                        };
                        Ok((history, edits))
                    })
                    .map(|(mut history, edits)| {
                        gespan_core::provider::recover_cursor_subagents(
                            &provider,
                            provider_id.as_deref(),
                            &mut history.rows,
                        );
                        (
                            crate::transcript::PreparedHistory::new(history.rows, pilot),
                            edits,
                        )
                    }),
                git,
                settings,
                locked(&store).and_then(|s| s.context_usage(id)),
                locked(&store).and_then(|s| s.follow_ups(id)),
                locked(&store).and_then(|s| s.history_before(id)),
            )
        });
        cx.spawn(async move |this, cx| {
            let (result, git, settings, context, follow_ups, before) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                this.branch = git.as_ref().and_then(|s| s.current.clone());
                this.git = git;
                this.context = context.ok().flatten();
                match follow_ups {
                    Ok(state) => {
                        this.follow_ups.persisted = state.revision;
                        this.follow_ups.state = state;
                        let draft = this.follow_ups.state.draft.clone();
                        if draft.is_some() {
                            this.summary.has_messages = true;
                        }
                        this.transcript
                            .update(cx, |view, cx| view.set_saved_draft(draft, cx));
                    }
                    Err(error) => {
                        this.status = error;
                        return;
                    }
                }
                // The composer may have a newer revision while history loads;
                // historical turn provenance still belongs to the loaded rows.
                if let Ok(Some(settings)) = &settings {
                    this.transcript
                        .update(cx, |view, _| view.set_turns(settings.turns.clone()));
                    this.settings.turns = settings.turns.clone();
                }
                if let Ok(Some(mut settings)) = settings
                    && settings.revision >= this.settings.revision
                {
                    if !this.summary.has_messages
                        && settings.revision == 0
                        && settings.account.id == gespan_core::accounts::DEFAULT
                    {
                        settings.account = crate::accounts::get(cx)
                            .map(|center| {
                                center.read(cx).selected(
                                    Kind::from_id(&this.summary.provider),
                                    &this.summary.cwd,
                                )
                            })
                            .unwrap_or_default();
                    }
                    this.model = settings.model.clone();
                    let pilot = this.settings.pilot.take();
                    let environment = std::mem::take(&mut this.settings.environment);
                    this.settings = settings;
                    this.attach_account(cx);
                    this.settings.pilot = pilot;
                    this.settings.environment = environment;
                }
                match result {
                    Ok((history, edits)) => {
                        this.remember_session_edits(edits);
                        let pager = this.history_pager();
                        this.transcript.update(cx, |v, cx| {
                            v.install_prepared_history(history, cx);
                            v.set_history_pager(before.ok().flatten(), Some(pager));
                        });
                        this.status = "Ready".into();
                        this.loaded = true;
                        this.finish_pending_reveals(cx);
                        this.sync_review(cx);
                        this.run_history_actions(cx);
                        this.pump_follow_ups(cx);
                    }
                    Err(e) => this.status = e,
                }
                this.pilot_flush_external(cx);
                cx.emit(SessionChanged);
                cx.notify();
            });
        })
        .detach();
    }
    /// The quick composer's files, sent with its prompt.
    pub(crate) fn quick_attach(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if !paths.is_empty() {
            self.add_attachments(paths, cx);
        }
    }
    /// Sends `prompt` with `settings` for the app: an automation, a Flow, a
    /// test. Nobody typed it, so it never carries the browser.
    pub(crate) fn quick_submit(
        &mut self,
        prompt: String,
        settings: Settings,
        cx: &mut Context<Self>,
    ) {
        self.quick_submit_as(prompt, settings, false, cx);
    }
    /// [`Conversation::quick_submit`] for a send the user started themselves:
    /// the quick composer, a card's Run, an Inbox repair.
    pub(crate) fn user_quick_submit(
        &mut self,
        prompt: String,
        settings: Settings,
        cx: &mut Context<Self>,
    ) {
        self.quick_submit_as(prompt, settings, true, cx);
    }
    fn quick_submit_as(
        &mut self,
        prompt: String,
        settings: Settings,
        typed: bool,
        cx: &mut Context<Self>,
    ) {
        if self.editing_last_turn.pending() {
            self.defer_edit_transfer(settings, Some(prompt), cx);
            return;
        }
        if self.needs_history_restore() || self.stopping {
            self.defer_history_action(
                move |this, cx| {
                    if this.preserve_new_composer(cx) {
                        this.install_transfer(settings, None, cx);
                        this.enqueue_restored_prompt(prompt, typed, cx);
                    } else {
                        this.quick_submit_as(prompt, settings, typed, cx);
                    }
                },
                cx,
            );
            return;
        }
        self.loaded = true;
        self.model = settings.model.clone();
        self.settings = settings;
        self.input
            .update(cx, |input, cx| input.set_text(prompt, cx));
        self.send_follow_up(false, typed, cx);
    }
    /// Sends the composer for the app (a transfer, a seeded prompt). The
    /// user's own sends go through [`Conversation::send_typed`].
    pub(crate) fn send(&mut self, cx: &mut Context<Self>) {
        self.send_follow_up(false, false, cx);
    }
    /// The user sent the composer: Enter, the send button, a resent edit.
    pub(crate) fn send_typed(&mut self, cx: &mut Context<Self>) {
        self.send_follow_up(false, true, cx);
    }
    /// A send from a project whose folder is gone first looks for it under its
    /// new name (submitAfterProjectSync), then sends from there. The message
    /// stays in the composer until then, and when the folder cannot be found.
    fn send_follows_moved_project(
        &mut self,
        invert: bool,
        typed: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.locating_project {
            return true;
        }
        let project = self.summary.cwd.clone();
        if self.settings.worktree_cwd.is_some() {
            return false;
        }
        let store = self.store.clone();
        let lookup = project.clone();
        if !(self.folder_is_missing)(&project) {
            if !self.project_remembered {
                self.project_remembered = true;
                cx.background_executor()
                    .spawn(async move {
                        if let Ok(store) = locked(&store) {
                            gespan_core::project_location::follow_moved_projects(&store, &[lookup]);
                        }
                    })
                    .detach();
            }
            return false;
        }
        self.locating_project = true;
        let work = cx.background_executor().spawn(async move {
            let store = locked(&store)?;
            Ok::<_, String>(gespan_core::project_location::follow_moved_projects(
                &store,
                &[lookup],
            ))
        });
        cx.spawn(async move |this, cx| {
            let moved = work.await;
            let _ = this.update(cx, |this, cx| {
                this.locating_project = false;
                match moved.map(|moved| moved.into_iter().next()) {
                    Ok(Some(moved)) => {
                        this.project_moved(&moved, cx);
                        cx.emit(moved);
                        this.send_follow_up(invert, typed, cx);
                    }
                    Ok(None) => {
                        this.status = format!("Project folder not found: {project}");
                        cx.notify();
                    }
                    Err(error) => {
                        this.status = error;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        true
    }
    /// Follows a renamed project folder. Other chats hear of it from the shell,
    /// and the chat that found the move has already applied it.
    pub(crate) fn project_moved(
        &mut self,
        moved: &gespan_core::project_location::Moved,
        cx: &mut Context<Self>,
    ) {
        use gespan_core::files::{is_equal_or_inside, path_key, rebase_path};
        let same = path_key(&self.summary.cwd) == path_key(&moved.from);
        if same {
            self.summary.cwd = moved.to.clone();
        }
        let worktree = self
            .settings
            .worktree_cwd
            .clone()
            .filter(|path| is_equal_or_inside(path, &moved.from));
        if let Some(path) = &worktree {
            self.settings.worktree_cwd = Some(rebase_path(path, &moved.from, &moved.to));
            self.save_settings(cx);
        }
        if same || worktree.is_some() {
            self.sync_tool_paths(cx);
            self.refresh_git(cx);
            cx.notify();
        }
    }
    /// `invert` sends a mid-turn message the opposite way from the follow-up
    /// preference: queued when it steers, steering when it queues.
    /// `typed`: the user sent this themselves, so its turn is user-typed.
    fn send_follow_up(&mut self, invert: bool, typed: bool, cx: &mut Context<Self>) {
        if self.is_remote() && self.remote_send_guard(cx) {
            return;
        }
        if self.no_agent_hint(cx).is_some() {
            return;
        }
        if self.needs_history_restore() {
            self.defer_history_action(move |this, cx| this.send_follow_up(invert, typed, cx), cx);
            return;
        }
        if self.submit_edited(cx) {
            return;
        }
        if self.handle_local_command(cx) {
            return;
        }
        if self.settings.pilot.is_some() {
            if self.attaching || self.input.read(cx).is_composing() {
                return;
            }
            let text = self
                .input
                .update(cx, |input, cx| input.take(cx))
                .unwrap_or_default();
            let attachments = std::mem::take(&mut self.attachments);
            if !text.trim().is_empty() || !attachments.is_empty() {
                cx.emit(pilot::Submitted { text, attachments });
                cx.notify();
            }
            return;
        }
        if self.settings.worktree_removed {
            self.status = "Select a branch or worktree to continue this conversation.".into();
            cx.notify();
            return;
        }
        if !self.loaded || (self.preparing_worktree && !self.busy && !self.stopping) {
            return;
        }
        if self.draft_active(cx) {
            self.save_message_draft(cx);
            return;
        }
        if !self.folder_selected
            && gespan_core::composer::consume_command(&self.input.read(cx).content, "add-to-folder")
                .is_some()
        {
            self.request_folder(cx);
            return;
        }
        if self.attaching
            || (!self.input.read(cx).has_message_text()
                && self.attachments.is_empty()
                && self.composer_card.is_none())
        {
            return;
        }
        if self.input.read(cx).is_composing() {
            return;
        }
        if self.send_follows_moved_project(invert, typed, cx) {
            return;
        }
        let raw = self
            .input
            .update(cx, |i, cx| i.take(cx))
            .unwrap_or_default();
        let raw = gespan_core::composer::consume_command(&raw, "add-to-folder")
            .map(str::to_owned)
            .unwrap_or(raw);
        self.folder_selected = false;
        let prompt = self.consume_mode_command(raw, cx);
        let prompt = self.apply_composer_card(prompt, cx);
        if prompt.trim().is_empty() && self.attachments.is_empty() {
            return;
        }
        self.completion
            .update(cx, |completion, cx| completion.dismiss(cx));
        let mode = if self.settings.orchestrator {
            Some("orchestrator")
        } else if self.settings.plan {
            Some("plan")
        } else {
            None
        };
        if self.settings.pending_provider_switch.is_some() && self.busy {
            // Picking a provider only arms the change. Sending is what stops
            // the outgoing provider and commits the handoff.
            self.stop(cx);
        }
        if self.sends_as_follow_up() {
            self.enqueue_follow_up_inverted(prompt, mode.map(str::to_owned), invert, typed, cx);
            if self.stopping || self.settings.pending_provider_switch.is_some() {
                // A fresh Send while stopping goes first; the older queue
                // follows once it has started.
                if let Some(id) = self
                    .follow_ups
                    .state
                    .messages
                    .last()
                    .map(|message| message.id.clone())
                {
                    self.follow_ups.continuations.push_back(id);
                    if self.follow_ups.requested.is_none() {
                        self.follow_ups.requested = self.follow_ups.continuations.front().cloned();
                    }
                }
            }
            if mode.is_some() {
                self.clear_submitted_mode(cx);
            }
            return;
        }
        self.planning_orchestration = self.settings.orchestrator;
        self.set_orchestration_plan(None);
        self.orchestration_error = None;
        if self.settings.orchestrator {
            self.settings.orchestration_profiles = self.orchestration_profiles(cx);
        }
        self.launch_prompt(prompt, typed, cx);
        self.settings.orchestration_profiles.clear();
        if self.busy && mode.is_some() {
            self.clear_submitted_mode(cx);
        }
    }
    /// A message sent now joins the follow-ups instead of starting a turn.
    fn sends_as_follow_up(&self) -> bool {
        self.stopping
            || self.busy
            || self.settings.pending_provider_switch.is_some()
            || (!self.follow_ups.state.messages.is_empty() && !self.follow_ups.state.paused)
    }
    /// The submit icon for a message that will steer or queue, if it will.
    fn follow_up_action(
        &self,
        alternate: bool,
        cx: &gpui::App,
    ) -> Option<(&'static str, &'static str)> {
        // Stop and provider switches send the message as the next turn.
        if self.settings.pilot.is_some()
            || self.is_remote()
            || self.stopping
            || self.settings.pending_provider_switch.is_some()
            || !self.sends_as_follow_up()
        {
            return None;
        }
        let mode = self.settings.orchestrator || self.settings.plan;
        Some(
            if self.busy && !mode && self.steers_follow_up(alternate, cx) {
                ("Steer", "queue-steer")
            } else {
                ("Queue", "queue-list")
            },
        )
    }
    /// Starts a turn with `prompt`. `typed`: the user sent it themselves;
    /// every other launch (continuations, resumes, the app's and agents'
    /// sends) passes false and never carries the browser.
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn launch_prompt(&mut self, prompt: String, typed: bool, cx: &mut Context<Self>) {
        // While on hold nothing starts: the prompt waits in the queue for Resume.
        if crate::hold::active(cx) {
            let mode = self.submitted_mode();
            self.enqueue_follow_up_inverted(prompt, mode, false, typed, cx);
            cx.emit(SessionChanged);
            cx.notify();
            return;
        }
        if self.stopping {
            let mode = self.submitted_mode();
            self.enqueue_follow_up_inverted(prompt, mode, false, typed, cx);
            if let Some(id) = self
                .follow_ups
                .state
                .messages
                .last()
                .map(|message| message.id.clone())
            {
                self.follow_ups.continuations.push_back(id);
                if self.follow_ups.requested.is_none() {
                    self.follow_ups.requested = self.follow_ups.continuations.front().cloned();
                }
            }
            return;
        }
        if !self.history_ready() {
            self.defer_history_action(move |this, cx| this.launch_prompt(prompt, typed, cx), cx);
            return;
        }
        if self.account_switching {
            return;
        }
        let kind = Kind::from_id(&self.summary.provider);
        if self.settings.account.id != gespan_core::accounts::DEFAULT
            && crate::accounts::get(cx)
                .is_some_and(|center| !center.read(cx).book.exists(kind, &self.settings.account.id))
        {
            self.account_unavailable(cx);
            return;
        }
        self.settings.usage_limit = None;
        self.attach_account(cx);
        // A replay sends the failed turn's own settings, prompt and files again.
        let replaying = self.sign_in.replaying.take();
        if !self.is_remote() && replaying.is_none() {
            self.generate_title(&prompt, cx);
        }
        let model_label = self.model_label();
        self.sync_tool_paths(cx);
        self.transcript
            .update(cx, |v, _| v.identity(&self.summary.provider, &model_label));
        self.begin_turn(cx);
        let generation = self.submission_generation;
        let board_turn = (!self.is_remote()).then(|| (self.store.clone(), self.summary.id));
        let source_provider = self.summary.provider.clone();
        let source_account = self.settings.account.id.clone();
        self.status = if self.settings.pending_provider_switch.is_some() {
            "Preparing handoff…"
        } else {
            "Connecting…"
        }
        .into();
        self.cancel = Arc::new(AtomicBool::new(false));
        self.turn_provider = Some(self.summary.provider.clone());
        let summary = self.summary.clone();
        let store = self.store.clone();
        let cancel = self.cancel.clone();
        // Composer modes reset after Send; the running turn's access policy
        // must outlive that reset and edits to the next draft.
        self.app_read_only = self.settings.plan
            || self.settings.orchestrator
            || self.settings.access == AccessMode::ReadOnly;
        let replay = replaying.is_some();
        let mut settings = replaying.unwrap_or_else(|| self.settings.clone());
        // This launch's own: never what the thread's settings say.
        settings.user_typed = typed;
        if typed {
            self.typed_turns += 1;
        }
        if let Some(model) = self.model_info().filter(|_| !replay) {
            for control in &model.controls {
                settings
                    .model_settings
                    .entry(control.id.clone())
                    .or_insert_with(|| control.current.clone());
            }
        }
        if !replay {
            settings.turn_model = Some(gespan_core::agent::TurnInfo {
                provider: self.summary.provider.clone(),
                model: model_label.to_string(),
                model_id: self
                    .model_info()
                    .map(|model| model.id.clone())
                    .or(self.model.clone()),
                started_at: Some(gespan_core::time::now_ms()),
                ..Default::default()
            });
            if !self.is_remote() && settings.prepared_prompt.is_none() {
                let mut prepared = self.completion.read(cx).prepare_prompt(&prompt);
                if let Some(note) = self.pending_note.take() {
                    prepared = gespan_core::notes::compose_message(&note, &prepared);
                    settings.note_card = Some(gespan_core::notes::card_meta(&note));
                }
                if prepared != prompt {
                    settings.prepared_prompt = Some(prepared);
                }
            }
            settings.roster_block = self.pending_roster(&prompt);
            if self.inbox_ask.is_some() {
                let prepared = settings.prepared_prompt.take();
                settings.prepared_prompt =
                    Some(self.ask_prompt(prepared.unwrap_or_else(|| prompt.clone())))
                        .filter(|prepared| *prepared != prompt);
            }
            settings.disable_claude_hooks = cx
                .try_global::<crate::settings::Preferences>()
                .is_some_and(|p| !p.claude_hooks);
            settings.model = self.model.clone();
            settings.environment.extend(self.app_environment.clone());
            if settings.remote_action.as_ref().is_none_or(|action| {
                (action["type"] == "send"
                    && action["draftBlockId"].is_null()
                    && action["planBlockId"].is_null())
                    || action["type"] == "draft"
            }) {
                settings
                    .attachments
                    .extend(std::mem::take(&mut self.attachments));
            }
            if settings
                .remote_action
                .as_ref()
                .is_some_and(|action| action["planBlockId"].is_string())
            {
                settings.attachments.clear();
            }
        }
        self.preparing_worktree = settings.new_worktree && settings.worktree_cwd.is_none();
        if self.preparing_worktree {
            // This prompt, not one from an earlier attempt that failed.
            self.branch_seed = Some(prompt.clone());
            self.status = "Creating worktree…".into();
        }
        if settings.pilot.is_none()
            && !replay
            && settings
                .remote_action
                .as_ref()
                .is_none_or(|action| action["type"] == "send")
        {
            self.transcript
                .update(cx, |view, cx| view.submit_prompt(&prompt, &settings, cx));
        }
        if settings.orchestrator {
            settings.plan = true;
            self.settings.orchestrator = false;
        }
        if self.settings.handoff.take().is_some() {
            self.save_settings(cx);
        }
        let (controls, control_rx) = std::sync::mpsc::channel();
        self.controls = Some(controls);
        self.approvals.clear();
        self.questions.clear();
        let (tx, rx) = async_channel::bounded(8);
        let mut turn_model_id = settings
            .turn_model
            .as_ref()
            .and_then(|turn| turn.model_id.clone())
            .or_else(|| settings.model.clone());
        let remote_client = self
            .is_remote()
            .then(|| self.remote_state.client.clone())
            .flatten();
        #[cfg(test)]
        turn_capture::record(
            self.summary.id,
            settings.prepared_prompt.as_deref().unwrap_or(&prompt),
            settings.user_typed,
        );
        if !self.is_remote() {
            self.remember_launch(&prompt, &settings);
        }
        let alive = Arc::new(());
        self.turn_alive = Arc::downgrade(&alive);
        cx.background_executor()
            .spawn(async move {
                let _alive = alive;
                if let Some(client) = remote_client {
                    crate::runtime::remote::run_with_client(
                        client, summary, prompt, settings, control_rx, store, cancel, tx,
                    );
                } else {
                    run_turn(summary, prompt, settings, control_rx, store, cancel, tx);
                }
            })
            .detach();
        cx.spawn(async move |this, cx| {
            let mut tracker = crate::board::turns::TurnTracker::default();
            while let Ok(update) = rx.recv().await {
                let finished = update.finished;
                if this
                    .update(cx, |this, cx| {
                        if this.submission_generation != generation {
                            return;
                        }
                        let stopping = this.stopping;
                        if finished {
                            let outcome = if stopping {
                                crate::runtime::outcome::TurnOutcome::Stopped
                            } else {
                                update.outcome.clone().unwrap_or_else(|| {
                                    crate::runtime::outcome::TurnOutcome::Failed(
                                        update.status.clone(),
                                    )
                                })
                            };
                            this.roster_turn_ended(outcome.succeeded());
                            this.record_turn_end(outcome);
                        }
                        // The final update settles accepted rows and storage.
                        // Ignore streaming notifications after the user stops.
                        if stopping && !finished {
                            return;
                        }
                        if let Some((store, session)) = &board_turn {
                            let turn = crate::board::turns::TurnUpdate {
                                finished,
                                stopping,
                                outcome: update.outcome.clone(),
                                has_rows: !update.rows.is_empty(),
                                reply: update.reply.clone(),
                            };
                            tracker.observe(store, *session, generation, turn, cx);
                        }
                        if let Some(change) = update.ticket {
                            cx.emit(TicketChanged(change));
                        }
                        let source_selected = this.summary.provider == source_provider
                            && this.settings.account.id == source_account;
                        if let Some(cwd) = update.worktree_cwd
                            && (this.settings.worktree_cwd.as_ref() != Some(&cwd)
                                || this.settings.new_worktree)
                        {
                            this.preparing_worktree = false;
                            this.settings.worktree_cwd = Some(cwd.clone());
                            this.settings.new_worktree = false;
                            this.save_settings(cx);
                            this.refresh_git(cx);
                            cx.emit(WorktreeCreated(cwd.clone()));
                            this.name_worktree_branch(cwd, cx);
                        }
                        if let Some(commands) = update.commands.filter(|_| source_selected) {
                            this.completion.update(cx, |completion, cx| {
                                completion.set_native_commands(commands, cx)
                            });
                        }
                        let needed_approval = this.needs_approval();
                        let incoming_notification_input = !stopping
                            && (!update.approvals.is_empty() || !update.questions.is_empty());
                        let pilot_queue_changed = this.settings.pilot.is_some()
                            && (update.turn_ready
                                || update.delivered.is_some()
                                || !update.follow_up_delivered.is_empty()
                                || !update.follow_up_errors.is_empty());
                        let applied = this.transcript.update(cx, |v, cx| {
                            let applied = v.patch(update.start, update.rows, cx);
                            if stopping {
                                v.stop_streaming(cx);
                            }
                            applied
                        });
                        this.history_out_of_sync |= !applied;
                        if let Some(id) = update.provider_turn_id {
                            this.transcript
                                .update(cx, |view, _| view.record_provider_turn(id));
                        }
                        if let Some(id) = update.provider_id {
                            if let Some(pending) = this.settings.pending_provider_switch.as_mut()
                                && pending.from == source_provider
                                && pending.account.id == source_account
                            {
                                pending.provider_id = Some(id);
                            } else if source_selected {
                                this.summary.provider_id = Some(id);
                            }
                        }
                        if let Some(handoff) = update.handoff {
                            this.settings.pending_provider_switch = None;
                            this.settings.handoff = handoff;
                            this.save_settings(cx);
                        }
                        if let Some(model) = update.config_model {
                            if let Some(pending) = this.settings.pending_provider_switch.as_mut()
                                && pending.from == source_provider
                                && pending.account.id == source_account
                            {
                                pending.model = Some(model);
                            } else if source_selected {
                                this.model = Some(model.clone());
                                this.settings.model = Some(model);
                            }
                        }
                        if let Some(settings) = update.config_settings {
                            if let Some(pending) = this.settings.pending_provider_switch.as_mut()
                                && pending.from == source_provider
                                && pending.account.id == source_account
                            {
                                pending.model_settings.extend(settings);
                            } else if source_selected {
                                this.settings.model_settings.extend(settings);
                            }
                            this.save_settings(cx);
                        }
                        if let Some(model) = update.model {
                            turn_model_id = Some(model.clone());
                            let name: SharedString = this
                                .catalog
                                .iter()
                                .find(|entry| source_selected && entry.id == model)
                                .map(|entry| {
                                    let name = model_display_name(
                                        Kind::from_id(&source_provider),
                                        &entry.id,
                                        &entry.name,
                                    );
                                    name.strip_prefix("Claude ")
                                        .unwrap_or(&name)
                                        .to_owned()
                                        .into()
                                })
                                .unwrap_or_else(|| {
                                    model_name(Kind::from_id(&source_provider), Some(&model))
                                });
                            if source_selected {
                                this.resolved_model = Some(model);
                            }
                            this.transcript
                                .update(cx, |v, _| v.identity(&source_provider, &name));
                        }
                        if let Some(context) = update.context.filter(|_| source_selected) {
                            this.context = Some(context);
                        }
                        if let Some(metrics) = update.metrics {
                            this.transcript.update(cx, |v, _| v.metrics(metrics));
                        }
                        if let Some(windows) = update.usage_windows.filter(|_| source_selected) {
                            this.live_usage(windows, cx);
                        }
                        if update.turn_ready && !stopping {
                            this.follow_ups.ready = true;
                        }
                        for id in update.follow_up_delivered {
                            if this.settings.pilot.is_some() {
                                this.pilot_message_delivered(id, cx);
                            } else {
                                this.follow_up_delivered(&id, cx);
                            }
                        }
                        for (id, error) in update.follow_up_errors {
                            if this.settings.pilot.is_some() {
                                this.pilot_message_failed(id, error);
                            } else {
                                this.fail_follow_up(&id, error, cx);
                            }
                        }
                        if let Some(id) = update.delivered {
                            if this.settings.pilot.is_some() {
                                this.pilot_message_delivered(id, cx);
                            } else {
                                this.follow_up_delivered(&id, cx);
                            }
                        }
                        if !stopping || finished {
                            this.status = update.status;
                        }
                        if let Some(tasks) = update.background.filter(|_| !stopping) {
                            this.set_background(tasks, cx);
                        }
                        if let Some(point) = update.hold.filter(|_| !stopping) {
                            this.hold_point(point, cx);
                        }
                        if !stopping {
                            this.approvals.extend(update.approvals);
                        }
                        for id in update.approvals_resolved {
                            this.approvals.retain(|approval| approval.id != id);
                        }
                        for id in update.questions_resolved {
                            this.questions.retain(|(card, _)| card.read(cx).id() != id);
                        }
                        for request in update.questions.into_iter().filter(|_| !stopping) {
                            this.add_question(request, cx);
                        }
                        if !finished && !this.approvals.is_empty() {
                            this.status = "Waiting for approval".into();
                        } else if !finished && !this.questions.is_empty() {
                            this.status = "Waiting for your answer".into();
                        }
                        if finished {
                            if this.is_remote() {
                                this.settings.remote_action = None;
                                this.remote_state.refreshing = false;
                            }
                            this.summary.updated_at = gespan_core::time::now_ms();
                            this.busy = false;
                            this.stopping = false;
                            this.clear_background(cx);
                            if this.is_remote() {
                                this.refresh_remote_snapshot(cx);
                            }
                            this.preparing_worktree = false;
                            if !stopping && let Some(limit) = update.usage_limit {
                                this.settings.usage_limit = Some(limit);
                            }
                            this.turn_signed_out(update.signed_out && !stopping);
                            if !this.is_remote() {
                                this.detect_usage_limit(cx);
                            }
                            this.review
                                .update(cx, |review, cx| review.set_busy(false, cx));
                            this.follow_ups.ready = false;
                            if this.follow_ups.resuming {
                                this.follow_ups.resuming = false;
                                if this.last_outcome.as_ref().is_some_and(|o| o.succeeded()) {
                                    this.follow_ups.state.paused = false;
                                    for message in &mut this.follow_ups.state.messages {
                                        message.error = None;
                                    }
                                    this.save_follow_ups(cx);
                                }
                            }
                            if let Some(id) = this.follow_ups.sending.clone() {
                                this.fail_follow_up(
                                    &id,
                                    "The turn ended before this message was accepted".into(),
                                    cx,
                                );
                            }
                            if this.settings.pilot.is_some() {
                                this.pilot_turn_ended();
                            }
                            // A failed turn holds the queue for the user to
                            // look first; a stopped one does not.
                            if this.last_outcome.as_ref().is_some_and(|o| o.failed())
                                && !this.follow_ups.state.messages.is_empty()
                            {
                                this.follow_ups.state.paused = true;
                                this.save_follow_ups(cx);
                            }
                            this.approvals.clear();
                            this.questions.clear();
                            this.controls = None;
                            this.transcript.update(cx, |v, cx| v.streaming(false, cx));
                            if std::mem::take(&mut this.history_out_of_sync) {
                                // The store holds rows this view never got:
                                // show what was saved rather than a broken turn.
                                this.history_unloaded = true;
                                this.reload_history(cx);
                            }
                            let model_id = turn_model_id.clone();
                            this.transcript.update(cx, |view, _| {
                                if let Some(turn) = view.active_turn()
                                    && let Some(info) = view.turns.get_mut(&turn)
                                {
                                    info.model_id = model_id;
                                }
                            });
                            if stopping {
                                this.planning_orchestration = false;
                                this.orchestration_progress = None;
                            } else {
                                this.finish_orchestration_plan(cx);
                            }
                            this.settings.turns = this.transcript.read(cx).window_turns();
                            this.save_settings(cx);
                            this.refresh_git(cx);
                            this.run_history_actions(cx);
                            this.pilot_flush_external(cx);
                            this.hold_turn_finished(cx);
                            cx.emit(SessionChanged);
                        } else if incoming_notification_input
                            || pilot_queue_changed
                            || needed_approval != this.needs_approval()
                        {
                            cx.emit(SessionChanged);
                        }
                        this.pump_follow_ups(cx);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
            // The view closed or a newer turn replaced this one before its
            // final update: close the Board turn the way a stop does.
            if let Some((store, session)) = &board_turn {
                cx.update(|cx| tracker.abandon(store, *session, generation, cx));
            }
        })
        .detach();
        cx.emit(SessionChanged);
        cx.notify();
    }
    fn submitted_mode(&self) -> Option<String> {
        if self.settings.orchestrator {
            Some("orchestrator".into())
        } else if self.settings.plan {
            Some("plan".into())
        } else {
            None
        }
    }
    fn begin_turn(&mut self, cx: &mut Context<Self>) {
        self.held = None;
        self.last_outcome = None;
        self.submission_generation = self.submission_generation.wrapping_add(1);
        if !self.summary.has_messages {
            self.composer_motion.capture(self.composer_anchor.get());
        }
        self.busy = true;
        self.stopping = false;
        self.notification_cancelled = false;
        self.review
            .update(cx, |review, cx| review.set_busy(true, cx));
        self.follow_ups.ready = false;
        self.pilot_turn = self
            .pilot_turn
            .wrapping_add(1)
            .max(gespan_core::time::now_ms() & 0xffff_ffff);
        self.summary.updated_at = gespan_core::time::now_ms();
        self.transcript.update(cx, |v, cx| v.streaming(true, cx));
        self.summary.has_messages = true;
    }
}

impl EventEmitter<SessionChanged> for Conversation {}
impl EventEmitter<WorktreeCreated> for Conversation {}
impl EventEmitter<WorktreeRenamed> for Conversation {}
impl EventEmitter<TicketChanged> for Conversation {}
impl EventEmitter<ChooseFolder> for Conversation {}
impl EventEmitter<OpenSessionChanges> for Conversation {}
impl EventEmitter<Transfer> for Conversation {}
impl EventEmitter<gespan_core::project_location::Moved> for Conversation {}
impl EventEmitter<composer_features::StartOrchestration> for Conversation {}
impl EventEmitter<composer_features::StopOrchestration> for Conversation {}
impl EventEmitter<composer_features::ResumeOrchestration> for Conversation {}

impl Conversation {
    pub(crate) fn install_transfer(
        &mut self,
        settings: Settings,
        prompt: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.editing_last_turn.pending() {
            self.defer_edit_transfer(settings, prompt, cx);
            return;
        }
        if self.needs_history_restore() || self.stopping {
            self.defer_history_action(
                move |this, cx| {
                    // Pilot callers may configure their live context immediately
                    // after installing a transfer. Keep that context at replay.
                    let pilot = this.settings.pilot.take();
                    let environment = std::mem::take(&mut this.settings.environment);
                    let mut settings = settings;
                    if settings.pilot.is_none() {
                        settings.pilot = pilot;
                    }
                    settings.environment.extend(environment);
                    match prompt {
                        Some(prompt) if this.preserve_new_composer(cx) => {
                            this.install_transfer(settings, None, cx);
                            this.enqueue_restored_prompt(prompt, false, cx);
                        }
                        prompt => this.install_transfer(settings, prompt, cx),
                    }
                },
                cx,
            );
            return;
        }
        self.model = settings.model.clone();
        self.settings = settings;
        self.attach_account(cx);
        self.loaded = true;
        self.status = "Ready".into();
        self.refresh_catalog(cx);
        self.refresh_git(cx);
        if let Some(prompt) = prompt {
            self.input.update(cx, |i, cx| i.set_text(prompt, cx));
            self.send(cx);
        } else {
            cx.notify();
        }
    }
    fn close_response_menu(&mut self, cx: &mut Context<Self>) {
        self.response_menu = None;
        self.response_request = None;
        self.transcript.update(cx, |view, cx| {
            view.target_action = None;
            cx.notify();
        });
        cx.notify();
    }
    fn response_request(
        &mut self,
        request: &ResponseRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            ResponseRequest::RemotePlan { id, text, build } => {
                self.remote_plan_request(id, text, *build, cx)
            }
            ResponseRequest::LocalPlan { plan, action } => {
                self.local_plan_request(plan, *action, window, cx)
            }
            ResponseRequest::QuoteSelection { text } => self.pilot_quote(text, window, cx),
            ResponseRequest::EditLastTurn { turn } => self.begin_edit_last_turn(*turn, window, cx),
            ResponseRequest::Draft { send } => self.draft_action(*send, cx),
            ResponseRequest::SaveNote {
                turn,
                text,
                selection,
            } => {
                let turn = *turn;
                let note = gespan_core::response::Note {
                    id: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as u64,
                    title: {
                        let title = self.display_title();
                        if *selection || title.trim().is_empty() || title == "New session" {
                            gespan_core::notes::title(text)
                        } else {
                            title
                        }
                    },
                    body: text.clone(),
                    tags: Vec::new(),
                    source_session: self.summary.id,
                    source_cwd: self.summary.cwd.clone(),
                };
                let store = self.store.clone();
                let work = cx
                    .background_executor()
                    .spawn(async move { locked(&store)?.save_note(&note) });
                cx.spawn(async move |this, cx| {
                    let result = work.await;
                    let _ = this.update(cx, |this, cx| {
                        this.transcript
                            .update(cx, |view, cx| view.note_result(turn, result, cx))
                    });
                })
                .detach();
            }
            ResponseRequest::Fork { turn } => self.fork_from(*turn, cx),
            ResponseRequest::Target { turn, kind, anchor } => {
                if self
                    .response_request
                    .is_some_and(|(at, k, _)| at == *turn && k == *kind)
                {
                    self.close_response_menu(cx);
                    return;
                }
                let turn = *turn;
                let kind = *kind;
                let token = Instant::now();
                let anchor = anchor.clone();
                self.menu = None;
                self.git_picker = None;
                self.response_request = Some((turn, kind, token));
                self.transcript.update(cx, |view, cx| {
                    view.target_action = Some((turn, kind));
                    cx.notify();
                });
                self.open_response_menu(turn, kind, token, anchor, window, cx);
                cx.notify();
            }
        }
    }
    fn finish_response_target(
        &mut self,
        turn: usize,
        kind: gespan_core::response::TransferKind,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        let Ok(target) = serde_json::from_str::<gespan_core::response::Target>(id) else {
            return;
        };
        let from = self
            .transcript
            .read(cx)
            .turns
            .get(&turn)
            .map(|t| t.provider.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.summary.provider)
            .to_owned();
        let transcript = self.transcript.read(cx);
        let (rows, through) = transcript.response_rows(turn);
        let transfer = Transfer {
            kind,
            target,
            from,
            turn: rows,
            at: through.len().saturating_sub(1),
            through,
            source: self.summary.id,
            older: transcript.history_cursor(),
            turns: transcript.turns.clone(),
            cwd: self.summary.cwd.clone(),
            title: self.summary.title.clone(),
            settings: self.settings.clone(),
        };
        self.close_response_menu(cx);
        cx.emit(transfer);
    }
    /// Branch a new session at the message on row `turn`, on this session's
    /// provider and model. Its model picker can then change either.
    fn fork_from(&mut self, turn: usize, cx: &mut Context<Self>) {
        let transcript = self.transcript.read(cx);
        let transfer = Transfer {
            kind: gespan_core::response::TransferKind::Fork,
            target: gespan_core::response::Target {
                provider: self.summary.provider.clone(),
                model: self.settings.model.clone(),
                effort: self.settings.effort.clone(),
                settings: self.settings.model_settings.clone(),
            },
            from: self.summary.provider.clone(),
            turn: Vec::new(),
            through: transcript.history_rows().to_vec(),
            at: turn,
            source: self.summary.id,
            older: transcript.history_cursor(),
            turns: transcript.turns.clone(),
            cwd: self.summary.cwd.clone(),
            title: self.summary.title.clone(),
            settings: self.settings.clone(),
        };
        cx.emit(transfer);
    }
    pub(crate) fn worktree_deleted(
        &mut self,
        summary: Session,
        settings: Settings,
        cx: &mut Context<Self>,
    ) {
        self.summary = summary;
        self.settings = settings;
        self.context = None;
        self.status = "Worktree deleted".into();
        self.refresh_git(cx);
        cx.emit(SessionChanged);
        cx.notify();
    }
    fn execution_cwd(&self) -> &str {
        if self.settings.worktree_removed {
            return &self.summary.cwd;
        }
        self.settings
            .worktree_cwd
            .as_deref()
            .unwrap_or(&self.summary.cwd)
    }
    fn sync_tool_paths(&mut self, cx: &mut Context<Self>) {
        let cwd = self.execution_cwd().to_owned();
        self.transcript.update(cx, |view, cx| {
            if view.file_link_base.as_deref() != Some(cwd.as_str()) {
                view.file_link_base = Some(cwd);
                cx.notify();
            }
        });
    }
    /// The review card follows the checkout and rereads its recorded turn.
    pub(crate) fn sync_review(&mut self, cx: &mut Context<Self>) {
        self.sync_tool_paths(cx);
        if self.settings.pilot.is_some() || self.is_remote() {
            return;
        }
        self.collect_session_edits(cx);
        let cwd = self.execution_cwd().to_owned();
        self.review.update(cx, |review, cx| {
            if review.session().1 == cwd {
                review.refresh(cx);
            } else {
                review.set_cwd(cwd, cx);
            }
        });
    }
    fn refresh_git(&mut self, cx: &mut Context<Self>) {
        self.sync_review(cx);
        let cwd = self.execution_cwd().to_owned();
        let work_cwd = cwd.clone();
        let work = cx
            .background_executor()
            .spawn(async move { crate::git_cache::load(Path::new(&work_cwd)).ok() });
        cx.spawn(async move |this, cx| {
            let git = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.execution_cwd() == cwd {
                    this.branch = git.as_ref().and_then(|s| s.current.clone());
                    this.git = git;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn prepare_worktree(&mut self, cx: &mut Context<Self>) {
        // The queued message this worktree is being made for.
        self.branch_seed = self
            .follow_ups
            .state
            .messages
            .first()
            .map(|message| message.text.clone());
        self.preparing_worktree = true;
        self.status = "Creating worktree…".into();
        let cwd = self.summary.cwd.clone();
        let base = self
            .settings
            .worktree_base
            .clone()
            .unwrap_or_else(|| "HEAD".into());
        let id = self.summary.id;
        let task = self.branch_seed.clone().unwrap_or_default();
        let work = crate::runtime::on_own_thread(move || {
            gespan_core::git::create_task_worktree(Path::new(&cwd), &base, id, &task)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.preparing_worktree = false;
                match result {
                    Ok(path) => {
                        let path = path.to_string_lossy().into_owned();
                        this.settings.worktree_cwd = Some(path.clone());
                        this.settings.new_worktree = false;
                        this.save_settings(cx);
                        this.refresh_git(cx);
                        cx.emit(WorktreeCreated(path.clone()));
                        this.name_worktree_branch(path, cx);
                        if this.follow_ups.state.messages.is_empty() {
                            this.send(cx);
                        } else {
                            this.pump_follow_ups(cx);
                        }
                    }
                    Err(error) => {
                        this.branch_seed = None;
                        this.status = error.clone();
                        if let Some(message) = this.follow_ups.state.messages.first() {
                            let id = message.id.clone();
                            this.fail_follow_up(&id, error, cx);
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }
    fn open_git(&mut self, mode: GitMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.preparing_worktree {
            return;
        }
        if self.git_picker.take().is_some() {
            self.git_events = None;
            window.focus(&self.input.focus_handle(cx), cx);
            cx.notify();
            return;
        }
        self.menu = None;
        let cwd = self.execution_cwd().into();
        let selected = if mode == GitMode::Base {
            self.settings
                .worktree_base
                .clone()
                .or_else(|| self.project_branch())
        } else {
            self.branch.clone()
        };
        let provider = Kind::from_id(&self.summary.provider);
        let picker = cx.new(|cx| GitPicker::new(cwd, mode, selected, provider, cx));
        self.git_events =
            Some(
                cx.subscribe_in(&picker, window, |this, _, event: &GitPicked, window, cx| {
                    match event {
                        GitPicked::Changed => {
                            if this.settings.worktree_removed {
                                this.settings.worktree_removed = false;
                                this.settings.worktree_cwd = None;
                                this.save_settings(cx);
                            }
                            this.refresh_git(cx);
                        }
                        GitPicked::Base(base) => {
                            this.settings.worktree_base = Some(base.clone());
                            this.save_settings(cx);
                        }
                        GitPicked::Worktree(path) => {
                            if !this.use_existing_worktree(path, cx) {
                                return;
                            }
                        }
                        GitPicked::Dismissed => {}
                    }
                    this.git_picker = None;
                    this.git_events = None;
                    window.focus(&this.input.focus_handle(cx), cx);
                    cx.notify();
                }),
            );
        window.focus(&picker.read(cx).focus(cx), cx);
        self.git_picker = Some(picker);
        cx.notify();
    }
    fn use_existing_worktree(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        if self.summary.has_messages && !self.settings.worktree_removed {
            return false;
        }
        self.settings.worktree_removed = false;
        self.settings.worktree_cwd = (gespan_core::files::path_key(path)
            != gespan_core::files::path_key(&self.summary.cwd))
        .then(|| path.to_owned());
        self.settings.new_worktree = false;
        self.save_settings(cx);
        self.refresh_git(cx);
        true
    }
    fn refresh_catalog(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let kind = Kind::from_id(&self.summary.provider);
        self.attach_account(cx);
        self.catalog_epoch += 1;
        let epoch = self.catalog_epoch;
        let account = self.settings.account.clone();
        let work = cx.background_executor().spawn({
            let remote_project = self.is_remote().then(|| self.summary.cwd.clone());
            async move {
                if let Some(project) = remote_project {
                    gespan_core::catalog::remote_models(&project, kind.id())
                } else {
                    catalog::models_for(kind, &account)
                }
            }
        });
        cx.spawn(async move |this, cx| {
            if let Ok(models) = work.await {
                let _ = this.update(cx, |this, cx| {
                    if Kind::from_id(&this.summary.provider) == kind && this.catalog_epoch == epoch
                    {
                        this.catalog = models;
                        if this.is_remote() && this.model.is_none() {
                            this.model = this
                                .catalog
                                .iter()
                                .find(|m| m.default)
                                .or_else(|| this.catalog.first())
                                .map(|m| m.id.clone());
                            this.settings.model = this.model.clone();
                            this.save_settings(cx);
                        }
                        cx.emit(SessionChanged);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
    fn model_info(&self) -> Option<&Model> {
        match self.model.as_deref().or(self.resolved_model.as_deref()) {
            Some(id) => self.catalog.iter().find(|m| m.id == id),
            None => self
                .catalog
                .iter()
                .find(|m| m.default)
                .or_else(|| self.catalog.first()),
        }
    }
    /// A new tab shows the model and access it was created with from its
    /// first frame instead of flipping when the stored settings load.
    pub(crate) fn seed_new_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
        if self.loaded || self.settings.revision != 0 {
            return;
        }
        if settings.model.is_some() {
            self.model = settings.model.clone();
        }
        self.settings = settings;
        cx.notify();
    }
    /// An existing chat's own settings haven't arrived yet.
    pub(super) fn settings_pending(&self) -> bool {
        !self.loaded && self.summary.has_messages
    }
    fn save_settings(&mut self, cx: &mut Context<Self>) {
        // Until an existing chat's settings load, these are placeholders.
        // Saving them would replace what's stored, access included, and the
        // newer revision would make the load discard the real values.
        if self.settings_pending() {
            tracing::warn!(
                session_id = self.summary.id,
                "dropped a settings save before the session loaded"
            );
            return;
        }
        self.settings.revision = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let mut settings = self.settings.clone();
        settings.model = self.model.clone();
        let store = self.store.clone();
        let id = self.summary.id;
        let provider = self.summary.provider.clone();
        let remote = self.is_remote();
        let title = (!self.summary.has_messages).then(|| self.summary.title.clone());
        cx.background_executor()
            .spawn(async move {
                let saved = locked(&store).and_then(|s| {
                    s.configure_agent(id, &provider, &settings)?;
                    if let Some(title) = title
                        && s.agent_settings(id)?
                            .is_some_and(|saved| saved.revision == settings.revision)
                    {
                        s.title(id, &title)?;
                    }
                    Ok(())
                });
                if saved.is_ok() && remote {
                    let _ = crate::runtime::remote::configure_saved(store, id);
                }
            })
            .detach();
    }
    pub(crate) fn menu_choice(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.git_action_choice(id, cx) {
            return;
        }
        // A choice made while settings load must outlive them: the load would
        // otherwise bring back what the user just changed.
        if self.settings_pending() {
            let id = id.to_owned();
            self.defer_history_action(move |this, cx| this.menu_choice(&id, cx), cx);
            return;
        }
        if let Some(choice) = id.strip_prefix("recent-model:") {
            if let Ok((provider, model)) = serde_json::from_str::<(String, Option<String>)>(choice)
                && let Some(kind) = Kind::parse(&provider)
            {
                let picked = ModelPicked(kind, model);
                if self.apply_model_pick(&picked, cx) {
                    remember_model(kind, picked.1, cx);
                }
            }
            return;
        }
        if let Some(id) = id.strip_prefix("usage-account:") {
            if let Some(center) = crate::accounts::get(cx) {
                let kind = Kind::from_id(&self.summary.provider);
                if center.read(cx).book.exists(kind, id) {
                    let profile = center.read(cx).profile(id);
                    self.switch_account(profile, cx);
                }
            }
            return;
        }
        tracing::debug!(session_id = self.summary.id, action = %id, "session setting chosen");
        if let Some(mode) = id.strip_prefix("access:") {
            self.settings.access = AccessMode::from_id(mode);
            remember_access(self.settings.access, cx);
        } else if let Some(effort) = id.strip_prefix("effort:") {
            self.set_effort_choice(effort, cx);
        } else if let Some(tier) = id.strip_prefix("tier:") {
            self.settings.service_tier = (!tier.is_empty()).then(|| tier.to_owned());
            self.settings.model_settings.remove("serviceTier");
            self.remember_control("serviceTier", self.settings.service_tier.clone(), cx);
        } else if let Some(setting) = id.strip_prefix("model-setting:") {
            if let Ok((key, value)) = serde_json::from_str::<(String, String)>(setting) {
                if is_effort_key(&key) {
                    if !self.is_remote() || matches!(key.as_str(), "effort" | "reasoningEffort") {
                        self.set_effort_choice(&value, cx);
                    }
                } else {
                    self.remember_control(&key, Some(value.clone()), cx);
                }
                self.settings.model_settings.insert(key, value);
            }
        } else if let Some(key) = id.strip_prefix("model-toggle:") {
            let current = self
                .settings
                .model_settings
                .get(key)
                .map(String::as_str)
                .or_else(|| {
                    self.model_info()
                        .and_then(|model| model.controls.iter().find(|c| c.id == key))
                        .map(|c| c.current.as_str())
                });
            let value = if current == Some("true") {
                "false"
            } else {
                "true"
            };
            self.settings
                .model_settings
                .insert(key.to_owned(), value.to_owned());
            self.remember_control(key, Some(value.to_owned()), cx);
        } else {
            match id {
                "workspace:current" => {
                    self.settings.worktree_removed = false;
                    self.settings.new_worktree = false;
                    self.settings.worktree_cwd = None;
                    self.refresh_git(cx);
                }
                "workspace:new" => {
                    self.settings.worktree_removed = false;
                    self.settings.new_worktree = true;
                    self.settings.worktree_cwd = None;
                    self.refresh_git(cx);
                }
                "fast" | "fast:on" | "fast:off" => {
                    self.settings.fast = match id {
                        "fast:on" => true,
                        "fast:off" => false,
                        _ => !self.settings.fast,
                    };
                    self.remember_control("fast", Some(self.settings.fast.to_string()), cx);
                }
                "thinking" => {
                    self.settings.thinking = Some(!self.settings.thinking.unwrap_or(false));
                    self.remember_control(
                        "thinking",
                        self.settings.thinking.map(|t| t.to_string()),
                        cx,
                    );
                }
                "plan" | "orchestrator" | "draft" => {
                    self.toggle_mode(id, cx);
                    return;
                }
                _ => return,
            }
        }
        self.save_settings(cx);
        cx.notify();
    }
    fn set_effort_choice(&mut self, effort: &str, cx: &mut Context<Self>) {
        self.settings
            .model_settings
            .retain(|key, _| !is_effort_key(key));
        self.settings.effort = (!effort.is_empty()).then(|| effort.to_owned());
        let provider = self.summary.provider.clone();
        if cx.has_global::<crate::settings::Preferences>() {
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                if effort.is_empty() {
                    prefs.provider_efforts.remove(&provider);
                } else {
                    prefs.provider_efforts.insert(provider, effort.to_owned());
                }
            });
        }
    }
    fn selected_effort(&self) -> Option<&str> {
        self.settings
            .effort
            .as_deref()
            .or_else(|| {
                [
                    "effort",
                    "reasoning",
                    "reasoningEffort",
                    "reasoning_effort",
                    "variant",
                ]
                .into_iter()
                .find_map(|key| self.settings.model_settings.get(key).map(String::as_str))
            })
            .or_else(|| self.model_info().and_then(|m| m.default_effort.as_deref()))
            .or_else(|| {
                self.model_info()
                    .and_then(|m| m.efforts.first().map(String::as_str))
            })
    }
    fn effort_label(&self) -> SharedString {
        effort_name(self.selected_effort().unwrap_or("default")).into()
    }
    fn effort_setting_label(&self) -> &'static str {
        if Kind::from_id(&self.summary.provider) == Kind::Codex {
            "Reasoning"
        } else {
            "Effort"
        }
    }
    fn selected_tier(&self) -> Option<&str> {
        self.settings
            .service_tier
            .as_deref()
            .or_else(|| {
                self.settings
                    .model_settings
                    .get("serviceTier")
                    .map(String::as_str)
            })
            .filter(|value| !value.is_empty() && *value != "default")
    }
    /// Combined ModelPicker trigger; beside mode renders these as separate pills.
    fn trigger_effort_label(&self) -> Option<SharedString> {
        if let Some(model) = self.model_info() {
            if let Some(control) = model.controls.iter().find(|control| {
                !model_control_toggle(control)
                    && matches!(
                        control.id.as_str(),
                        "effort"
                            | "reasoning"
                            | "reasoningEffort"
                            | "reasoning_effort"
                            | "thinking"
                            | "variant"
                    )
            }) {
                let selected = self
                    .settings
                    .model_settings
                    .get(&control.id)
                    .unwrap_or(&control.current);
                return Some(
                    control
                        .choices
                        .iter()
                        .find(|(value, _)| value == selected)
                        .map(|(_, label)| label)
                        .unwrap_or(selected)
                        .clone()
                        .into(),
                );
            }
            return (!model.efforts.is_empty()).then(|| self.effort_label());
        }
        // Keep the saved effort visible while the live catalog is loading.
        self.settings.effort.as_ref().map(|_| self.effort_label())
    }
    fn effort_items(&self) -> Vec<MenuAction> {
        self.model_info().map_or_else(Vec::new, |model| {
            model
                .efforts
                .iter()
                .map(|effort| {
                    MenuAction::new(format!("effort:{effort}"), effort_name(effort))
                        .checked(self.selected_effort() == Some(effort.as_str()))
                })
                .collect()
        })
    }
    /// The pill's label, which drops the catalog names' "Claude " prefix.
    fn model_label(&self) -> SharedString {
        let name = self
            .model_info()
            .map(|m| model_display_name(Kind::from_id(&self.summary.provider), &m.id, &m.name))
            .unwrap_or_else(|| {
                model_name(
                    Kind::from_id(&self.summary.provider),
                    self.model.as_deref().or(self.resolved_model.as_deref()),
                )
            });
        if Kind::from_id(&self.summary.provider) == Kind::Claude {
            name.strip_prefix("Claude ")
                .map_or(name.clone(), |short| short.to_owned().into())
        } else {
            name
        }
    }
    /// A different provider is armed for the next submission. The running
    /// provider retains its controls, account and immutable turn identity.
    pub(super) fn apply_model_pick(
        &mut self,
        picked: &ModelPicked,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.editing_last_turn.pending() || self.status == "Preparing handoff…" {
            return false;
        }
        let changed_model = self.summary.provider != picked.0.id() || self.model != picked.1;
        tracing::debug!(
            session_id = self.summary.id,
            provider = picked.0.id(),
            model = ?picked.1,
            "session model chosen"
        );
        if self.summary.provider != picked.0.id() {
            let reverting = self
                .settings
                .pending_provider_switch
                .as_ref()
                .is_some_and(|pending| pending.from == picked.0.id());
            let restored = reverting
                .then(|| self.settings.pending_provider_switch.clone())
                .flatten();
            let changed = locked(&self.store).and_then(|store| {
                store.change_provider(self.summary.id, picked.0.id())?;
                if let Some(id) = restored
                    .as_ref()
                    .and_then(|pending| pending.provider_id.as_deref())
                {
                    store.provider_id(self.summary.id, id)?;
                }
                Ok(())
            });
            if let Err(error) = changed {
                self.status = error;
                cx.notify();
                return false;
            }
            if let Some(pending) = restored {
                self.settings.account = pending.account;
                self.summary.provider_id = pending.provider_id;
                self.settings.pending_provider_switch = None;
                self.settings.handoff = None;
            } else {
                let has_history = self.busy
                    || self
                        .transcript
                        .read(cx)
                        .source_rows()
                        .iter()
                        .any(|row| row.is_prompt());
                if has_history && self.settings.pending_provider_switch.is_none() {
                    self.settings.pending_provider_switch =
                        Some(gespan_core::agent::ProviderSwitch {
                            from: self.summary.provider.clone(),
                            model_label: self.model_label().to_string(),
                            cwd: self.execution_cwd().to_owned(),
                            model: self.model.clone(),
                            model_settings: self.settings.model_settings.clone(),
                            effort: self.settings.effort.clone(),
                            fast: self.settings.fast,
                            service_tier: self.settings.service_tier.clone(),
                            thinking: self.settings.thinking,
                            skip_outgoing_recap: self.settings.usage_limit.is_some(),
                            account: self.settings.account.clone(),
                            provider_id: self.summary.provider_id.clone(),
                        });
                }
                self.settings.account = crate::accounts::get(cx)
                    .map(|center| center.read(cx).selected(picked.0, &self.summary.cwd))
                    .unwrap_or_default();
                self.summary.provider_id = None;
                // A fresh agent conversation hasn't been told its siblings.
                self.forget_roster_sent();
                if let Some(pending) = &self.settings.pending_provider_switch {
                    self.settings.handoff = Some(gespan_core::agent::Handoff {
                        from: pending.from.clone(),
                        brief: gespan_core::response::handoff(
                            self.transcript.read(cx).source_rows(),
                        ),
                    });
                }
            }
            self.summary.provider = picked.0.id().into();
            self.completion.update(cx, |completion, cx| {
                completion.set_provider(picked.0.id(), cx)
            });
            self.catalog.clear();
            if !self.summary.has_messages {
                self.summary.title = format!("New {} session", picked.0.label());
            }
        }
        self.model = picked.1.clone();
        if let Some(context) = &mut self.context {
            context.window = None;
        }
        let store = self.store.clone();
        let id = self.summary.id;
        let context = self.context;
        cx.background_executor()
            .spawn(async move {
                if let Some(context) = context {
                    let _ = locked(&store).and_then(|s| s.save_context_usage(id, &context));
                }
            })
            .detach();
        self.resolved_model = None;
        self.settings.effort = preferred_effort(&self.summary.provider, cx);
        self.settings.fast = false;
        self.settings.thinking = None;
        self.settings.service_tier = None;
        self.settings.model_settings.clear();
        if changed_model && self.settings.usage_limit.is_some() && !self.busy {
            self.recover_usage_after_model_change(cx);
        }
        self.refresh_catalog(cx);
        self.save_settings(cx);
        // A remote session's choice is the other machine's, not this one's.
        if !self.is_remote() {
            crate::pickers::remember_last_used(picked.0, picked.1.clone(), cx);
        }
        self.welcome_model(cx);
        cx.emit(SessionChanged);
        true
    }
    /// SessionPane: every pick of Opus 5.5 or Astra restarts its scene; any
    /// other pick, or reduced motion, ends one that is playing.
    fn welcome_model(&mut self, cx: &mut Context<Self>) {
        let label = self.model_label();
        let kind = crate::model_welcome::Kind::for_model(
            self.model.as_deref().into_iter().chain([label.as_ref()]),
        )
        .filter(|_| !cx.reduce_motion());
        self.model_welcome = kind.map(|kind| {
            let ends = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(kind.duration()).await;
                let _ = this.update(cx, |this, cx| {
                    this.model_welcome = None;
                    cx.notify();
                });
            });
            (crate::model_welcome::Run::new(kind), ends)
        });
        cx.notify();
    }
    fn model_welcome_layer(&self) -> Option<AnyElement> {
        let (run, _) = self.model_welcome.as_ref()?;
        Some(
            div()
                .debug_selector(|| "model-welcome".into())
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(crate::model_welcome::layer(
                    *run,
                    self.composer_box_anchor.get(),
                ))
                .into_any_element(),
        )
    }
    fn menu_is(&self, kind: ComposerMenu) -> bool {
        self.menu.as_ref().is_some_and(|open| open.kind == kind)
    }
    fn anchor(&self, kind: ComposerMenu) -> &AnchorSlot {
        match kind {
            ComposerMenu::Add => &self.add_anchor,
            ComposerMenu::Model | ComposerMenu::Recent => &self.model_anchor,
            ComposerMenu::Access => &self.access_anchor,
            ComposerMenu::Account => &self.account_anchor,
            ComposerMenu::Workspace => &self.workspace_anchor,
            ComposerMenu::GitActions => &self.git_action_anchor,
            ComposerMenu::Setting(ix) => self
                .pilot_ui
                .setting_anchors
                .get(ix)
                .unwrap_or(&self.model_anchor),
        }
    }
    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }
    fn toggle_menu(&mut self, kind: ComposerMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.remote_plans.build_with = None;
        if matches!(kind, ComposerMenu::Model | ComposerMenu::Recent)
            && self.no_agent_hint(cx).is_some()
        {
            return;
        }
        if kind == ComposerMenu::Model
            && cx
                .try_global::<crate::settings::Preferences>()
                .is_some_and(|p| p.model_controls == "beside")
        {
            self.toggle_pilot_models(window, cx);
            return;
        }
        self.pilot_ui.models = None;
        if self.menu.as_ref().is_some_and(|open| open.kind == kind) {
            self.close_menu(window, cx);
            return;
        }
        // Another menu gives way at once rather than overlapping this one.
        self.menu = None;
        self.completion
            .update(cx, |completion, cx| completion.dismiss(cx));
        self.git_picker = None;
        self.git_events = None;
        let mut events = Vec::new();
        let (label, items, width, style) = self.menu_items(kind, &mut events, window, cx);
        // The recent models open on the current one.
        let current = (kind == ComposerMenu::Recent)
            .then(|| {
                items.iter().find_map(|item| match item {
                    MenuItem::Action(action) if action.checked => Some(action.id.clone()),
                    _ => None,
                })
            })
            .flatten();
        let menu = cx.new(|cx| {
            let menu = Menu::new(label, items, window, cx)
                .width(width)
                .style(style);
            match current {
                Some(id) => menu.select_value(&id),
                None => menu,
            }
        });
        events.push(
            cx.subscribe_in(&menu, window, |this, menu, event: &MenuEvent, _, cx| {
                if let MenuEvent::Picked(id, _) = event {
                    let toggle = menu.read(cx).toggle_state(id);
                    if id.as_ref() == "upload" {
                        this.choose_attachments(cx);
                    } else {
                        this.menu_choice(id, cx);
                    }
                    if let Some(on) = toggle {
                        menu.update(cx, |menu, cx| menu.set_toggle(id, !on, cx));
                        cx.notify();
                        return;
                    }
                }
                this.menu = None;
                cx.notify();
            }),
        );
        self.menu = Some(OpenMenu {
            kind,
            menu,
            _events: events,
        });
        cx.notify();
    }
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn menu_items(
        &self,
        kind: ComposerMenu,
        events: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (&'static str, Vec<MenuItem>, f32, MenuStyle) {
        let provider = Kind::from_id(&self.summary.provider);
        match kind {
            ComposerMenu::Account => {
                let items = crate::accounts::get(cx)
                    .map(|center| {
                        center
                            .read(cx)
                            .book
                            .list(provider)
                            .into_iter()
                            .map(|account| {
                                MenuAction::new(
                                    format!("usage-account:{}", account.id),
                                    account.label,
                                )
                                .checked(account.id == self.settings.account.id)
                                .into()
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ("Switch account", items, 250., MenuStyle::Explorer)
            }
            ComposerMenu::Workspace => {
                let picker = cx.new(|cx| {
                    GitPicker::new(
                        self.summary.cwd.clone().into(),
                        GitMode::Worktree,
                        Some(self.execution_cwd().to_owned()),
                        Kind::from_id(&self.summary.provider),
                        cx,
                    )
                    .existing_worktrees()
                });
                events.push(cx.subscribe_in(
                    &picker,
                    window,
                    |this, _, picked: &GitPicked, window, cx| match picked {
                        GitPicked::Worktree(path) => {
                            if this.use_existing_worktree(path, cx) {
                                this.close_menu(window, cx);
                            }
                        }
                        GitPicked::Dismissed => this.close_menu(window, cx),
                        _ => {}
                    },
                ));
                let focus = picker.read(cx).focus(cx);
                (
                    "Workspace",
                    vec![
                        MenuItem::Header("Workspace".into()),
                        MenuAction::new("workspace:current", "Current checkout")
                            .icon("folder")
                            .checked(
                                !self.settings.new_worktree && self.settings.worktree_cwd.is_none(),
                            )
                            .into(),
                        MenuAction::new("workspace:new", "New worktree")
                            .icon("folder-tree")
                            .checked(self.settings.new_worktree)
                            .into(),
                        MenuItem::Separator,
                        MenuAction::new("workspace:existing", "Existing worktrees")
                            .icon("folder-tree")
                            .flyout(Flyout {
                                view: picker.into(),
                                width: 300.,
                                padding: 0.,
                                height: None,
                                max_height: Some(320.),
                                focus: Some(focus),
                                surface: None,
                            })
                            .into(),
                    ],
                    240.,
                    MenuStyle::Settings,
                )
            }
            // The composer's plus menu with native mode and attachment actions.
            ComposerMenu::Add => {
                let mut items = vec![MenuItem::Header("Add to message".into())];
                items.extend(
                    [
                        MenuAction::new("upload", "Upload file")
                            .icon("file-add")
                            .description("Attach files or images"),
                        MenuAction::new("plan", "Plan mode")
                            .icon("ai-idea")
                            .icon_color(tint(YELLOW_300, 0.8))
                            .description("Review a plan before building"),
                        MenuAction::new("orchestrator", "Orchestrator")
                            .disabled(self.is_remote())
                            .icon("share")
                            .icon_color(tint(FUCHSIA_300, 0.65))
                            .badge("v1")
                            .description("Plan and coordinate agent work"),
                        MenuAction::new("draft", "Draft")
                            .icon("circle-dashed-hi")
                            .description("Save this message without starting the agent")
                            .disabled(
                                self.busy
                                    || self.follow_ups.state.draft.is_some()
                                    || self.inbox_ask.is_some(),
                            ),
                    ]
                    .into_iter()
                    .map(|action| {
                        let checked = match action.id.as_ref() {
                            "plan" => self.settings.plan,
                            "draft" => self.draft_active(cx),
                            "orchestrator" => self.settings.orchestrator,
                            _ => false,
                        };
                        action.checked(checked).into()
                    }),
                );
                ("Add to message", items, 250., MenuStyle::Composer)
            }
            ComposerMenu::GitActions => (
                "Git actions",
                self.git_action_menu_items(cx),
                250.,
                MenuStyle::Composer,
            ),
            // ModelPicker: a "Model" row whose flyout lists the models.
            ComposerMenu::Model => {
                let list = cx.new(|cx| {
                    let hidden = cx
                        .try_global::<crate::settings::Preferences>()
                        .map(|p| p.hidden_for(&self.summary.cwd))
                        .unwrap_or_default();
                    ModelList::new_for(
                        provider,
                        self.model.clone(),
                        &self.summary.cwd,
                        self.settings.account.clone(),
                        cx,
                    )
                    .hide_providers(hidden)
                    .allow_provider_switch(true)
                });
                events.push(cx.subscribe_in(
                    &list,
                    window,
                    |this, _, picked: &ModelPicked, window, cx| {
                        if this.build_plan_with(picked, cx) || this.apply_model_pick(picked, cx) {
                            this.close_menu(window, cx);
                        }
                    },
                ));
                let focus = list.read(cx).search_focus(cx);
                let mut items = if cx
                    .try_global::<crate::settings::Preferences>()
                    .is_none_or(|p| p.model_controls != "beside")
                {
                    self.pilot_model_options()
                } else {
                    Vec::new()
                };
                items.push(
                    MenuAction::new("model", "Model")
                        .value_image(provider.id())
                        .value(self.model_info().map_or_else(
                            || model_name(provider, self.model.as_deref()),
                            |model| model_display_name(provider, &model.id, &model.name),
                        ))
                        .flyout(Flyout {
                            view: list.into(),
                            width: 310.,
                            padding: 0.,
                            height: Some(442.),
                            max_height: None,
                            focus: Some(focus),
                            surface: None,
                        })
                        .into(),
                );
                ("Model and settings", items, 250., MenuStyle::Settings)
            }
            ComposerMenu::Recent => (
                "Recently used models",
                self.recent_model_items(cx),
                250.,
                MenuStyle::Recent,
            ),
            ComposerMenu::Access => {
                let items = self.pilot_access_options();
                ("Access", items, 288., MenuStyle::Access)
            }
            ComposerMenu::Setting(ix) => self.pilot_setting_menu(ix),
        }
    }
    /// The model trigger: the composer's model menu.
    #[cfg(test)]
    pub(crate) fn toggle_model_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.no_agent_hint(cx).is_some() {
            return;
        }
        if self.settings.pilot.is_some() {
            self.toggle_pilot_models(window, cx);
            return;
        }
        self.toggle_menu(ComposerMenu::Model, window, cx);
    }
    /// `App: Switch Model` (Cmd+.): toggles the recent models, as ModelPicker's
    /// hotkey does.
    pub(crate) fn toggle_recent_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.no_agent_hint(cx).is_some() {
            return;
        }
        self.pilot_ui.models = None;
        self.toggle_menu(ComposerMenu::Recent, window, cx);
    }
    /// Right-clicking the model trigger opens the recent models over any menu.
    fn open_recent_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.menu_is(ComposerMenu::Recent) {
            self.toggle_recent_models(window, cx);
        }
    }
    /// recentMenuModels: up to six remembered choices, with the current model
    /// added when it is not among them.
    fn recent_model_items(&self, cx: &gpui::App) -> Vec<MenuItem> {
        let provider = Kind::from_id(&self.summary.provider);
        let current = (provider, self.model.clone());
        let hidden = cx
            .try_global::<crate::settings::Preferences>()
            .map(|p| p.hidden_for(&self.summary.cwd))
            .unwrap_or_default();
        let mut choices: Vec<(Kind, Option<String>)> = cx
            .try_global::<crate::settings::Preferences>()
            .into_iter()
            .flat_map(|p| &p.recent_models)
            .filter_map(|choice| {
                let kind = Kind::parse(&choice.provider)?;
                choice.model.as_ref()?;
                (kind == provider || !hidden.iter().any(|id| id == kind.id()))
                    .then(|| (kind, choice.model.clone()))
            })
            .collect();
        choices.dedup();
        if !choices.contains(&current) {
            choices.push(current.clone());
        }
        choices.truncate(6);
        choices
            .into_iter()
            .map(|(kind, model)| {
                let selected = (kind, model.clone()) == current;
                let name = if selected {
                    self.model_label()
                } else {
                    let name = cached_model_name(kind, model.as_deref());
                    match name.strip_prefix("Claude ") {
                        Some(short) if kind == Kind::Claude => short.to_owned().into(),
                        _ => name,
                    }
                };
                let id = serde_json::to_string(&(kind.id(), &model)).unwrap_or_default();
                MenuAction::new(format!("recent-model:{id}"), name)
                    .image(kind.id())
                    .description(kind.label())
                    .checked(selected)
                    .into()
            })
            .collect()
    }
    /// `Session: Stop` on Escape: cancels a running turn.
    pub(crate) fn stop_if_busy(&mut self, cx: &mut Context<Self>) {
        if self.cancel_edit_last_turn(cx) {
            return;
        }
        if self.busy {
            self.stop(cx);
        }
    }
    pub(crate) fn stop(&mut self, cx: &mut Context<Self>) {
        if !self.busy || self.stopping {
            return;
        }
        self.stopping = true;
        self.busy = false;
        self.follow_ups.resuming = false;
        self.follow_ups.continuations.clear();
        self.notification_cancelled = true;
        self.last_outcome = Some(crate::runtime::outcome::TurnOutcome::Stopped);
        self.cancel.store(true, Ordering::Relaxed);
        // Stop ends this turn only: once it has wound down, the next queued
        // message starts the next turn.
        self.follow_ups.requested = None;
        // A provider switch stops the turn so the queue goes to the new one.
        if self.settings.pilot.is_some() && self.settings.pending_provider_switch.is_none() {
            self.pilot_pause_queue();
        }
        self.follow_ups.ready = false;
        self.clear_background(cx);
        self.approvals.clear();
        self.questions.clear();
        self.controls = None;
        self.status = "Ready".into();
        self.transcript
            .update(cx, |view, cx| view.stop_streaming(cx));
        self.review
            .update(cx, |review, cx| review.set_busy(false, cx));
        cx.emit(SessionChanged);
        cx.notify();
    }
    // The composer in the inset layout: a frosted, rounded box holding the
    // field and its toolbar, with the workspace bar sitting under it.
    fn composer_runner(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<Entity<crate::composer_runner::Runner>> {
        // A Pilot already signs its turns with its own mascot.
        if self.settings.pilot.is_some()
            || cx
                .try_global::<crate::settings::Preferences>()
                .is_some_and(|p| !p.composer_mascot)
        {
            return None;
        }
        if self.busy && self.runner.is_none() {
            let transcript = self.transcript.clone();
            self.runner = Some(cx.new(|cx| crate::composer_runner::Runner::new(transcript, cx)));
        }
        let runner = self.runner.clone()?;
        let name = gespan_core::project_appearance::MASCOTS
            [self.project_appearance.mascot(&self.summary.cwd)];
        let color = self.project_appearance.color(&self.summary.cwd);
        runner.update(cx, |r, cx| r.configure(self.busy, name, color, cx));
        Some(runner)
    }
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn composer(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let radius = 12.;
        let command = if self.follow_ups.draft_selected {
            Some(input::Command::Draft)
        } else if self.settings.orchestrator {
            Some(input::Command::Orchestrator)
        } else if self.settings.plan {
            Some(input::Command::Plan)
        } else {
            None
        };
        self.input
            .update(cx, |input, cx| input.selected_command(command, cx));
        let runner = self.composer_runner(cx);
        let beside = cx
            .try_global::<crate::settings::Preferences>()
            .is_some_and(|p| p.model_controls == "beside");
        let trigger_effort = (!beside).then(|| self.trigger_effort_label()).flatten();
        let controls = if beside {
            self.model_controls(cx)
        } else {
            Vec::new()
        };
        self.dictation_context(cx);
        let input = self.input.read(cx);
        let has_value = input.has_message_text() || !self.attachments.is_empty();
        self.completion.update(cx, |completion, cx| {
            completion.set_cwd(
                self.settings
                    .worktree_cwd
                    .as_deref()
                    .unwrap_or(&self.summary.cwd),
                cx,
            )
        });
        let kind = Kind::from_id(&self.summary.provider);
        let no_agent = self.no_agent_hint(cx);
        let menu: Vec<_> = self
            .menu
            .as_ref()
            .map(|open| {
                menu_popover(&open.menu, Anchor::Slot(self.anchor(open.kind).clone()), cx)
                    .side(Side::Top)
                    .when(open.kind == ComposerMenu::Account, |p| {
                        p.width(250.).max_height(260.)
                    })
            })
            .into_iter()
            .collect();
        div()
            .relative()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(self.composer_anchor.probe())
            .children(menu)
            .children(self.browser_menu(cx))
            .children(self.model_list_popover(cx))
            .children(self.orchestration_card(cx))
            .children(if self.is_remote() { None } else { self.usage_notice(false, cx) })
            .children(self.hold_notice(cx))
            .children(self.link_notice_line())
            .child(self.background_shelf(window, cx))
            .child(self.message_queue(window, cx))
            .children(if self.is_remote() { None } else { self.sign_in_card(cx).or_else(|| self.auth_notice(cx)) })
            .when(self.settings.worktree_removed,|d|d.child(div().mb_2().p_3().rounded_lg().border_1().border_color(content(0.1)).flex().items_center().gap_3().text_size(px(12.)).child(div().flex_1().child("Worktree deleted. Select a branch or worktree to continue this conversation.")).child(tool_pill("reattach-worktree","Select worktree").child("Select worktree").on_click(cx.listener(|this,_,window,cx|this.open_git(GitMode::Worktree,window,cx))))))
            .when_some(self.settings.handoff.clone(), |d, handoff| {
                let brief = gespan_core::response::strip_goal_sections(&handoff.brief);
                d.child(
                    div()
                        .mb(px(6.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(content(0.05))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(content(0.7))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(icon("response-handoff", 14.))
                                .child(div().min_w_0().flex_1().child(format!(
                                    "Handoff from {} · Add your next instruction below",
                                    Kind::from_id(&handoff.from).label()
                                )))
                                .child(
                                    tool_pill("dismiss-handoff", "Dismiss handoff")
                                        .child(icon("close", 12.))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.settings.handoff = None;
                                            this.save_settings(cx);
                                            cx.notify();
                                        })),
                                ),
                        )
                        // The recap the next send carries to the incoming agent.
                        .when(!brief.trim().is_empty(), |d| {
                            d.child(
                                div()
                                    .id("handoff-recap")
                                    .debug_selector(|| "handoff-recap".into())
                                    .max_h(px(96.))
                                    .overflow_y_scroll()
                                    .pl(px(22.))
                                    .text_color(content(0.55))
                                    .child(brief),
                            )
                        }),
                )
            })
            .when_some(self.git_picker.clone(), |d, picker| {
                let anchor = if picker.read(cx).mode() == GitMode::Worktree {
                    self.workspace_anchor.clone()
                } else {
                    self.branch_anchor.clone()
                };
                let weak = cx.entity().downgrade();
                d.child(
                    popover("composer-git-picker", Anchor::Slot(anchor))
                        .side(Side::Top)
                        .width(300.)
                        .height(320.)
                        .on_dismiss(move |window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.git_picker = None;
                                this.git_events = None;
                                window.focus(&this.input.focus_handle(cx), cx);
                                cx.notify();
                            });
                        })
                        .child(picker),
                )
            })
            .child(self.approval_shelf(window, cx))
            .child(
                self.dictation_keys(div().id("composer-box"), cx)
                    .debug_selector(|| "composer-box".into())
                    .capture_action(cx.listener(|this, _: &input::Paste, _, cx| {
                        if this.paste_attachments(cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .relative()
                    .child(self.composer_box_anchor.probe())
                    .rounded(px(radius))
                    .border_1()
                    .border_color(composer_border(self.input.focus_handle(cx).is_focused(window)))
                    .shadow(composer_shadow())
                    .when(self.file_drag, |d| d.border_color(accent_color().opacity(0.6)))
                    .flex()
                    .flex_col()
                    .on_mouse_down(
                        MouseButton::Left,
                        // Keep a focus-tracking ancestor from taking focus back.
                        cx.listener(|this, _, window, cx| {
                            window.focus(&this.input.focus_handle(cx), cx);
                            window.prevent_default();
                        }),
                    )
                    .child(self.completion.read(cx).composer_probe())
                    .child(self.btw_home.0.probe())
                    .child(composer_surface(radius))
                    .children(self.composer_card_view(cx))
                    .children(self.attachment_chips(cx))
                    .children(dictation::bar(&self.dictation, &self.input, cx))
                    .child(
                        div()
                            .px_3()
                            .pt(px(10.))
                            .pb(px(14.))
                            .child(self.completion.clone()),
                    )
                    .child(
                        div()
                            .debug_selector(|| "composer-toolbar".into())
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .pb(px(10.))
                            .child(
                                tool_pill("composer-add", "Add files or choose a mode")
                                    .aria_expanded(self.menu_is(ComposerMenu::Add))
                                    .when(self.menu_is(ComposerMenu::Add), |d| d.bg(content(0.2)))
                                    .child(self.add_anchor.probe())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_menu(ComposerMenu::Add, window, cx)
                                    }))
                                    .w(px(26.))
                                    .justify_center()
                                    .text_color(content(0.5))
                                    .child(
                                        icon("plus", 14.)
                                            .text_color(content(0.5))
                                            .group_hover("composer-add", |s| {
                                                s.text_color(content(1.))
                                            }),
                                    ),
                            )
                            .child(dictation::mic_button(
                                &self.dictation,
                                &self.input,
                                dictation::MicStyle::Pill,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        tool_pill("composer-model", "Model")
                                            .debug_selector(|| "composer-model".into())
                                            .when_some(no_agent, |d, hint| {
                                                d.aria_description(hint)
                                                    .opacity(0.5)
                                                    .tooltip(move |_, cx| {
                                                        cx.new(|_| HintTooltip(hint)).into()
                                                    })
                                            })
                                            .min_w_0()
                                            .max_w(px(220.))
                                            .flex_shrink(1.)
                                            .aria_label(format!(
                                                "{}, {}{}",
                                                kind.label(),
                                                self.model_label(),
                                                trigger_effort
                                                    .as_ref()
                                                    .map(|effort| format!(", effort {effort}"))
                                                    .unwrap_or_default()
                                            ))
                                            .child(self.model_anchor.probe())
                                            .aria_expanded(self.menu_is(ComposerMenu::Model) || self.menu_is(ComposerMenu::Recent) || self.pilot_ui.models.is_some())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                // Disabled: it leads to where a CLI is set up.
                                                if this.no_agent_hint(cx).is_some() {
                                                    this.open_agent_settings(window, cx);
                                                } else {
                                                    this.toggle_menu(ComposerMenu::Model, window, cx)
                                                }
                                            }))
                                            .on_mouse_down(
                                                MouseButton::Right,
                                                cx.listener(|this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.open_recent_models(window, cx)
                                                }),
                                            )
                                            .child(provider_icon(&self.summary.provider, 16.))
                                            .child(pill_label(self.model_label()))
                                            .when_some(trigger_effort, |d, effort| {
                                                d.child(
                                                    div()
                                                        .debug_selector(|| "composer-model-effort".into())
                                                        .flex_shrink_0()
                                                        .text_size(px(11.))
                                                        .text_color(content(0.5))
                                                        .child(effort),
                                                )
                                            })
                                            .child(icon("chevron-down", 12.)),
                                    )
                                    .children(controls)
                                    .child(
                                        tool_pill("composer-access", "Access")
                                            .aria_label(format!(
                                                "Access, {}",
                                                self.settings.access.label()
                                            ))
                                            .aria_expanded(self.menu_is(ComposerMenu::Access))
                                            .child(self.access_anchor.probe())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.toggle_menu(ComposerMenu::Access, window, cx)
                                            }))
                                            .child(
                                                icon(
                                                    match self.settings.access {
                                                        AccessMode::FullAccess => "shield-alert",
                                                        AccessMode::AutoAcceptEdits => {
                                                            "pencil-edit"
                                                        }
                                                        AccessMode::Auto => "sparkles",
                                                        _ => "square-lock",
                                                    },
                                                    14.,
                                                )
                                                .text_color(
                                                    if self.settings.access
                                                        == AccessMode::FullAccess
                                                    {
                                                        tint(AMBER_400, 0.9)
                                                    } else {
                                                        content(1.)
                                                    },
                                                ),
                                            )
                                            .child(pill_label(self.settings.access.label()))
                                            .child(icon("chevron-down", 12.)),
                                    )
                                    .children(self.browser_pill(cx)),
                            )
                            .child(self.action(has_value, window, cx)),
                    )
                    .children(self.attachment_drop_overlay(12.)),
            )
            .children(runner.map(|runner| {
                runner.cached(crate::composer_runner::Runner::placement())
            }))
            .children(self.remote_notice(cx))
            .child(self.workspace_bar(cx))
            .into_any_element()
    }
    /// The branch beside the workspace: for a new worktree, the one it is cut from.
    pub(crate) fn workspace_branch(&self) -> Option<String> {
        if !self.summary.has_messages && self.settings.new_worktree {
            self.settings
                .worktree_base
                .clone()
                .or_else(|| self.project_branch())
        } else {
            self.branch.clone()
        }
    }
    /// The project checkout's branch. Without a chosen base, a new worktree is
    /// cut from the project's HEAD, never from a worktree the chat was showing.
    fn project_branch(&self) -> Option<String> {
        crate::git_cache::get(&self.summary.cwd).and_then(|git| git.current)
    }
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn workspace_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let draft = !self.summary.has_messages;
        let linked =
            self.git.as_ref().is_some_and(|s| s.linked) || self.settings.worktree_cwd.is_some();
        let new = draft && self.settings.new_worktree;
        let label = if new {
            "New worktree"
        } else if linked {
            "Worktree"
        } else {
            "Current checkout"
        };
        let enabled = !self.busy && !self.preparing_worktree && self.git.is_some();
        // Still reading git is not unavailable: don't dim, then brighten.
        let dimmed = !enabled && (self.loaded || self.busy || self.preparing_worktree);
        let workspace = if draft {
            bar_trigger(
                "composer-workspace",
                if new || linked {
                    "folder-tree"
                } else {
                    "folder"
                },
                label.into(),
            )
            .aria_label(format!("Workspace {label}"))
            .aria_expanded(self.menu_is(ComposerMenu::Workspace))
            .child(self.workspace_anchor.probe())
            .when(dimmed, |d| d.opacity(0.4))
            .on_click(cx.listener(move |this, _, window, cx| {
                if enabled {
                    this.refresh_git(cx);
                    this.toggle_menu(ComposerMenu::Workspace, window, cx);
                }
            }))
            .into_any_element()
        } else {
            // WorkspaceIdentity: a started conversation owns this working copy.
            div()
                .id("composer-workspace")
                .role(Role::Group)
                .aria_label(format!("Workspace {label}"))
                .flex_shrink_0()
                .h(px(24.))
                .ml(px(-6.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(content(0.55 * 0.4))
                .child(
                    icon(if linked { "folder-tree" } else { "folder" }, 14.)
                        .text_color(content(0.55 * 0.4)),
                )
                .child(label)
                .into_any_element()
        };
        let branch = self.workspace_branch();
        let ratio = self.context.and_then(|usage| usage.ratio());
        let show_context = ratio.is_some() || draft;
        let headline = ratio
            .map(|r| format!("{:.0}% context used", r * 100.))
            .unwrap_or_else(|| "No context used yet".into());
        let detail = self
            .context
            .filter(|usage| usage.has_tokens())
            .map(|usage| {
                format!(
                    "{} / {} tokens",
                    gespan_core::context::format_tokens(usage.used),
                    gespan_core::context::format_tokens(usage.window.unwrap_or(0))
                )
            });
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .pt(px(6.))
            .px(px(15.))
            .child(workspace)
            .when_some(branch, |d, branch| {
                let detached = !new && self.git.as_ref().is_some_and(|s| s.detached);
                let label = if detached {
                    format!("detached {branch}")
                } else {
                    branch
                };
                d.child(
                    bar_trigger("composer-branch", "git-branch", label.clone().into())
                        .aria_label(format!(
                            "{} {label}",
                            if new { "Worktree base" } else { "Branch" }
                        ))
                        .aria_description(self.execution_cwd().to_owned())
                        .max_w(px(256.))
                        .child(self.branch_anchor.probe())
                        .when(dimmed, |d| d.opacity(0.4))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if enabled {
                                this.open_git(
                                    if new { GitMode::Base } else { GitMode::Branch },
                                    window,
                                    cx,
                                );
                            }
                        })),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(self.editing_last_turn.pending(), |d| {
                        d.child(
                            div()
                                .id("cancel-edit-last-turn")
                                .role(Role::Button)
                                .aria_label("Cancel editing")
                                .text_size(px(11.))
                                .text_color(content(0.6))
                                .child("Cancel edit")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_edit_last_turn(cx);
                                })),
                        )
                    })
                    .when(
                        self.status != "Ready"
                            && !self.busy
                            && !self.loading
                            && self.settings.usage_limit.is_none(),
                        |d| {
                            d.child(
                                div()
                                    .id("provider-status")
                                    .debug_selector(|| "provider-status".into())
                                    .role(Role::Status)
                                    .aria_label(self.status.clone())
                                    .max_w(px(220.))
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(content(0.45))
                                    .child(self.status.clone()),
                            )
                        },
                    )
                    .children(self.watch_chip(cx))
                    .children(self.continue_chip(cx))
                    .when(show_context, |d| {
                        d.child(
                            div()
                                .id("context-meter")
                                .role(Role::Image)
                                .aria_label(format!(
                                    "{headline}{}",
                                    detail
                                        .as_ref()
                                        .map(|s| format!(", {s}"))
                                        .unwrap_or_default()
                                ))
                                .child(self.context_anchor.probe())
                                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                    this.context_hovered = *hovered;
                                    cx.notify();
                                }))
                                .child(crate::context_meter::ring(ratio.unwrap_or(0.)))
                                .when(self.context_hovered, |d| {
                                    d.child(
                                        popover(
                                            "context-tooltip",
                                            Anchor::Slot(self.context_anchor.clone()),
                                        )
                                        .side(Side::Top)
                                        .align(Align::End)
                                        .max_width(240.)
                                        .padding(10.)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .text_size(px(12.))
                                                .line_height(px(16.))
                                                .text_color(content(1.))
                                                .child(headline)
                                                .when_some(detail, |d, detail| {
                                                    d.child(
                                                        div()
                                                            .text_size(px(11.))
                                                            .text_color(content(0.5))
                                                            .child(detail),
                                                    )
                                                }),
                                        ),
                                    )
                                }),
                        )
                    }),
            )
    }

    /// Detection ran and found no provider CLI: the model picker and send are
    /// disabled with this hint. Remote sessions run on another machine.
    pub(crate) fn no_agent_hint(&self, cx: &gpui::App) -> Option<&'static str> {
        (!self.is_remote() && crate::installed_providers::none_detected(cx))
            .then_some(crate::installed_providers::NO_AGENT_HINT)
    }
    /// A changed control becomes the last used one for new local sessions.
    fn remember_control(&self, key: &str, value: Option<String>, cx: &mut gpui::App) {
        if !self.is_remote() && cx.has_global::<crate::settings::Preferences>() {
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                prefs.remember_control(key, value)
            });
        }
    }
    /// Settings at Agent CLIs, from the composer so the workspace handles it.
    fn open_agent_settings(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.input.focus_handle(cx), cx);
        window.dispatch_action(Box::new(OpenAgentSettings), cx);
    }
    /// Whether the send button sends (or stops a running turn).
    fn send_allowed(&self, has_value: bool, cx: &gpui::App) -> bool {
        let busy = self.responding() && !has_value;
        let draft = self.draft_active(cx);
        !self.attaching
            && (!self.preparing_worktree || self.busy || self.stopping)
            && (busy || (has_value && self.loaded && self.no_agent_hint(cx).is_none()))
            && (busy || !draft || (!self.busy && self.follow_ups.state.draft.is_none()))
    }
    #[cfg(test)]
    pub(crate) fn choose_setting_for_test(&mut self, id: &str, cx: &mut Context<Self>) {
        self.menu_choice(id, cx);
    }
    // ComposerAction: a solid submit, dimmed while empty; Stop while busy.
    fn action(&self, has_value: bool, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.responding() && !has_value;
        let draft = self.draft_active(cx);
        let modifiers = window.modifiers();
        let alternate = if cfg!(target_os = "macos") {
            modifiers.platform
        } else {
            modifiers.control
        };
        let follow_up = (has_value && !draft)
            .then(|| self.follow_up_action(alternate, cx))
            .flatten();
        let enabled = self.send_allowed(has_value, cx);
        let no_agent = (!busy).then(|| self.no_agent_hint(cx)).flatten();
        // Something to send grows the button into a pill naming the action;
        // empty or stopping, it rests as a square.
        let face = crate::send_morph::Face {
            label: if busy {
                "Stop"
            } else if draft {
                "Save draft"
            } else {
                follow_up.map_or("Send", |(label, _)| label)
            },
            glyph: follow_up.map_or("send", |(_, glyph)| glyph),
            stop: busy,
            expanded: !busy && has_value,
        };
        let frame = self.send_morph.borrow_mut().frame(
            face,
            crate::send_morph::expanded_width(face.label, window),
            !cx.reduce_motion(),
        );
        if frame.moving {
            window.request_animation_frame();
        }
        crate::send_morph::button("send-or-stop", face, &frame, enabled)
            .when_some(no_agent, |d, hint| {
                d.aria_description(hint)
                    .tooltip(move |_, cx| cx.new(|_| HintTooltip(hint)).into())
            })
            // Holding ⌘ (Ctrl elsewhere) flips Queue and Steer; redraw so the
            // label rolls to it while the key is down.
            .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                if !enabled {
                    return;
                }
                if busy {
                    this.stop(cx);
                } else {
                    let modifiers = event.modifiers();
                    let alternate = if cfg!(target_os = "macos") {
                        modifiers.platform
                    } else {
                        modifiers.control
                    };
                    this.send_follow_up(alternate, true, cx);
                }
            }))
    }
    // An empty session: the composer centred under its question, or resting
    // where it will dock once a neighbouring pane squeezes it narrower than
    // the column. A narrow window alone keeps it centred.
    fn empty(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let games = cx
            .try_global::<crate::settings::Preferences>()
            .is_none_or(|p| p.empty_session_games)
            && cx
                .try_global::<crate::settings::Preferences>()
                .is_none_or(|p| p.chat_background.is_none());
        let arcade = if games {
            let (arcade, _) = self.arcade.get_or_insert_with(|| {
                let arcade = cx.new(crate::arcade::Arcade::new);
                let changes = cx
                    .subscribe(&arcade, |_, _, _: &crate::arcade::PlayingChanged, cx| {
                        cx.notify()
                    });
                (arcade, changes)
            });
            Some(arcade.clone())
        } else {
            None
        };
        // A game in play covers the composer instead of sitting beneath it.
        let playing = arcade.as_ref().is_some_and(|a| a.read(cx).playing());
        let this = cx.entity().downgrade();
        let narrow = self.narrow;
        let docked = narrow && self.beside_pane;
        // The playing arcade's fill is translucent on macOS, so anything drawn
        // beneath it would show through; leave the question and composer out.
        let column = (!playing).then(|| {
            div()
                .w_full()
                .max_w(px(COMPOSER_COLUMN))
                .flex()
                .flex_col()
                .px(px(10.))
                .pt(px(24.))
                .pb(px(6.))
                .child(div().flex_grow(1.).flex_basis(px(0.)))
                .when(!docked, |d| {
                    d.child(
                        div()
                            .id("empty-session-title")
                            .debug_selector(|| "empty-session-title".into())
                            .role(Role::Heading)
                            .flex_shrink_0()
                            .mb_4()
                            .px(px(10.))
                            .text_size(px(18.))
                            .line_height(px(28.))
                            .text_color(content(1.))
                            .truncate()
                            .child(format!(
                                "What should we work on in {}?",
                                self.project_appearance.label(&self.summary.cwd)
                            )),
                    )
                })
                .child(self.composer(window, cx))
                .when(!docked, |d| {
                    d.child(div().flex_grow(1.).flex_shrink(1.).flex_basis(px(18.)))
                })
        });
        self.attachment_drop_target("empty-session", cx)
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .when(!playing, |d| d.children(arcade.clone()))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let now = bounds.size.width < px(COMPOSER_COLUMN);
                        if now != narrow {
                            cx.defer(move |cx| {
                                let _ = this.update(cx, |this, cx| {
                                    this.narrow = now;
                                    cx.notify();
                                });
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(column)
            .when(playing, |d| d.children(arcade))
            .into_any()
    }
}

/// The access mode the last composer pick left as the default for new chats.
pub(crate) fn default_access(cx: &gpui::App) -> AccessMode {
    cx.try_global::<crate::settings::Preferences>()
        .and_then(|prefs| prefs.default_access.as_deref())
        .map(AccessMode::from_id)
        .unwrap_or_default()
}
pub(crate) fn remember_access(mode: AccessMode, cx: &mut gpui::App) {
    if cx.has_global::<crate::settings::Preferences>() {
        cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
            prefs.default_access = Some(mode.id().into());
        });
    }
}
fn is_effort_key(key: &str) -> bool {
    matches!(
        key,
        "effort" | "reasoning" | "reasoningEffort" | "reasoning_effort"
    )
}
pub(crate) fn preferred_effort(provider: &str, cx: &gpui::App) -> Option<String> {
    cx.try_global::<crate::settings::Preferences>()
        .and_then(|prefs| prefs.provider_efforts.get(provider).cloned())
}
pub(crate) fn effort_name(value: &str) -> String {
    match value {
        "default" => "Default",
        "none" => "None",
        "minimal" => "Minimal",
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        "xhigh" => "Extra High",
        "max" => "Max",
        "ultra" => "Ultra",
        "ultracode" => "Ultracode",
        "ultrathink" => "Ultrathink",
        other => other,
    }
    .into()
}

fn model_control_toggle(control: &catalog::ModelControl) -> bool {
    control.choices.len() == 2
        && control.choices.iter().any(|(value, _)| value == "true")
        && control.choices.iter().any(|(value, _)| value == "false")
}

#[cfg(test)]
mod composer_motion_tests {
    use super::*;
    use gespan_core::store::Store;
    use gpui::{
        Bounds, EntityInputHandler, TestAppContext, WindowBounds, WindowOptions, point, size,
    };
    use std::{sync::Mutex, time::Duration};

    fn window(cx: &mut TestAppContext, width: f32) -> gpui::WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("codex", "/work/gespan").unwrap();
        let store = Arc::new(Mutex::new(store));
        let window = cx.update(|cx| {
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        point(px(0.), px(0.)),
                        size(px(width), px(700.)),
                    ))),
                    ..Default::default()
                },
                |_, cx| cx.new(|cx| Conversation::new(summary, store, cx)),
            )
            .unwrap()
        });
        window
            .update(cx, |c, w, cx| {
                c.loaded = true;
                c.status = "Ready".into();
                w.focus(&c.input.focus_handle(cx), cx);
                c.input.update(cx, |i, cx| {
                    i.replace_text_in_range(None, "First message", w, cx)
                });
                cx.notify();
            })
            .unwrap();
        cx.refresh().unwrap();
        cx.run_until_parked();
        window
    }
    fn begin(
        window: gpui::WindowHandle<Conversation>,
        cx: &mut TestAppContext,
    ) -> Bounds<gpui::Pixels> {
        let from = window
            .update(cx, |c, _, cx| {
                let from = c.composer_anchor.get().unwrap();
                // Use the first-send presentation path without a provider request.
                c.input.update(cx, |i, cx| {
                    i.take(cx);
                });
                c.begin_turn(cx);
                cx.notify();
                from
            })
            .unwrap();
        cx.refresh().unwrap();
        cx.run_until_parked();
        from
    }
    #[gpui::test]
    fn composer_uses_react_surface_and_equal_text_padding_with_attachments(
        cx: &mut TestAppContext,
    ) {
        let preferences = crate::settings::Preferences::default();
        crate::theme::configure(&preferences, false);
        cx.update(|cx| {
            cx.set_global(preferences);
            cx.set_reduce_motion(true);
        });
        for width in [480., 1000.] {
            let window = window(cx, width);
            let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
            for docked in [false, true] {
                for attached in [false, true] {
                    window
                        .update(visual, |c, _, cx| {
                            c.summary.has_messages = docked;
                            c.attachments = if attached {
                                vec![std::path::PathBuf::from("/work/notes.txt")]
                            } else {
                                Vec::new()
                            };
                            c.input.update(cx, |input, cx| {
                                input.set_text(
                                    "First typed line\nSecond typed line\nThird typed line".into(),
                                    cx,
                                );
                            });
                            cx.notify();
                        })
                        .unwrap();
                    visual.run_until_parked();
                    visual.refresh().unwrap();
                    let composer = visual.debug_bounds("composer-box").unwrap();
                    let field = visual.debug_bounds("composer-text-field").unwrap();
                    let toolbar = visual.debug_bounds("composer-toolbar").unwrap();
                    let top = if attached {
                        visual
                            .debug_bounds("composer-attachments")
                            .unwrap()
                            .bottom()
                    } else {
                        composer.top() + px(1.)
                    };
                    assert_eq!(field.top() - top, px(10.));
                    assert_eq!(toolbar.top() - field.bottom(), px(14.));
                    assert_eq!(field.size.height, px(66.));
                    window
                        .update(visual, |_, window, _| {
                            let scale = window.scale_factor();
                            let surface = window
                                .painted_quads()
                                .into_iter()
                                .find(|quad| {
                                    (quad.corner_radii.top_left.0 / scale - 11.).abs() < 0.1
                                        && quad.background.as_solid() == Some(content(0.03))
                                        && (quad.bounds.size.width.0 / scale
                                            - f32::from(composer.size.width))
                                        .abs()
                                            <= 2.
                                })
                                .expect("the composer paints React's content-3% surface");
                            #[cfg(any(target_os = "macos", target_os = "windows"))]
                            assert_eq!(
                                surface.border_color,
                                gpui::backdrop_blur_marker(24. * scale)
                            );
                            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
                            let _ = surface;
                            assert!(window.painted_quads().iter().any(|quad| {
                                quad.border_color == content(0.2)
                                    && (quad.bounds.size.width.0 / scale
                                        - f32::from(composer.size.width))
                                    .abs()
                                        < 0.1
                            }));
                        })
                        .unwrap();
                }
            }
        }
    }

    #[gpui::test]
    fn first_submit_moves_the_painted_composer_down_without_resizing_chat(cx: &mut TestAppContext) {
        let window = window(cx, 1000.);
        let from = begin(window, cx);
        let (initial, transcript) = window
            .update(cx, |c, _, cx| {
                (
                    c.composer_anchor.get().unwrap(),
                    c.transcript.read(cx).list.viewport_bounds(),
                )
            })
            .unwrap();
        assert!(
            (initial.top() - from.top()).abs() < px(1.),
            "the first docked frame must stay at the empty-session slot"
        );
        window
            .update(cx, |c, _, cx| {
                c.composer_motion.elapsed(Duration::from_millis(120));
                cx.notify();
            })
            .unwrap();
        cx.refresh().unwrap();
        cx.run_until_parked();
        let middle = window
            .update(cx, |c, w, cx| {
                let bounds = c.composer_anchor.get().unwrap();
                let painted = w
                    .painted_quads()
                    .into_iter()
                    .find(|q| {
                        (q.corner_radii.top_left.0 / w.scale_factor() - 12.).abs() < 0.1
                            && q.bounds.size.width.0 / w.scale_factor() > 500.
                    })
                    .expect("the composer box must be painted at its animated position");
                assert!(
                    (painted.bounds.top().0 / w.scale_factor() - f32::from(bounds.top())).abs()
                        < 1.
                );
                assert!(c.input.focus_handle(cx).is_focused(w));
                c.composer_motion.elapsed(Duration::from_millis(480));
                cx.notify();
                bounds
            })
            .unwrap();
        cx.refresh().unwrap();
        cx.run_until_parked();
        let docked = window
            .update(cx, |c, _, _| c.composer_anchor.get().unwrap())
            .unwrap();
        assert!(
            middle.top() > from.top() + px(30.),
            "the composer must slide down"
        );
        assert!(
            middle.top() < docked.top() - px(5.),
            "an intermediate frame must not already be docked"
        );
        assert!((docked.bottom() - px(694.)).abs() < px(1.));
        assert_eq!(
            window
                .update(cx, |c, _, cx| c.transcript.read(cx).list.viewport_bounds())
                .unwrap(),
            transcript,
            "composer motion must not relayout the transcript"
        );
    }
    #[gpui::test]
    fn narrow_layout_and_opening_history_do_not_slide(cx: &mut TestAppContext) {
        let narrow = window(cx, 820.);
        narrow
            .update(cx, |c, _, cx| c.set_beside_pane(true, cx))
            .unwrap();
        cx.refresh().unwrap();
        cx.run_until_parked();
        let from = begin(narrow, cx);
        narrow
            .update(cx, |c, _, _| {
                assert!((c.composer_anchor.get().unwrap().top() - from.top()).abs() < px(1.));
            })
            .unwrap();
        let history = window(cx, 1000.);
        let from = history
            .update(cx, |c, _, cx| {
                let from = c.composer_anchor.get().unwrap();
                c.summary.has_messages = true;
                cx.notify();
                from
            })
            .unwrap();
        cx.refresh().unwrap();
        cx.run_until_parked();
        history
            .update(cx, |c, _, _| {
                assert!(c.composer_anchor.get().unwrap().top() > from.top() + px(100.));
            })
            .unwrap();
    }
    #[gpui::test]
    fn reduced_motion_docks_the_first_submit_immediately(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let window = window(cx, 1000.);
        let from = begin(window, cx);
        window
            .update(cx, |c, _, _| {
                assert!(c.composer_anchor.get().unwrap().top() > from.top() + px(100.));
            })
            .unwrap();
    }
}
/// Tests read what each turn would send the provider.
#[cfg(test)]
pub(crate) mod turn_capture {
    thread_local! {
        static TURNS: std::cell::RefCell<Vec<(i64, String)>> =
            const { std::cell::RefCell::new(Vec::new()) };
        static TYPED: std::cell::RefCell<Vec<(String, bool)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    pub(crate) fn start() {
        TURNS.with(|turns| turns.borrow_mut().clear());
        TYPED.with(|typed| typed.borrow_mut().clear());
    }
    pub(super) fn record(id: i64, prompt: &str, typed: bool) {
        TURNS.with(|turns| turns.borrow_mut().push((id, prompt.to_owned())));
        TYPED.with(|turns| turns.borrow_mut().push((prompt.to_owned(), typed)));
    }
    /// Each launch's prompt and whether the user typed it.
    pub(crate) fn typed() -> Vec<(String, bool)> {
        TYPED.with(|turns| turns.borrow().clone())
    }
    pub(crate) fn last() -> Option<(i64, String)> {
        TURNS.with(|turns| turns.borrow().last().cloned())
    }
    pub(crate) fn all() -> Vec<(i64, String)> {
        TURNS.with(|turns| turns.borrow().clone())
    }
}

#[cfg(test)]
impl Conversation {
    pub(crate) fn send_for_test(&mut self, cx: &mut Context<Self>) {
        self.send(cx);
    }
    pub(crate) fn set_loaded_for_test(&mut self) {
        self.loaded = true;
    }
}

impl Render for Conversation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self._input_focus.is_none() {
            let focus = self.input.focus_handle(cx);
            self._input_focus = Some([
                cx.on_focus(&focus, window, |_, _, cx| cx.notify()),
                cx.on_blur(&focus, window, |this, _, cx| {
                    // A hold that ends outside the field still ends.
                    this.dictation.update(cx, |d, cx| d.shortcut_up(cx));
                    cx.notify()
                }),
            ]);
        }
        if self.response_events.is_none() {
            self.response_events = Some(cx.subscribe_in(
                &self.transcript,
                window,
                |this, _, request: &ResponseRequest, window, cx| {
                    this.response_request(request, window, cx)
                },
            ));
        }
        if self.settings.pilot.is_some() {
            return self.render_pilot(window, cx);
        }
        if !self.summary.has_messages {
            let empty = self.empty(window, cx);
            return div()
                .relative()
                .size_full()
                .child(empty)
                .children(self.model_welcome_layer())
                .into_any();
        }
        self.attachment_drop_target("session-chat", cx)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .when_some(self.response_menu.as_ref(), |d, menu| {
                let panel =
                    menu_popover(&menu.menu, Anchor::Slot(menu.anchor.clone()), cx).side(Side::Top);
                d.child(
                    menu.regions
                        .iter()
                        .fold(panel, |panel, region| panel.ignore(region.clone())),
                )
            })
            .child({
                let pill = self.git_action_pill(cx);
                let beside = pill.is_some();
                self.transcript
                    .update(cx, |t, cx| t.set_jump_beside_pill(beside, cx));
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        self.transcript
                            .clone()
                            .cached(StyleRefinement::default().size_full()),
                    )
                    .children(self.find_bar(cx))
                    // Level with the transcript's jump button, which moves to
                    // the column's other end.
                    .children(pill.map(|pill| {
                        div()
                            .absolute()
                            .bottom(px(8.))
                            .left_0()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(COMPOSER_COLUMN))
                                    .px(px(16.))
                                    .flex()
                                    .child(pill),
                            )
                    }))
            })
            .child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(COMPOSER_COLUMN))
                            .opacity(self.btw_home.1)
                            .flex()
                            .flex_col()
                            .px(px(10.))
                            .pb(px(6.))
                            .child({
                                let composer = self
                                    .composer_motion
                                    .clone()
                                    .wrap(self.composer(window, cx))
                                    .into_any_element();
                                let focus = self.input.focus_handle(cx);
                                let card = self.questions.front().map(|(card, _)| card);
                                self.question_overlay
                                    .wrap(composer, card, &focus, window, cx)
                            }),
                    ),
            )
            .when_some(self.btw.as_ref(), |d, sheet| d.child(sheet.clone()))
            .children(self.remote_plan_reader(cx))
            .children(self.model_welcome_layer())
            .into_any()
    }
}

// The composer's `h-6.5` toolbar pills share `bg-selection` and its hover.
/// The no-agent hint over the disabled model picker and send button.
pub(crate) struct HintTooltip(pub(crate) &'static str);
impl Render for HintTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut background = shell_fill();
        background.a = 1.;
        div()
            .max_w(px(260.))
            .px_2()
            .py_1()
            .rounded_md()
            .bg(background)
            .border_1()
            .border_color(content(0.12))
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(content(0.85))
            .child(self.0)
    }
}
/// [`HintTooltip`] with lines worked out at hover time: the first in full
/// ink, the rest fainter.
pub(crate) struct LinesTooltip(pub(crate) Vec<SharedString>);
impl Render for LinesTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut background = shell_fill();
        background.a = 1.;
        div()
            .max_w(px(320.))
            .px_2()
            .py_1()
            .rounded_md()
            .bg(background)
            .border_1()
            .border_color(content(0.12))
            .flex()
            .flex_col()
            .text_size(px(11.))
            .line_height(px(16.))
            .children(self.0.iter().enumerate().map(|(ix, line)| {
                div()
                    .text_color(content(if ix == 0 { 0.85 } else { 0.6 }))
                    .child(line.clone())
            }))
    }
}
fn tool_pill(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .group(id)
        .cursor_pointer()
        .relative()
        .flex_shrink_0()
        .h(px(26.))
        .px(px(6.))
        .rounded_md()
        .flex()
        .items_center()
        .gap_1()
        .bg(content(0.1))
        .text_color(content(1.))
        .hover(|s| s.bg(content(0.15)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}
/// `[data-composer-box]::before`: the frosted (or, in light themes, solid)
/// surface inside the composer's border.
fn composer_surface(radius: f32) -> impl IntoElement {
    let blur = composer_blur();
    let fill = composer_fill();
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let surface = gpui::fill(bounds, fill).corner_radii(px(radius - 1.));
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            let surface = if blur > 0. {
                surface.border_color(gpui::backdrop_blur_marker(blur * window.scale_factor()))
            } else {
                surface
            };
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            let _ = blur;
            window.paint_quad(surface);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
/// ComposerAction: the solid send button, or a stop square while busy.
fn send_button(
    id: &'static str,
    label: &'static str,
    busy: bool,
    glyph: &'static str,
    enabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let accent = primary_action(enabled);
    // Without an accent the button is the inverse of the surface: white with
    // black ink on dark, black with white ink on light.
    let light = crate::theme::is_light();
    type Shade = fn(f32) -> gpui::Hsla;
    let (solid, ink): (Shade, Shade) = if light {
        (black, white)
    } else {
        (white, black)
    };
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .flex_shrink_0()
        .size(px(26.))
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .map(|d| match accent {
            Some((fill, _)) => d
                .bg(fill)
                .when(enabled, |d| d.hover(|s| s.bg(fill.blend(content(0.12))))),
            None => d
                .bg(solid(if enabled { 1. } else { 0.3 }))
                .when(enabled, |d| d.hover(|s| s.bg(solid(0.9)))),
        })
        .map(|d| {
            let ink = accent.map_or(ink(if enabled { 1. } else { 0.4 }), |(_, ink)| ink);
            if busy {
                d.child(div().size(px(10.)).rounded(px(2.)).bg(ink))
            } else {
                d.child(icon(glyph, 14.).text_color(ink))
            }
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}
// GitPickerTrigger: the quiet `h-6` controls in the bar under the box.
fn bar_trigger(
    id: &'static str,
    path: &'static str,
    label: SharedString,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .group(id)
        .cursor_pointer()
        .min_w_0()
        .h(px(24.))
        .ml(px(-6.))
        .px(px(6.))
        .rounded_md()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(content(0.55))
        .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            icon(path, 14.)
                .text_color(content(0.55))
                .group_hover(id, |s| s.text_color(content(1.))),
        )
        .child(div().min_w_0().truncate().child(label))
}
fn pill_label(label: impl Into<SharedString>) -> impl IntoElement {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(11.))
        .child(label.into())
}

#[cfg(test)]
pub(super) mod menu_tests {
    use super::*;
    use gespan_core::store::Store;
    use gpui::{TestAppContext, WindowHandle, point};
    use std::{cell::RefCell, rc::Rc, sync::Mutex};

    #[gpui::test]
    fn no_agent_detected_disables_the_picker_and_send_with_the_settings_hint(
        cx: &mut TestAppContext,
    ) {
        use crate::installed_providers::{InstalledProviders, NO_AGENT_HINT};
        use std::{cell::Cell, rc::Rc};
        let store = Store::open(Path::new(":memory:")).unwrap();
        // A fixture provider: a send that slips through fails without
        // launching a real CLI.
        let mut summary = store.create("codex", "/missing/no-agent").unwrap();
        summary.provider = "fixture".into();
        let store = Arc::new(Mutex::new(store));
        let opened = Rc::new(Cell::new(0));
        let window = cx.update(|cx| {
            input::bind(cx);
            crate::popover::bind(cx);
            let opened = opened.clone();
            cx.on_action(move |_: &OpenAgentSettings, _| opened.set(opened.get() + 1));
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, store, cx);
                    view.loaded = true;
                    view
                })
            })
            .unwrap()
        });
        window
            .update(cx, |c, w, cx| {
                w.focus(&c.input.focus_handle(cx), cx);
                c.input
                    .update(cx, |input, cx| input.set_text("Fix the bug".into(), cx));
            })
            .unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        // Detection has not finished: nothing is disabled.
        window
            .update(visual, |c, _, cx| {
                assert_eq!(c.no_agent_hint(cx), None);
                assert!(c.send_allowed(true, cx));
            })
            .unwrap();

        visual.update(|_, cx| cx.set_global(InstalledProviders::probed([])));
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert_eq!(
                    c.no_agent_hint(cx),
                    Some("No coding agent detected. Set one up in Settings → Agent CLIs.")
                );
                assert_eq!(c.no_agent_hint(cx), Some(NO_AGENT_HINT));
                assert!(!c.send_allowed(true, cx));
            })
            .unwrap();
        // The picker opens Settings instead of a model list.
        let pill = visual.debug_bounds("composer-model").unwrap();
        visual.simulate_click(pill.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(opened.get(), 1, "the picker opens Settings → Agent CLIs");
        window
            .update(visual, |c, w, cx| {
                assert!(c.menu.is_none() && c.pilot_ui.models.is_none());
                c.toggle_recent_models(w, cx);
                assert!(c.menu.is_none(), "Switch Model stays closed too");
            })
            .unwrap();
        // Neither the send button nor Enter sends; the draft stays.
        let send = visual.debug_bounds("send-or-stop").unwrap();
        visual.simulate_click(send.center(), gpui::Modifiers::default());
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert_eq!(c.input.read(cx).content.as_ref(), "Fix the bug");
                assert!(!c.busy);
                assert!(!c.summary.has_messages, "no turn was saved");
            })
            .unwrap();

        // Detection finds a CLI: everything is enabled again.
        visual.update(|_, cx| cx.set_global(InstalledProviders::probed([Kind::Kiro])));
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert_eq!(c.no_agent_hint(cx), None);
                assert!(c.send_allowed(true, cx));
            })
            .unwrap();
        let pill = visual.debug_bounds("composer-model").unwrap();
        visual.simulate_click(pill.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(opened.get(), 1);
        window
            .update(visual, |c, _, _| assert!(c.menu.is_some()))
            .unwrap();
    }

    #[gpui::test]
    fn no_agent_detected_disables_the_pilot_chat_picker_and_send(cx: &mut TestAppContext) {
        use crate::installed_providers::{InstalledProviders, NO_AGENT_HINT};
        use std::{cell::Cell, rc::Rc};
        let store = Store::open(Path::new(":memory:")).unwrap();
        let mut summary = store.create("codex", "/missing/no-agent-pilot").unwrap();
        summary.provider = "fixture".into();
        let store = Arc::new(Mutex::new(store));
        let opened = Rc::new(Cell::new(0));
        let window = cx.update(|cx| {
            input::bind(cx);
            crate::popover::bind(cx);
            let opened = opened.clone();
            cx.on_action(move |_: &OpenAgentSettings, _| opened.set(opened.get() + 1));
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, store, cx);
                    view.configure_pilot(
                        gespan_core::pilot::Pilot::default(),
                        "/tmp".into(),
                        Default::default(),
                        cx,
                    );
                    view.loaded = true;
                    view
                })
            })
            .unwrap()
        });
        window
            .update(cx, |c, w, cx| {
                w.focus(&c.input.focus_handle(cx), cx);
                c.input
                    .update(cx, |input, cx| input.set_text("Plan the week".into(), cx));
            })
            .unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.update(|_, cx| cx.set_global(InstalledProviders::probed([])));
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert_eq!(c.no_agent_hint(cx), Some(NO_AGENT_HINT));
                assert!(!c.pilot_send_ready(cx));
            })
            .unwrap();
        // The Pilot chat's model pill opens Settings, not the model list.
        let pill = visual.debug_bounds("pilot-model").unwrap();
        visual.simulate_click(pill.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(opened.get(), 1);
        window
            .update(visual, |c, w, cx| {
                assert_eq!(c.pilot_menus_open(), (false, false));
                c.toggle_pilot_models(w, cx);
                c.toggle_model_menu(w, cx);
                assert_eq!(c.pilot_menus_open(), (false, false));
            })
            .unwrap();
        // Neither send nor Enter takes the message.
        let send = visual.debug_bounds("pilot-send").unwrap();
        visual.simulate_click(send.center(), gpui::Modifiers::default());
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert_eq!(c.input.read(cx).content.as_ref(), "Plan the week");
            })
            .unwrap();
        // A detected CLI re-enables both.
        visual.update(|_, cx| cx.set_global(InstalledProviders::probed([Kind::Kiro])));
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert_eq!(c.no_agent_hint(cx), None);
                assert!(c.pilot_send_ready(cx));
            })
            .unwrap();
        let pill = visual.debug_bounds("pilot-model").unwrap();
        visual.simulate_click(pill.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(opened.get(), 1);
        window
            .update(visual, |c, _, _| assert!(c.pilot_menus_open().0))
            .unwrap();
    }

    /// A chat in a real project folder, ready to queue what is sent.
    fn chat_in_folder(
        path: &Path,
        cx: &mut TestAppContext,
    ) -> (WindowHandle<Conversation>, Arc<Mutex<Store>>) {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let cwd = path.to_string_lossy().into_owned();
        let summary = store.create("claude", &cwd).unwrap();
        let store = Arc::new(Mutex::new(store));
        let database = store.clone();
        let window = cx.update(|cx| {
            input::bind(cx);
            crate::popover::bind(cx);
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Conversation::new(summary, database, cx))
            })
            .unwrap()
        });
        window.update(cx, |view, _, cx| view.load(cx)).unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                view.folder_is_missing = gespan_core::project_location::folder_is_missing;
                view.busy = true;
                view.follow_ups.ready = true;
                view.input
                    .update(cx, |input, cx| input.set_text("hello".into(), cx));
            })
            .unwrap();
        (window, store)
    }

    fn remember_folder(store: &Arc<Mutex<Store>>, path: &Path) {
        gespan_core::project_location::follow_moved_projects(
            &store.lock().unwrap(),
            &[path.to_string_lossy().into_owned()],
        );
    }

    #[gpui::test]
    fn a_send_remembers_the_folder_so_a_later_rename_is_followed(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let (old, new) = (parent.path().join("gespan"), parent.path().join("renamed"));
        std::fs::create_dir(&old).unwrap();
        let (window, _store) = chat_in_folder(&old, cx);

        window.update(cx, |view, _, cx| view.send(cx)).unwrap();
        cx.run_until_parked();
        std::fs::rename(&old, &new).unwrap();
        window
            .update(cx, |view, _, cx| {
                view.input
                    .update(cx, |input, cx| input.set_text("again".into(), cx));
                view.send(cx);
            })
            .unwrap();
        cx.run_until_parked();

        window
            .update(cx, |view, _, _| {
                assert_eq!(view.summary.cwd, new.to_string_lossy());
                assert_eq!(view.follow_ups.state.messages.len(), 2);
            })
            .unwrap();
    }

    #[gpui::test]
    fn sending_from_a_renamed_folder_moves_the_chat_and_sends(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let (old, new) = (parent.path().join("gespan"), parent.path().join("renamed"));
        std::fs::create_dir(&old).unwrap();
        let (window, store) = chat_in_folder(&old, cx);
        remember_folder(&store, &old);
        std::fs::rename(&old, &new).unwrap();
        let moved = Rc::new(RefCell::new(Vec::new()));
        let _subscription = cx.update(|cx| {
            let moved = moved.clone();
            let view = window.root(cx).unwrap();
            cx.subscribe(
                &view,
                move |_, event: &gespan_core::project_location::Moved, _| {
                    moved.borrow_mut().push(event.to.clone())
                },
            )
        });

        window.update(cx, |view, _, cx| view.send(cx)).unwrap();
        cx.run_until_parked();

        let new = new.to_string_lossy().into_owned();
        window
            .update(cx, |view, _, cx| {
                assert_eq!(view.summary.cwd, new);
                assert_eq!(view.follow_ups.state.messages.len(), 1);
                assert_eq!(view.follow_ups.state.messages[0].text, "hello");
                assert_eq!(view.input.read(cx).content, "");
            })
            .unwrap();
        assert_eq!(*moved.borrow(), vec![new.clone()]);
        let id = window.update(cx, |view, _, _| view.summary.id).unwrap();
        let sessions = store.lock().unwrap().sessions().unwrap();
        let saved = sessions.into_iter().find(|s| s.id == id).unwrap();
        assert_eq!(saved.cwd, new);
    }

    #[gpui::test]
    fn sending_from_a_lost_folder_keeps_the_message(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let old = parent.path().join("gespan");
        std::fs::create_dir(&old).unwrap();
        let (window, _store) = chat_in_folder(&old, cx);
        std::fs::remove_dir(&old).unwrap();

        window.update(cx, |view, _, cx| view.send(cx)).unwrap();
        cx.run_until_parked();

        window
            .update(cx, |view, _, cx| {
                assert_eq!(view.input.read(cx).content, "hello");
                assert!(view.follow_ups.state.messages.is_empty());
                assert_eq!(
                    view.status,
                    format!("Project folder not found: {}", old.display())
                );
                assert!(!view.locating_project, "the next send looks again");
            })
            .unwrap();
    }

    #[gpui::test]
    fn sending_twice_while_the_folder_is_found_sends_once(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let (old, new) = (parent.path().join("gespan"), parent.path().join("renamed"));
        std::fs::create_dir(&old).unwrap();
        let (window, store) = chat_in_folder(&old, cx);
        remember_folder(&store, &old);
        std::fs::rename(&old, &new).unwrap();

        window
            .update(cx, |view, _, cx| {
                view.send(cx);
                view.send(cx);
            })
            .unwrap();
        cx.run_until_parked();

        window
            .update(cx, |view, _, _| {
                assert_eq!(view.follow_ups.state.messages.len(), 1)
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_worktree_chat_does_not_depend_on_the_project_folder(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().unwrap();
        let old = parent.path().join("gespan");
        std::fs::create_dir(&old).unwrap();
        let (window, _store) = chat_in_folder(&old, cx);
        std::fs::remove_dir(&old).unwrap();

        window
            .update(cx, |view, _, cx| {
                view.settings.worktree_cwd = Some("/worktrees/one".into());
                view.send(cx);
            })
            .unwrap();
        cx.run_until_parked();

        window
            .update(cx, |view, _, _| {
                assert_eq!(view.follow_ups.state.messages.len(), 1);
                assert!(!view.status.contains("not found"));
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_worktree_inside_a_renamed_project_moves_with_it(cx: &mut TestAppContext) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, cx| {
                view.settings.worktree_cwd = Some("/work/gespan/.worktrees/one".into());
                view.project_moved(
                    &gespan_core::project_location::Moved {
                        from: "/work/gespan".into(),
                        to: "/work/renamed".into(),
                    },
                    cx,
                );
                assert_eq!(view.summary.cwd, "/work/renamed");
                assert_eq!(
                    view.settings.worktree_cwd.as_deref(),
                    Some("/work/renamed/.worktrees/one")
                );
            })
            .unwrap();
    }

    #[gpui::test]
    fn remote_picks_and_controls_leave_the_last_used_choice_alone(cx: &mut TestAppContext) {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let mut summary = store.create("claude", "/work/remote-copy").unwrap();
        summary.cwd = "remote://env/home/code".into();
        let store = Arc::new(Mutex::new(store));
        let start = crate::settings::Preferences {
            last_provider: Some("kiro".into()),
            ..Default::default()
        };
        cx.update(|cx| cx.set_global(start.clone()));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Conversation::new(summary, store, cx))
            })
            .unwrap()
        });
        window
            .update(cx, |c, _, cx| {
                assert!(c.is_remote());
                assert!(
                    c.apply_model_pick(&ModelPicked(Kind::Codex, Some("gpt-remote".into())), cx)
                );
                c.menu_choice("fast:on", cx);
                c.menu_choice("tier:flex", cx);
                let prefs = cx.global::<crate::settings::Preferences>();
                assert_eq!(prefs.last_provider.as_deref(), Some("kiro"));
                assert!(prefs.default_models.is_empty());
                assert!(prefs.last_model_settings.is_empty());
            })
            .unwrap();
    }

    #[gpui::test]
    fn combined_picker_paints_effort_and_beside_mode_moves_it_to_its_own_control(
        cx: &mut TestAppContext,
    ) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, cx| {
                view.summary.provider = "codex".into();
                view.model = Some("gpt-6.1-sol".into());
                view.settings.effort = Some("xhigh".into());
                view.catalog = vec![Model {
                    alias_target: None,
                    id: "gpt-6.1-sol".into(),
                    name: "GPT-6.1 Sol".into(),
                    efforts: vec!["high".into(), "xhigh".into()],
                    default_effort: Some("high".into()),
                    fast: false,
                    thinking: false,
                    default: true,
                    tiers: Vec::new(),
                    controls: Vec::new(),
                }];
                cx.set_global(crate::settings::Preferences::default());
                cx.notify();
            })
            .unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        let effort = visual
            .debug_bounds("composer-model-effort")
            .expect("combined model picker includes effort");
        let model = window
            .update(visual, |view, _, _| view.model_anchor.get().unwrap())
            .unwrap();
        assert!(effort.left() > model.left() && effort.right() < model.right());
        window
            .update(visual, |_, _, cx| {
                cx.global_mut::<crate::settings::Preferences>()
                    .model_controls = "beside".into();
                cx.notify();
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("composer-model-effort").is_none());
        window
            .update(visual, |view, _, _| {
                assert!(
                    view.pilot_ui.setting_anchors[0].get().is_some(),
                    "beside mode paints its effort control"
                );
            })
            .unwrap();
    }

    #[gpui::test]
    fn composer_labels_use_the_saved_model_effort_and_the_catalog_default(cx: &mut TestAppContext) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, _| {
                view.summary.provider = "codex".into();
                view.model = Some("gpt-6.1-sol".into());
                view.settings.effort = Some("xhigh".into());
                view.catalog.clear();
                assert_eq!(view.model_label(), "GPT-6.1-Sol");
                assert_eq!(view.trigger_effort_label().as_deref(), Some("Extra High"));
                view.catalog.push(Model {
                    alias_target: None,
                    id: "gpt-6.1-sol".into(),
                    name: "GPT-6.1 Sol".into(),
                    efforts: vec!["high".into(), "xhigh".into()],
                    default_effort: Some("high".into()),
                    fast: false,
                    thinking: false,
                    default: true,
                    tiers: Vec::new(),
                    controls: Vec::new(),
                });
                assert_eq!(view.model_label(), "GPT-6.1 Sol");
                assert_eq!(view.trigger_effort_label().as_deref(), Some("Extra High"));
                view.model = None;
                view.settings.effort = None;
                assert_eq!(view.model_label(), "GPT-6.1 Sol");
                assert_eq!(view.trigger_effort_label().as_deref(), Some("High"));
                view.model = Some("gpt-custom-model".into());
                assert_eq!(view.model_label(), "GPT-custom-model");
                assert!(
                    view.model_info().is_none(),
                    "unknown saved models must not inherit a different model's controls"
                );
                assert!(view.trigger_effort_label().is_none());
            })
            .unwrap();
    }

    #[gpui::test]
    fn tool_paths_follow_restored_and_transferred_working_copies(cx: &mut TestAppContext) {
        let window = conversation(cx);
        window
            .update(cx, |view, _, cx| {
                view.loaded = false;
                view.settings.revision = 0;
                view.restore_worktree(Some("/work/feature".into()), None, cx);
                assert_eq!(
                    view.transcript.read(cx).file_link_base.as_deref(),
                    Some("/work/feature")
                );
                // History/transfer/workspace refreshes all pass through sync_review.
                view.settings.worktree_cwd = Some("/work/transferred".into());
                view.sync_review(cx);
                assert_eq!(
                    view.transcript.read(cx).file_link_base.as_deref(),
                    Some("/work/transferred")
                );
                view.settings.worktree_removed = true;
                view.sync_review(cx);
                assert_eq!(
                    view.transcript.read(cx).file_link_base.as_deref(),
                    Some("/work/gespan")
                );
            })
            .unwrap();
    }

    #[gpui::test]
    fn response_target_picker_preserves_model_effort_and_working_copy(cx: &mut TestAppContext) {
        let window = conversation(cx);
        let picked = std::rc::Rc::new(std::cell::RefCell::new(None));
        let result = picked.clone();
        let _subscription = window
            .update(cx, |view, window, cx| {
                let subscription = cx.subscribe(&cx.entity(), move |_, _, event: &Transfer, _| {
                    *result.borrow_mut() = Some(event.clone())
                });
                view.summary.has_messages = true;
                view.settings.worktree_cwd = Some("/work/isolated-copy".into());
                view.transcript.update(cx, |transcript, cx| {
                    transcript.patch(
                        0,
                        vec![
                            gespan_core::transcript::Row {
                                role: "user".into(),
                                text: "Review the footer".into(),
                                first: true,
                                sent_at: None,
                            },
                            gespan_core::transcript::Row {
                                role: "assistant".into(),
                                text: "The footer is ready.".into(),
                                first: true,
                                sent_at: None,
                            },
                        ],
                        cx,
                    )
                });
                let model = Model {
                    alias_target: None,
                    id: "gpt-review".into(),
                    name: "Review model".into(),
                    efforts: vec!["low".into(), "high".into()],
                    default_effort: Some("low".into()),
                    fast: false,
                    thinking: false,
                    default: true,
                    tiers: Vec::new(),
                    controls: vec![catalog::ModelControl {
                        id: "context".into(),
                        name: "Context".into(),
                        current: "1m".into(),
                        choices: vec![("1m".into(), "1M".into())],
                    }],
                };
                view.make_response_menu(
                    1,
                    gespan_core::response::TransferKind::Handoff,
                    AnchorSlot::default(),
                    Some(vec![(Kind::Codex, Some(Ok(vec![model])))]),
                    window,
                    cx,
                );
                cx.notify();
                subscription
            })
            .unwrap();
        cx.run_until_parked();
        cx.simulate_keystrokes(window.into(), "right right down enter");
        cx.run_until_parked();
        let result = picked.borrow();
        let result = result
            .as_ref()
            .expect("a target is picked through provider, model and effort");
        assert_eq!(result.target.provider, "codex");
        assert_eq!(result.target.model.as_deref(), Some("gpt-review"));
        assert_eq!(result.target.effort.as_deref(), Some("low"));
        assert_eq!(
            result.target.settings.get("context").map(String::as_str),
            Some("1m")
        );
        assert_eq!(
            result.settings.worktree_cwd.as_deref(),
            Some("/work/isolated-copy")
        );
        assert_eq!(
            gespan_core::response::request(&result.turn),
            "Review the footer"
        );
    }

    #[gpui::test]
    fn new_tab_shows_its_folders_branch_at_once_and_no_loading_status(cx: &mut TestAppContext) {
        crate::git_cache::remember(
            "/work/remembered",
            &gespan_core::git::Snapshot {
                current: Some("main".into()),
                ..Default::default()
            },
        );
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("codex", "/work/remembered").unwrap();
        let store = Arc::new(Mutex::new(store));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut c = Conversation::new(summary, store, cx);
                    // The first frame of a tab whose history is still loading.
                    c.loading = true;
                    c
                })
            })
            .unwrap()
        });
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        window
            .update(visual, |c, _, _| {
                assert_eq!(c.branch.as_deref(), Some("main"));
                assert!(c.git.is_some());
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("provider-status").is_none());
        // Once loaded, a real status (an error here) still shows.
        window
            .update(visual, |c, _, cx| {
                c.loading = false;
                c.status = "Couldn't load".into();
                cx.notify();
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("provider-status").is_some());
    }

    #[gpui::test]
    fn picked_access_becomes_the_default_for_new_chats(cx: &mut TestAppContext) {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let first = store.create("codex", "/work").unwrap();
        let second = store.create("codex", "/work").unwrap();
        let store = Arc::new(Mutex::new(store));
        cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Conversation::new(first, store.clone(), cx))
            })
            .unwrap()
        });
        window
            .update(cx, |c, _, cx| {
                assert_eq!(c.settings.access, AccessMode::Supervised);
                c.menu_choice("access:auto", cx);
            })
            .unwrap();
        cx.update(|cx| {
            assert_eq!(
                cx.global::<crate::settings::Preferences>()
                    .default_access
                    .as_deref(),
                Some("auto")
            );
            let next = cx.new(|cx| Conversation::new(second, store, cx));
            assert_eq!(next.read(cx).settings.access, AccessMode::Auto);
        });
    }

    #[gpui::test]
    fn effort_choices_survive_provider_switches_and_new_projects(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
        let window = conversation(cx);
        window
            .update(cx, |c, _, cx| {
                c.menu_choice("effort:medium", cx);
                c.apply_model_pick(&ModelPicked(Kind::Codex, Some("gpt-6.1-sol".into())), cx);
                c.menu_choice("effort:xhigh", cx);
                c.apply_model_pick(
                    &ModelPicked(Kind::Claude, Some("claude-opus-5-5".into())),
                    cx,
                );
                assert_eq!(c.settings.effort.as_deref(), Some("medium"));
                c.apply_model_pick(&ModelPicked(Kind::Codex, Some("gpt-6.1-sol".into())), cx);
                assert_eq!(c.settings.effort.as_deref(), Some("xhigh"));
                c.menu_choice("access:auto", cx);
                let encoded =
                    serde_json::to_string(cx.global::<crate::settings::Preferences>()).unwrap();
                let restored: crate::settings::Preferences =
                    serde_json::from_str(&encoded).unwrap();
                assert_eq!(restored.provider_efforts["claude"], "medium");
                assert_eq!(restored.provider_efforts["codex"], "xhigh");
                assert_eq!(restored.default_access.as_deref(), Some("auto"));
                let store = Store::open(Path::new(":memory:")).unwrap();
                let summary = store.create("codex", "/different/project").unwrap();
                let next = cx.new(|cx| Conversation::new(summary, Arc::new(Mutex::new(store)), cx));
                assert_eq!(next.read(cx).settings.effort.as_deref(), Some("xhigh"));
                assert_eq!(next.read(cx).settings.access, AccessMode::Auto);
            })
            .unwrap();
    }

    /// A saved Supervised chat, a Full access default, and one save that lands
    /// before the chat's own settings have loaded.
    fn a_save_before_loading(
        access: AccessMode,
        cx: &mut TestAppContext,
    ) -> (AccessMode, AccessMode) {
        cx.update(|cx| {
            cx.set_global(crate::settings::Preferences {
                default_access: Some("full-access".into()),
                ..Default::default()
            })
        });
        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        let mut summary = store.create("codex", "/work").unwrap();
        summary.has_messages = true;
        store
            .configure_agent(
                summary.id,
                "codex",
                &Settings {
                    access,
                    revision: 7,
                    ..Settings::default()
                },
            )
            .unwrap();
        let id = summary.id;
        let store = Arc::new(Mutex::new(store));
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), |_, cx| {
                    cx.new(|cx| Conversation::new(summary, store.clone(), cx))
                })
            })
            .unwrap();
        window
            .update(cx, |view, _, cx| {
                view.save_settings(cx);
                view.load(cx);
            })
            .unwrap();
        cx.run_until_parked();
        let live = window
            .read_with(cx, |view, _| view.settings.access)
            .unwrap();
        let saved = locked(&store).unwrap().agent_settings(id).unwrap().unwrap();
        (live, saved.access)
    }

    #[gpui::test]
    fn a_save_before_loading_never_changes_a_chats_access(cx: &mut TestAppContext) {
        for access in [
            AccessMode::ReadOnly,
            AccessMode::Supervised,
            AccessMode::FullAccess,
        ] {
            assert_eq!(a_save_before_loading(access, cx), (access, access));
        }
    }

    #[gpui::test]
    fn access_chosen_while_a_chat_loads_is_kept(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(crate::settings::Preferences::default()));
        let store = Store::open(Path::new(":memory:")).unwrap();
        let mut summary = store.create("codex", "/work").unwrap();
        summary.has_messages = true;
        store
            .configure_agent(
                summary.id,
                "codex",
                &Settings {
                    access: AccessMode::FullAccess,
                    revision: 7,
                    ..Settings::default()
                },
            )
            .unwrap();
        let id = summary.id;
        let store = Arc::new(Mutex::new(store));
        let window = cx
            .update(|cx| {
                cx.open_window(Default::default(), |_, cx| {
                    cx.new(|cx| Conversation::new(summary, store.clone(), cx))
                })
            })
            .unwrap();
        window
            .update(cx, |view, _, cx| view.menu_choice("access:read-only", cx))
            .unwrap();
        cx.run_until_parked();
        let live = window
            .read_with(cx, |view, _| view.settings.access)
            .unwrap();
        let saved = locked(&store).unwrap().agent_settings(id).unwrap().unwrap();
        assert_eq!(live, AccessMode::ReadOnly);
        assert_eq!(saved.access, AccessMode::ReadOnly, "lowering access sticks");
    }

    #[gpui::test]
    fn only_a_new_chat_starts_from_the_last_used_access(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_global(crate::settings::Preferences {
                default_access: Some("full-access".into()),
                ..Default::default()
            })
        });
        let store = Store::open(Path::new(":memory:")).unwrap();
        let fresh = store.create("codex", "/work").unwrap();
        let mut existing = store.create("codex", "/work").unwrap();
        existing.has_messages = true;
        let store = Arc::new(Mutex::new(store));
        cx.update(|cx| {
            let view = cx.new(|cx| Conversation::new(fresh, store.clone(), cx));
            assert_eq!(view.read(cx).settings.access, AccessMode::FullAccess);
            let view = cx.new(|cx| Conversation::new(existing, store, cx));
            assert_eq!(view.read(cx).settings.access, AccessMode::Supervised);
        });
    }

    pub(super) fn conversation(cx: &mut TestAppContext) -> WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("claude", "/work/gespan").unwrap();
        let store = Arc::new(Mutex::new(store));
        let window = cx.update(|cx| {
            input::bind(cx);
            crate::popover::bind(cx);
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Conversation::new(summary, store, cx))
            })
            .unwrap()
        });
        window
            .update(cx, |c, w, cx| w.focus(&c.input.focus_handle(cx), cx))
            .unwrap();
        cx.run_until_parked();
        window
    }
    fn open(window: WindowHandle<Conversation>, kind: ComposerMenu, cx: &mut TestAppContext) {
        window
            .update(cx, |c, w, cx| c.toggle_menu(kind, w, cx))
            .unwrap();
        cx.run_until_parked();
    }
    fn input_focused(window: WindowHandle<Conversation>, cx: &mut TestAppContext) -> bool {
        window
            .update(cx, |c, w, cx| c.input.focus_handle(cx).is_focused(w))
            .unwrap()
    }

    #[gpui::test]
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn workspace_existing_worktrees_open_as_a_submenu_and_preserve_the_draft(
        cx: &mut TestAppContext,
    ) {
        use gespan_core::git::{Snapshot, Worktree};
        cx.update(|cx| {
            input::bind(cx);
            crate::popover::bind(cx);
            cx.set_reduce_motion(true);
        });
        let cwd = "/nonexistent/gespan-composer-existing-submenu";
        let feature = format!("{cwd}-feature-b");
        crate::git_cache::remember(
            cwd,
            &Snapshot {
                current: Some("main".into()),
                worktrees: vec![
                    Worktree {
                        path: cwd.into(),
                        branch: Some("main".into()),
                        main: true,
                        ..Default::default()
                    },
                    Worktree {
                        path: format!("{cwd}-feature-a"),
                        branch: Some("feature-a".into()),
                        ..Default::default()
                    },
                    Worktree {
                        path: feature.clone(),
                        branch: Some("feature-b".into()),
                        ..Default::default()
                    },
                    Worktree {
                        path: format!("{cwd}-missing"),
                        branch: Some("missing".into()),
                        missing: true,
                        ..Default::default()
                    },
                    Worktree {
                        path: format!("{cwd}-detached"),
                        head: "123456789abc".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        );
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("claude", cwd).unwrap();
        let store = Arc::new(Mutex::new(store));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Conversation::new(summary, store, cx))
            })
            .unwrap()
        });
        window
            .update(cx, |c, w, cx| {
                c.input.update(cx, |input, cx| {
                    input.set_text("Keep my unsent draft".into(), cx)
                });
                c.settings.new_worktree = true;
                c.toggle_menu(ComposerMenu::Workspace, w, cx);
            })
            .unwrap();
        cx.run_until_parked();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.simulate_keystrokes("down down right");
        visual.run_until_parked();
        let parent = visual
            .debug_bounds("menu-action-workspace:existing")
            .unwrap();
        let submenu = visual
            .debug_bounds("existing-worktrees-submenu")
            .expect("existing copies open beside the workspace menu");
        assert!(submenu.left() >= parent.right());
        assert!(submenu.size.height > px(0.) && submenu.size.height <= px(320.));
        assert!(
            visual.debug_bounds("git-option-2").is_some(),
            "detached copies remain available"
        );
        assert!(
            visual.debug_bounds("git-option-3").is_none(),
            "main and missing copies are excluded"
        );
        window
            .update(visual, |c, _, _| {
                assert!(c.menu_is(ComposerMenu::Workspace));
                assert!(
                    c.git_picker.is_none(),
                    "the submenu never replaces its parent"
                );
            })
            .unwrap();

        visual.simulate_keystrokes("left");
        visual.run_until_parked();
        assert!(visual.debug_bounds("existing-worktrees-submenu").is_none());
        assert!(
            visual
                .debug_bounds("menu-action-workspace:existing")
                .is_some()
        );
        visual.simulate_keystrokes("right escape");
        visual.run_until_parked();
        window
            .update(visual, |c, w, cx| {
                assert!(c.menu.is_none());
                assert!(c.input.focus_handle(cx).is_focused(w));
                assert!(
                    c.settings.new_worktree,
                    "dismissal does not change workspace mode"
                );
                c.toggle_menu(ComposerMenu::Workspace, w, cx);
            })
            .unwrap();
        visual.run_until_parked();
        let existing = visual
            .debug_bounds("menu-action-workspace:existing")
            .unwrap();
        visual.simulate_mouse_move(existing.center(), None, Default::default());
        visual.run_until_parked();
        assert!(
            visual.debug_bounds("existing-worktrees-submenu").is_some(),
            "hover also opens the submenu"
        );
        visual.simulate_input("feature-b");
        visual.run_until_parked();
        assert!(visual.debug_bounds("git-option-0").is_some());
        assert!(visual.debug_bounds("git-option-1").is_none());
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        window
            .update(visual, |c, w, cx| {
                assert!(c.menu.is_none());
                assert_eq!(c.execution_cwd(), feature);
                assert_eq!(
                    c.transcript.read(cx).file_link_base.as_deref(),
                    Some(feature.as_str())
                );
                assert!(!c.settings.new_worktree);
                assert!(!c.busy);
                assert_eq!(c.input.read(cx).content.as_ref(), "Keep my unsent draft");
                assert!(c.input.focus_handle(cx).is_focused(w));
                assert_eq!(
                    locked(&c.store)
                        .unwrap()
                        .agent_settings(c.summary.id)
                        .unwrap()
                        .unwrap()
                        .worktree_cwd
                        .as_deref(),
                    Some(feature.as_str())
                );
                c.toggle_menu(ComposerMenu::Workspace, w, cx);
            })
            .unwrap();
        visual.run_until_parked();
        let current = visual
            .debug_bounds("menu-action-workspace:current")
            .unwrap();
        visual.simulate_click(current.center(), Default::default());
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert!(c.settings.worktree_cwd.is_none());
                assert_eq!(c.execution_cwd(), cwd);
                assert_eq!(c.input.read(cx).content.as_ref(), "Keep my unsent draft");
            })
            .unwrap();
    }

    #[gpui::test]
    fn mode_menu_edits_the_inline_prefix_and_removal_preserves_the_draft(cx: &mut TestAppContext) {
        use gpui::EntityInputHandler;
        let window = conversation(cx);
        window
            .update(cx, |c, _, cx| {
                c.input
                    .update(cx, |i, cx| i.set_text("Review this".into(), cx));
                c.toggle_mode("plan", cx);
                assert_eq!(c.input.read(cx).content, "/plan Review this");
                c.toggle_mode("orchestrator", cx);
                assert_eq!(c.input.read(cx).content, "/orchestrator Review this");
                c.toggle_mode("orchestrator", cx);
                assert_eq!(c.input.read(cx).content, "Review this");
                c.toggle_mode("plan", cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |c, w, cx| {
                c.input.update(cx, |i, cx| {
                    i.select_range(0..i.content.len(), cx);
                    i.replace_text_in_range(None, "/orchestrator New draft", w, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |c, _, cx| {
                assert!(!c.settings.plan);
                assert_eq!(c.input.read(cx).content, "/orchestrator New draft");
                c.enable_mode("orchestrator", cx);
                c.input.update(cx, |i, cx| i.select_range(1..1, cx));
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "backspace");
        cx.run_until_parked();
        window
            .update(cx, |c, _, cx| {
                assert!(!c.settings.orchestrator);
                assert_eq!(c.input.read(cx).content, "orchestrator New draft");
            })
            .unwrap();
    }

    #[gpui::test]
    fn submitted_modes_clear_for_a_started_turn_and_stay_cleared_after_completion(
        cx: &mut TestAppContext,
    ) {
        for mode in ["orchestrator", "plan"] {
            let window = conversation(cx);
            window
                .update(cx, |view, _, cx| {
                    // An unsupported synthetic provider stops before any CLI I/O.
                    view.summary.provider = "fixture".into();
                    view.loaded = true;
                    view.input
                        .update(cx, |i, cx| i.set_text("check the composer".into(), cx));
                    view.toggle_mode(mode, cx);
                    view.send(cx);
                    assert!(view.busy);
                    assert!(view.input.read(cx).content.is_empty());
                    assert!(!view.settings.plan && !view.settings.orchestrator);
                })
                .unwrap();
            cx.run_until_parked();
            window
                .update(cx, |view, _, cx| {
                    let saved = locked(&view.store)
                        .unwrap()
                        .agent_settings(view.summary.id)
                        .unwrap()
                        .unwrap();
                    assert!(!saved.plan && !saved.orchestrator);
                    assert!(view.input.read(cx).content.is_empty());
                })
                .unwrap();
        }
    }

    #[gpui::test]
    fn model_menu_picks_by_keyboard_and_returns_focus(cx: &mut TestAppContext) {
        let window = conversation(cx);
        cx.update(|cx| {
            cx.set_global(crate::settings::Preferences {
                recent_models: vec![crate::settings::ModelChoice {
                    provider: "claude".into(),
                    model: Some("sonnet".into()),
                }],
                ..Default::default()
            })
        });
        open(window, ComposerMenu::Model, cx);
        assert!(
            !input_focused(window, cx),
            "the menu takes focus while open"
        );
        // Open the Model row's flyout, which focuses its search field with
        // Default highlighted, then take the model after it.
        cx.simulate_keystrokes(window.into(), "right down enter");
        cx.run_until_parked();
        window
            .update(cx, |c, _, _| {
                assert!(c.menu.is_none());
                assert_eq!(c.model.as_deref(), Some("sonnet"));
                // The pill drops the catalog's "Claude " prefix, as React's does.
                assert_eq!(c.model_label(), "Sonnet");
            })
            .unwrap();
        assert!(input_focused(window, cx));

        open(window, ComposerMenu::Model, cx);
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        window
            .update(cx, |c, _, _| {
                assert!(c.menu.is_none());
                assert_eq!(c.model.as_deref(), Some("sonnet"));
            })
            .unwrap();
        assert!(input_focused(window, cx));
    }

    #[gpui::test]
    fn recent_models_open_on_right_click_and_pick_by_keyboard(cx: &mut TestAppContext) {
        let window = conversation(cx);
        window
            .update(cx, |c, _, cx| {
                c.model = Some("opus".into());
                let prefs = crate::settings::Preferences {
                    recent_models: [
                        ("codex", Some("gpt-6.1-sol")),
                        ("claude", Some("opus")),
                        ("claude", None),
                        ("codex", Some("gpt-6-luna")),
                    ]
                    .into_iter()
                    .map(|(provider, model)| crate::settings::ModelChoice {
                        provider: provider.into(),
                        model: model.map(Into::into),
                    })
                    .collect(),
                    ..Default::default()
                };
                cx.set_global(prefs);
                cx.notify();
            })
            .unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let pill = window
            .update(visual, |c, _, _| c.model_anchor.get().unwrap())
            .unwrap()
            .center();
        visual.simulate_event(gpui::MouseDownEvent {
            position: pill,
            button: MouseButton::Right,
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        });
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert!(c.menu_is(ComposerMenu::Recent));
                // Recents with a model, in order; the default is not one.
                let items = c.recent_model_items(cx);
                let labels: Vec<_> = items
                    .iter()
                    .filter_map(|item| match item {
                        MenuItem::Action(a) => Some((a.label.to_string(), a.checked)),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    labels,
                    [
                        ("GPT-6.1-Sol".to_string(), false),
                        ("Opus".to_string(), true),
                        ("GPT-6-luna".to_string(), false),
                    ]
                );
            })
            .unwrap();
        // The current model is highlighted; Down then Enter takes the next.
        visual.simulate_keystrokes("down enter");
        visual.run_until_parked();
        window
            .update(visual, |c, _, cx| {
                assert!(c.menu.is_none());
                assert_eq!(c.summary.provider, "codex");
                assert_eq!(c.model.as_deref(), Some("gpt-6-luna"));
                let recent = &cx.global::<crate::settings::Preferences>().recent_models[0];
                assert_eq!(recent.model.as_deref(), Some("gpt-6-luna"));
                // App: Switch Model toggles the same menu.
            })
            .unwrap();
        window
            .update(visual, |c, w, cx| c.toggle_recent_models(w, cx))
            .unwrap();
        window
            .update(visual, |c, _, _| assert!(c.menu_is(ComposerMenu::Recent)))
            .unwrap();
        window
            .update(visual, |c, w, cx| c.toggle_recent_models(w, cx))
            .unwrap();
        window
            .update(visual, |c, _, _| assert!(c.menu.is_none()))
            .unwrap();
    }

    #[gpui::test]
    fn pressing_outside_dismisses_and_the_trigger_toggles(cx: &mut TestAppContext) {
        let window = conversation(cx);
        open(window, ComposerMenu::Access, cx);
        cx.update_window(window.into(), |_, w, cx| {
            w.dispatch_event(
                gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                    position: point(px(1.), px(1.)),
                    button: MouseButton::Left,
                    modifiers: Default::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |c, _, _| assert!(c.menu.is_none()))
            .unwrap();
        open(window, ComposerMenu::Add, cx);
        open(window, ComposerMenu::Add, cx);
        window
            .update(cx, |c, _, _| assert!(c.menu.is_none()))
            .unwrap();
        assert!(input_focused(window, cx));
    }
}
