//! Orchestrator's reviewed plans create real native sessions, and the lead
//! supervises them through the `control` CLI. The run itself lives in
//! `gespan_core::orchestration::run`; this applies it to live sessions.
use super::*;
use gespan_core::{
    agent::{Decision, Settings},
    catalog,
    orchestration::{
        self, Choice, Plan,
        run::{self, Effect, Needs, Outcome, Run, RunStatus, Status, Wake},
        worktree::{self, Workspace},
    },
    pilot::bridge::{Call, Server},
    provider::{self, Kind},
};
use serde_json::Value;

/// Sessions moved off a checkout that no longer exists.
type Detached = Vec<(Session, Settings)>;

fn remove_checkout(
    store: &Database,
    lead: &str,
    workspace: &Workspace,
    task: &str,
) -> Result<Detached, String> {
    worktree::remove(std::path::Path::new(lead), workspace, task)?;
    locked(store)?.detach_worktree(&workspace.path, lead)
}

/// A `wait` call parked until the run changes or its time is up.
struct Waiter {
    id: u64,
    /// The view the lead last saw.
    baseline: String,
    reply: std::sync::mpsc::Sender<Result<Value, String>>,
}

/// A worker on its way to a session, with what it needs off the main thread.
struct Launch {
    task: String,
    prompt: String,
    title: String,
    files: Vec<String>,
    planned: orchestration::Task,
    kind: Kind,
    cwd: String,
    lead_provider: String,
    settings: Settings,
}

pub(super) struct Live {
    run: Run,
    /// What workers inherit from the lead.
    settings: Settings,
    /// Blocked workers the lead has already been told about.
    announced: HashSet<String>,
    waiters: Vec<Waiter>,
    next_waiter: u64,
    lead_busy: bool,
    /// Tasks whose changes are on their way to the lead checkout.
    integrating: HashSet<String>,
    /// The run ended and the lead's card and capability were cleared.
    closed: bool,
    /// What the store holds, and whether a write is on its way.
    written: Option<String>,
    saving: bool,
}
impl Live {
    fn new(run: Run, settings: Settings) -> Self {
        Self {
            run,
            settings,
            announced: HashSet::new(),
            waiters: Vec::new(),
            next_waiter: 0,
            lead_busy: false,
            integrating: HashSet::new(),
            closed: false,
            written: None,
            saving: false,
        }
    }
}

/// What workers inherit from the lead's settings.
fn worker_base(mut settings: Settings) -> Settings {
    settings.plan = false;
    settings.orchestrator = false;
    settings.orchestration_worker = true;
    settings.handoff = None;
    settings.turns.clear();
    settings.environment.clear();
    settings.attachments.clear();
    settings
}

impl Shell {
    pub(super) fn init_control_bridge(&mut self, cx: &mut Context<Self>) {
        if cx.is_test() {
            return;
        }
        match Server::start() {
            Ok((server, calls)) => {
                self.control_bridge = Some(server);
                cx.spawn(async move |this, cx| {
                    while let Ok(call) = calls.recv().await {
                        if this
                            .update(cx, |this, cx| this.handle_control_call(call, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(error) => self.error = Some(format!("Orchestration control: {error}")),
        }
    }
    pub(super) fn observe_orchestration(
        &mut self,
        view: &Entity<Conversation>,
        id: i64,
        cx: &mut Context<Self>,
    ) {
        use crate::conversation::composer_features::{
            ResumeOrchestration, StartOrchestration, StopOrchestration,
        };
        self.observations.push(cx.subscribe(
            view,
            move |this, _, event: &StartOrchestration, cx| {
                this.start_orchestration(id, event.0.clone(), cx)
            },
        ));
        self.observations.push(
            cx.subscribe(view, move |this, _, _: &StopOrchestration, cx| {
                this.stop_orchestration(id, cx)
            }),
        );
        self.observations.push(
            cx.subscribe(view, move |this, _, _: &ResumeOrchestration, cx| {
                this.resume_orchestration(id, cx)
            }),
        );
    }
    /// A restart pauses every run that was live. Nothing starts until the
    /// user presses Resume on the lead's card.
    pub(super) fn restore_orchestrations(&mut self, cx: &mut Context<Self>) {
        let saved = locked(&self.store).and_then(|store| {
            store
                .orchestration_runs()?
                .into_iter()
                .map(|(lead, run)| Ok((lead, run, store.agent_settings(lead)?.unwrap_or_default())))
                .collect::<Result<Vec<_>, String>>()
        });
        let saved = match saved {
            Ok(saved) => saved,
            Err(error) => {
                self.error = Some(format!("Orchestration history: {error}"));
                return;
            }
        };
        for (lead, mut run, settings) in saved {
            if !self.session_summaries.contains_key(&lead) || !run.live() {
                continue;
            }
            run.hydrate();
            self.orchestrations
                .insert(lead, Live::new(run, worker_base(settings)));
            self.save_orchestration(lead, cx);
            self.publish_orchestration(lead, cx);
        }
    }
    pub(super) fn in_live_orchestration(&self, id: i64) -> bool {
        self.orchestrations.iter().any(|(lead, live)| {
            live.run.live() && (*lead == id || live.run.task_of_session(id).is_some())
        })
    }
    /// A lead's view may load long after its run was restored, and a lead that
    /// arrives from a closing window needs this window's bridge.
    pub(super) fn orchestration_view_added(&mut self, id: i64, cx: &mut Context<Self>) {
        if self
            .orchestrations
            .get(&id)
            .is_some_and(|live| live.run.live())
        {
            self.grant_control(id, cx);
            self.publish_orchestration(id, cx);
        }
    }
    fn grant_control(&self, lead: i64, cx: &mut Context<Self>) {
        if let (Some(bridge), Some(view)) = (&self.control_bridge, self.sessions.get(&lead)) {
            let environment = bridge.control_environment(lead);
            view.update(cx, |v, _| v.set_control_environment(environment));
        }
    }
    pub(super) fn resume_orchestration(&mut self, lead: i64, cx: &mut Context<Self>) {
        let Some(view) = self.sessions.get(&lead).cloned() else {
            return;
        };
        if view.read(cx).external_submission_pending() {
            self.error =
                Some("Wait for the lead's interrupted turn to finish before resuming.".into());
            cx.notify();
            return;
        }
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        if let Err(error) = live.run.resume() {
            self.error = Some(error);
            cx.notify();
            return;
        }
        self.grant_control(lead, cx);
        self.schedule_orchestration(lead, cx);
    }
    /// Writes never overlap, and the newest state always lands last. If it
    /// can't be saved a restart would lose it, so the run stops here instead.
    fn save_orchestration(&mut self, lead: i64, cx: &mut Context<Self>) {
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        let state = if live.run.live() {
            serde_json::to_string(&live.run).unwrap_or_default()
        } else {
            String::new()
        };
        if live.saving || live.written.as_ref() == Some(&state) {
            return;
        }
        live.saving = true;
        let store = self.store.clone();
        let saved = state.clone();
        let work = cx.background_executor().spawn(async move {
            locked(&store).and_then(|store| store.save_orchestration_run(lead, &saved))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(live) = this.orchestrations.get_mut(&lead) else {
                    return;
                };
                live.saving = false;
                match result {
                    Ok(()) => {
                        live.written = Some(state);
                        this.save_orchestration(lead, cx);
                    }
                    Err(error) => {
                        let effects = live.run.pause(&format!("Could not save run: {error}"));
                        this.apply_orchestration_effects(lead, effects, cx);
                        this.publish_orchestration(lead, cx);
                    }
                }
            });
        })
        .detach();
    }
    pub(super) fn start_orchestration(&mut self, lead: i64, plan: Plan, cx: &mut Context<Self>) {
        if self
            .orchestrations
            .get(&lead)
            .is_some_and(|live| live.run.live())
        {
            return;
        }
        if let Err(error) = orchestration::validate(&plan) {
            self.error = Some(error);
            cx.notify();
            return;
        }
        let Some(view) = self.sessions.get(&lead).cloned() else {
            return;
        };
        let conversation = view.read(cx);
        if conversation.busy {
            return;
        }
        let cwd = conversation
            .settings
            .worktree_cwd
            .clone()
            .unwrap_or_else(|| conversation.summary.cwd.clone());
        if self
            .orchestrations
            .values()
            .any(|live| live.run.live() && live.run.cwd == cwd)
        {
            self.error = Some("An orchestration is already using this checkout.".into());
            cx.notify();
            return;
        }
        let settings = worker_base(conversation.settings.clone());
        let provider = conversation.summary.provider.clone();
        let request = conversation.last_user_text(cx);
        let profiles = conversation.orchestration_profiles(cx);
        // Plans may name pairs the catalog hasn't confirmed yet.
        let mut allowed: Vec<Choice> = Vec::new();
        for task in &plan.tasks {
            if let (Some(harness), Some(model)) = (&task.harness, &task.model) {
                allowed.push(Choice {
                    harness: harness.clone(),
                    model: model.clone(),
                    name: model.clone(),
                });
            }
        }
        let run = Run::new(plan, cwd, provider, allowed);
        let first_turn = orchestration::approved_prompt(&request, &run);
        let mut live = Live::new(run, settings);
        live.lead_busy = true;
        self.orchestrations.insert(lead, live);
        self.grant_control(lead, cx);
        self.schedule_orchestration(lead, cx);
        view.update(cx, |v, cx| v.send_coordinator_report(first_turn, cx));
        let work = cx
            .background_executor()
            .spawn(async move { orchestration::choices(profiles) });
        cx.spawn(async move |this, cx| {
            let catalog = work.await;
            let _ = this.update(cx, |this, _| {
                if let Some(live) = this.orchestrations.get_mut(&lead) {
                    for choice in catalog {
                        match live.run.allowed.iter_mut().find(|known| {
                            known.harness == choice.harness && known.model == choice.model
                        }) {
                            Some(known) => known.name = choice.name,
                            None => live.run.allowed.push(choice),
                        }
                    }
                }
            });
        })
        .detach();
    }
    pub(super) fn stop_orchestration(&mut self, lead: i64, cx: &mut Context<Self>) {
        if let Some(live) = self.orchestrations.get_mut(&lead) {
            let effects = live.run.stop();
            self.apply_orchestration_effects(lead, effects, cx);
        }
        self.schedule_orchestration(lead, cx);
    }
    fn worker_view(&self, lead: i64, task: &str) -> Option<Entity<Conversation>> {
        let id = self.orchestrations.get(&lead)?.run.task(task)?.session?;
        self.sessions.get(&id).cloned()
    }
    fn apply_orchestration_effects(
        &mut self,
        lead: i64,
        effects: Vec<Effect>,
        cx: &mut Context<Self>,
    ) {
        for effect in effects {
            match effect {
                Effect::StopLead => {
                    if let Some(view) = self.sessions.get(&lead) {
                        view.update(cx, |v, cx| v.stop_if_busy(cx));
                    }
                }
                Effect::Stop(task) => {
                    if let Some(view) = self.worker_view(lead, &task) {
                        view.update(cx, |v, cx| v.stop_if_busy(cx));
                    } else if let Some(live) = self.orchestrations.get_mut(&lead) {
                        // No session yet: nothing will ever report it stopped.
                        live.run.settle(&task, Outcome::Failed, "", None);
                    }
                }
                Effect::Steer { task, text } => {
                    if let Some(view) = self.worker_view(lead, &task) {
                        view.update(cx, |v, cx| v.steer_worker(text, cx));
                    }
                }
                Effect::Approve {
                    task,
                    request,
                    allow,
                } => {
                    if let Some(view) = self.worker_view(lead, &task) {
                        let decision = if allow {
                            Decision::Allow
                        } else {
                            Decision::Deny
                        };
                        view.update(cx, |v, cx| {
                            v.decide_notification_request(&request, decision, cx)
                        });
                    }
                }
                Effect::Answer {
                    task,
                    request,
                    answers,
                } => {
                    if let Some(view) = self.worker_view(lead, &task) {
                        let answers =
                            answers.and_then(|answers| serde_json::from_value(answers).ok());
                        view.update(cx, |v, cx| v.answer_pending_question(&request, answers, cx));
                    }
                }
            }
        }
    }
    fn orchestration_needs(&self, lead: i64, cx: &App) -> Needs {
        let Some(live) = self.orchestrations.get(&lead) else {
            return Needs::new();
        };
        live.run
            .tasks
            .iter()
            .filter(|task| task.status == Status::Running)
            .filter_map(|task| {
                let view = self.sessions.get(&task.session?)?;
                Some((task.id.clone(), view.read(cx).pending_input(cx)?))
            })
            .collect()
    }
    pub(super) fn handle_control_call(&mut self, call: Call, cx: &mut Context<Self>) {
        let lead = call.session;
        if call.request_id.is_empty()
            || !call
                .request_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            let _ = call.reply.send(Err(
                "request ID must use letters, digits, underscores or hyphens".into(),
            ));
            return;
        }
        let needs = self.orchestration_needs(lead, cx);
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            let _ = call
                .reply
                .send(Err("No orchestration run was found for this lead".into()));
            return;
        };
        if call.action == "wait" {
            let seconds = match run::wait_seconds(&call.input) {
                Ok(seconds) => seconds,
                Err(error) => {
                    let _ = call.reply.send(Err(error));
                    return;
                }
            };
            let view = live.run.view(&needs);
            if seconds == 0 || !live.run.should_wait(&needs) {
                let _ = call.reply.send(Ok(view));
                return;
            }
            let id = live.next_waiter;
            live.next_waiter += 1;
            live.waiters.push(Waiter {
                id,
                baseline: view.to_string(),
                reply: call.reply,
            });
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(seconds))
                    .await;
                let _ = this.update(cx, |this, cx| this.finish_orchestration_wait(lead, id, cx));
            })
            .detach();
            return;
        }
        if call.action == "steer"
            && let Some(task) = call.input["taskId"]
                .as_str()
                .and_then(|id| live.run.task(id))
        {
            let kind = Kind::from_id(task.harness.as_deref().unwrap_or(&live.run.provider));
            if !kind.can_steer() {
                let _ = call.reply.send(Err(format!(
                    "{} cannot take guidance mid-turn. Wait for the turn to finish, then use message.",
                    kind.label()
                )));
                return;
            }
        }
        if call.action == "review" && !live.run.answered(&call.request_id) {
            self.review_orchestration_task(lead, call, cx);
            return;
        }
        match live
            .run
            .control(&call.request_id, &call.action, &call.input, &needs)
        {
            Ok(reply) if call.action == "finish" => {
                self.finish_orchestration_run(lead, reply.result, call.reply, cx);
            }
            Ok(reply) => {
                self.apply_orchestration_effects(lead, reply.effects, cx);
                let _ = call.reply.send(Ok(reply.result));
            }
            Err(error) => {
                let _ = call.reply.send(Err(error));
            }
        }
        self.schedule_orchestration(lead, cx);
    }
    /// `review` merges the worker's changes, so it runs off the main thread
    /// and only then accepts. If the merge can't happen the task stays
    /// reviewable and its worktree is kept.
    fn review_orchestration_task(&mut self, lead: i64, call: Call, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        let task = match live.run.check_review(&call.input) {
            Ok(task) => task,
            Err(error) => {
                let _ = call.reply.send(Err(error));
                return;
            }
        };
        if !live.integrating.insert(task.id.clone()) {
            let _ = call.reply.send(Err(
                "This worker's changes are still being merged; retry with the same request ID."
                    .into(),
            ));
            return;
        }
        let cwd = live.run.cwd.clone();
        let reviewing = task.id.clone();
        let work = cx.background_executor().spawn(async move {
            let Some(workspace) = &task.workspace else {
                return Ok((task.id, None));
            };
            worktree::integrate(std::path::Path::new(&cwd), workspace, &task.id, &task.files)?;
            let cleaned = remove_checkout(&store, &cwd, workspace, &task.id);
            Ok::<_, String>((task.id, Some(cleaned)))
        });
        cx.spawn(async move |this, cx| {
            let merged = work.await;
            let _ = this.update(cx, |this, cx| {
                let needs = this.orchestration_needs(lead, cx);
                let Some(live) = this.orchestrations.get_mut(&lead) else {
                    return;
                };
                live.integrating.remove(&reviewing);
                let (id, cleaned) = match merged {
                    Ok(merged) => merged,
                    Err(error) => {
                        let _ = call.reply.send(Err(error));
                        return;
                    }
                };
                let result = live
                    .run
                    .control(&call.request_id, "review", &call.input, &needs)
                    .map(|reply| reply.result);
                let result = result.map(|mut result| {
                    result["integrated"] = cleaned.is_some().into();
                    match cleaned {
                        Some(Ok(detached)) => {
                            result["cleaned"] = true.into();
                            if let Some(live) = this.orchestrations.get_mut(&lead) {
                                live.run.set_workspace(&id, None);
                            }
                            this.apply_detached(detached, cx);
                        }
                        Some(Err(error)) => {
                            result["cleaned"] = false.into();
                            result["cleanupError"] = error.into();
                        }
                        None => result["cleaned"] = true.into(),
                    }
                    result
                });
                let _ = call.reply.send(result);
                this.schedule_orchestration(lead, cx);
            });
        })
        .detach();
    }
    fn apply_detached(&mut self, detached: Detached, cx: &mut Context<Self>) {
        for (summary, settings) in detached {
            self.session_summaries.insert(summary.id, summary.clone());
            self.session_worktrees
                .insert(summary.id, settings.worktree_cwd.clone());
            if let Some(view) = self.sessions.get(&summary.id) {
                view.update(cx, |v, cx| v.worktree_deleted(summary, settings, cx));
            }
        }
    }
    /// Accepted work leaves with the run. A checkout that never changed goes
    /// too; one with changes nobody reviewed stays, and the lead hears where.
    fn finish_orchestration_run(
        &mut self,
        lead: i64,
        mut result: Value,
        reply: std::sync::mpsc::Sender<Result<Value, String>>,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        let cwd = live.run.cwd.clone();
        let retained: Vec<_> = live
            .run
            .tasks
            .iter()
            .filter_map(|task| Some((task.id.clone(), task.accepted, task.workspace.clone()?)))
            .collect();
        let work = cx.background_executor().spawn(async move {
            let mut removed = Vec::new();
            let mut pending = Vec::new();
            for (task, accepted, workspace) in retained {
                let safe = accepted || worktree::unchanged(&workspace, &task).unwrap_or(false);
                match safe.then(|| remove_checkout(&store, &cwd, &workspace, &task)) {
                    Some(Ok(detached)) => removed.push((task, detached)),
                    _ => pending.push(workspace.path),
                }
            }
            (removed, pending)
        });
        cx.spawn(async move |this, cx| {
            let (removed, pending) = work.await;
            let _ = this.update(cx, |this, cx| {
                for (task, detached) in removed {
                    if let Some(live) = this.orchestrations.get_mut(&lead) {
                        live.run.set_workspace(&task, None);
                    }
                    this.apply_detached(detached, cx);
                }
                if !pending.is_empty() {
                    result["cleanupPending"] = pending.into();
                }
                let _ = reply.send(Ok(result));
                this.schedule_orchestration(lead, cx);
            });
        })
        .detach();
    }
    /// Failed or cancelled work with nothing to show loses its checkout.
    fn sweep_orchestration_checkouts(&mut self, lead: i64, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        let cwd = live.run.cwd.clone();
        for (task, workspace) in live.run.to_sweep() {
            let (store, cwd) = (store.clone(), cwd.clone());
            let work = cx.background_executor().spawn(async move {
                worktree::unchanged(&workspace, &task)?
                    .then(|| remove_checkout(&store, &cwd, &workspace, &task))
                    .transpose()
                    .map(|detached| (task, detached))
            });
            cx.spawn(async move |this, cx| {
                if let Ok((task, Some(detached))) = work.await {
                    let _ = this.update(cx, |this, cx| {
                        if let Some(live) = this.orchestrations.get_mut(&lead) {
                            live.run.set_workspace(&task, None);
                        }
                        this.apply_detached(detached, cx);
                    });
                }
            })
            .detach();
        }
    }
    fn finish_orchestration_wait(&mut self, lead: i64, id: u64, cx: &mut Context<Self>) {
        let needs = self.orchestration_needs(lead, cx);
        if let Some(live) = self.orchestrations.get_mut(&lead)
            && let Some(ix) = live.waiters.iter().position(|waiter| waiter.id == id)
        {
            let waiter = live.waiters.remove(ix);
            let _ = waiter.reply.send(Ok(live.run.view(&needs)));
        }
    }
    /// Wakes every `wait` whose view changed, including a worker that became
    /// blocked, which changes no run state of its own.
    fn answer_orchestration_waits(&mut self, lead: i64, cx: &App) {
        let needs = self.orchestration_needs(lead, cx);
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        if live.waiters.is_empty() {
            return;
        }
        let view = live.run.view(&needs);
        let current = view.to_string();
        let (changed, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut live.waiters)
            .into_iter()
            .partition(|waiter| waiter.baseline != current);
        live.waiters = waiting;
        for waiter in changed {
            let _ = waiter.reply.send(Ok(view.clone()));
        }
    }
    pub(super) fn orchestration_session_changed(&mut self, id: i64, cx: &mut Context<Self>) {
        // A held worker hasn't finished; its outcome comes after Resume.
        let held = self.session_held(id, self.sessions.get(&id).map(|v| v.read(cx)), cx);
        let leads: Vec<_> = self
            .orchestrations
            .iter()
            .filter(|(lead, live)| **lead == id || live.run.task_of_session(id).is_some())
            .map(|(lead, _)| *lead)
            .collect();
        for lead in leads {
            let Some(view) = self.sessions.get(&id).cloned() else {
                continue;
            };
            let view = view.read(cx);
            let idle = !view.external_submission_pending();
            let (outcome, report) = view.external_outcome(cx);
            let success = outcome.succeeded();
            let Some(live) = self.orchestrations.get_mut(&lead) else {
                continue;
            };
            if id == lead {
                let ended = live.lead_busy && idle && !held;
                live.lead_busy = !idle;
                if ended && !success && live.run.status == RunStatus::Active {
                    let effects = live.run.pause(
                        "The lead was interrupted. Its agents were stopped; review and resume the run.",
                    );
                    self.apply_orchestration_effects(lead, effects, cx);
                }
            } else if idle
                && !held
                && let Some(task) = live.run.task_of_session(id).map(|task| task.id.clone())
            {
                let outcome = if success {
                    Outcome::Completed
                } else {
                    Outcome::Failed
                };
                let error = (!success).then(|| report.clone());
                live.run.settle(&task, outcome, &report, error);
                if success {
                    self.check_worker_changes(lead, task, cx);
                }
            }
            self.schedule_orchestration(lead, cx);
        }
    }
    /// A worker can end its turn without error and still have done nothing,
    /// such as when its writes were refused. Its worktree says which.
    fn check_worker_changes(&mut self, lead: i64, task: String, cx: &mut Context<Self>) {
        let workspace = self.orchestrations.get(&lead).and_then(|live| {
            live.run
                .tasks
                .iter()
                .find(|entry| entry.id == task)
                .and_then(|entry| entry.workspace.clone())
        });
        let Some(workspace) = workspace else {
            return;
        };
        let id = task.clone();
        let work = cx
            .background_executor()
            .spawn(async move { worktree::unchanged(&workspace, &id) });
        cx.spawn(async move |this, cx| {
            if !work.await.unwrap_or(false) {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if let Some(live) = this.orchestrations.get_mut(&lead) {
                    live.run.mark_no_changes(&task);
                    this.save_orchestration(lead, cx);
                    this.publish_orchestration(lead, cx);
                }
            });
        })
        .detach();
    }
    fn publish_orchestration(&mut self, lead: i64, cx: &mut Context<Self>) {
        let Some(live) = self.orchestrations.get(&lead) else {
            return;
        };
        let mut summary = live.run.summary();
        // A task with no model of its own runs the lead's.
        for task in &mut summary.tasks {
            if task.model.is_none() && task.provider == live.run.provider {
                task.model = live.settings.model.clone();
            }
        }
        let progress = match &live.run.error {
            Some(error) if live.run.status == RunStatus::Paused => {
                format!("{}\n{error}", live.run.progress())
            }
            _ => live.run.progress(),
        };
        let open = live.run.live();
        let paused = live.run.status == RunStatus::Paused;
        if self.orchestration_summaries.get(&lead) != Some(&summary) {
            let store = self.store.clone();
            let saved = summary.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = locked(&store).and_then(|s| s.save_orchestration_summary(lead, &saved));
                })
                .detach();
            self.orchestration_summaries.insert(lead, summary);
            self.invalidate_chrome(cx);
        }
        if let Some(view) = self.sessions.get(&lead) {
            view.update(cx, |v, cx| {
                v.set_orchestration_paused(paused, cx);
                v.set_orchestration_progress(open.then_some(progress), cx)
            });
        }
    }
    fn close_orchestration(&mut self, lead: i64, cx: &mut Context<Self>) {
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        if live.closed || live.run.live() {
            return;
        }
        live.closed = true;
        if let Some(view) = self.sessions.get(&lead) {
            view.update(cx, |v, _| {
                v.set_control_environment(Default::default());
                v.set_orchestration_plan(None);
            });
        }
    }
    /// The idle lead hears finished results and blocked workers.
    fn wake_orchestration_lead(&mut self, lead: i64, cx: &mut Context<Self>) {
        let needs = self.orchestration_needs(lead, cx);
        let Some(view) = self.sessions.get(&lead).cloned() else {
            return;
        };
        if view.read(cx).external_submission_pending() || view.read(cx).has_follow_ups() {
            return;
        }
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        match live.run.wake(&needs, &mut live.announced) {
            Wake::Nothing => (),
            Wake::Send(body) => {
                live.lead_busy = true;
                view.update(cx, |v, cx| v.send_coordinator_report(body, cx));
            }
            Wake::Paused(effects) => self.apply_orchestration_effects(lead, effects, cx),
        }
    }
    pub(super) fn schedule_orchestration(&mut self, lead: i64, cx: &mut Context<Self>) {
        // Nothing is dispatched while held; Resume schedules every run again.
        // The card still locks: this run already holds the plan it will use.
        if crate::hold::active(cx) {
            if self.orchestrations.contains_key(&lead)
                && let Some(view) = self.sessions.get(&lead)
            {
                view.update(cx, |v, cx| {
                    if v.orchestration_progress.is_none() {
                        v.set_orchestration_progress(Some("Waiting for Resume".into()), cx);
                    }
                });
            }
            return;
        }
        let Some(live) = self.orchestrations.get_mut(&lead) else {
            return;
        };
        let reports = |run: &Run, task: &run::RunTask| {
            task.depends_on
                .iter()
                .filter_map(|id| run.task(id))
                .map(|dependency| format!("{}: {}", dependency.title, dependency.result))
                .collect::<Vec<_>>()
                .join("\n\n")
        };
        let started = live.run.dispatch();
        let mut followups = Vec::new();
        let mut jobs = Vec::new();
        for id in started {
            let Some(task) = live.run.task(&id) else {
                continue;
            };
            let reports = reports(&live.run, task);
            // A worker that never started has nothing to recover.
            let text = task
                .recovery_prompt
                .as_ref()
                .filter(|_| task.session.is_some())
                .unwrap_or(&task.prompt);
            let mut prompt = orchestration::worker_prompt(text, &task.files);
            if !reports.is_empty() {
                prompt = format!("{prompt}\n\nDependency reports:\n{reports}");
            }
            if let Some(session) = task.session {
                followups.push((id.clone(), session, prompt));
                continue;
            }
            let planned = orchestration::Task {
                id: task.id.clone(),
                title: task.title.clone(),
                prompt: task.prompt.clone(),
                files: task.files.clone(),
                depends_on: task.depends_on.clone(),
                harness: task.harness.clone(),
                model: task.model.clone(),
                model_settings: task.model_settings.clone(),
            };
            jobs.push(Launch {
                task: task.id.clone(),
                prompt,
                title: task.title.clone(),
                files: task.files.clone(),
                kind: planned.kind(&live.run.provider),
                planned,
                cwd: live.run.cwd.clone(),
                lead_provider: live.run.provider.clone(),
                settings: live.settings.clone(),
            });
        }
        for (task, session, prompt) in followups {
            match self.ensure_session(session, cx) {
                Some(view) => view.update(cx, |v, cx| v.send_worker_turn(prompt, cx)),
                None => {
                    if let Some(live) = self.orchestrations.get_mut(&lead) {
                        let error =
                            "This worker's session is gone. Cancel the task or delegate it again.";
                        live.run
                            .settle(&task, Outcome::Failed, "", Some(error.to_owned()));
                    }
                }
            }
        }
        for job in jobs {
            self.launch_orchestration_worker(lead, job, cx);
        }
        self.sweep_orchestration_checkouts(lead, cx);
        self.save_orchestration(lead, cx);
        self.publish_orchestration(lead, cx);
        self.answer_orchestration_waits(lead, cx);
        self.close_orchestration(lead, cx);
        self.wake_orchestration_lead(lead, cx);
    }
    fn launch_orchestration_worker(&mut self, lead: i64, job: Launch, cx: &mut Context<Self>) {
        let Launch {
            task: task_id,
            prompt,
            title,
            files,
            planned,
            kind,
            cwd,
            lead_provider,
            mut settings,
        } = job;
        let store = self.store.clone();
        let checkout_task = task_id.clone();
        let project = self.sessions[&lead].read(cx).summary.cwd.clone();
        if kind.id() != lead_provider {
            settings.account = crate::accounts::get(cx)
                .map(|center| center.read(cx).selected(kind, &project))
                .unwrap_or_default();
        }
        let work = cx.background_executor().spawn(async move {
            let root = std::path::Path::new(&cwd)
                .canonicalize()
                .map_err(|e| e.to_string())?;
            // Existing symlink parents must not redirect an assignment outside the checkout.
            for file in &files {
                let mut path = root.join(file);
                while !path.exists() {
                    if !path.pop() {
                        break;
                    }
                }
                if !path
                    .canonicalize()
                    .map_err(|e| e.to_string())?
                    .starts_with(&root)
                {
                    return Err(format!("Assignment scope escapes the checkout: {file}"));
                }
            }
            if planned.harness.is_some() && provider::resolve(kind).is_none() {
                return Err(orchestration::UNAVAILABLE.to_owned());
            }
            let models = if orchestration::needs_catalog(&planned, &lead_provider) {
                catalog::models_for(kind, &settings.account)?
            } else {
                catalog::cached_models_for(kind, &settings.account).unwrap_or_default()
            };
            let mut settings =
                orchestration::worker_settings(&planned, &lead_provider, settings, kind, &models)?;
            let workspace = worktree::prepare(&root, &checkout_task)?;
            let store = locked(&store)?;
            let mut summary = store.create(kind.id(), &project)?;
            summary.title = format!("Agent · {title}");
            store.title(summary.id, &summary.title)?;
            settings.worktree_cwd = Some(
                workspace
                    .as_ref()
                    .map_or(cwd, |workspace| workspace.path.clone()),
            );
            store.save_agent_settings(summary.id, &settings)?;
            Ok::<_, String>((summary, settings, workspace))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((summary, settings, workspace)) => {
                        let id = summary.id;
                        this.add(summary, cx);
                        // A worker joins the session tree under its lead; the
                        // lead's run supervises it, so it never wakes the lead.
                        this.child_link(
                            lead,
                            id,
                            gespan_core::orchestrator::tree::Origin::Orchestration,
                            cx,
                        );
                        let start = this.orchestrations.get(&lead).is_some_and(|live| {
                            live.run.status == RunStatus::Active
                                && live
                                    .run
                                    .task(&task_id)
                                    .is_some_and(|task| task.status == Status::Running)
                        });
                        if let Some(live) = this.orchestrations.get_mut(&lead) {
                            live.run.set_session(&task_id, id);
                            live.run.set_workspace(&task_id, workspace);
                        }
                        if start {
                            this.sessions[&id]
                                .update(cx, |v, cx| v.install_transfer(settings, Some(prompt), cx));
                        } else if let Some(live) = this.orchestrations.get_mut(&lead) {
                            // Stopped while it was being created.
                            live.run.settle(&task_id, Outcome::Failed, "", None);
                        }
                    }
                    Err(error) => {
                        if let Some(live) = this.orchestrations.get_mut(&lead) {
                            live.run.settle(&task_id, Outcome::Failed, "", Some(error));
                        }
                    }
                }
                this.invalidate_chrome(cx);
                this.schedule_orchestration(lead, cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::orchestration::Task;
    use gpui::TestAppContext;
    use serde_json::json;
    #[gpui::test]
    fn the_sidebar_lists_each_tasks_own_harness_and_model(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&lead].update(cx, |v, cx| {
                    v.install_transfer(
                        Settings {
                            model: Some("lead-model".into()),
                            ..Settings::default()
                        },
                        None,
                        cx,
                    )
                });
                let task = |id: &str, file: &str| Task {
                    id: id.into(),
                    title: id.into(),
                    prompt: "Work".into(),
                    files: vec![file.into()],
                    depends_on: Vec::new(),
                    harness: None,
                    model: None,
                    model_settings: Default::default(),
                };
                let mut own = task("own", "src");
                own.harness = Some("codex".into());
                own.model = Some("gpt-6".into());
                shell.start_orchestration(
                    lead,
                    Plan {
                        title: "Review".into(),
                        summary: String::new(),
                        tasks: vec![own, task("inherits", "docs")],
                        max_workers: orchestration::MAX_WORKERS,
                    },
                    cx,
                );
                let provider = shell.sessions[&lead].read(cx).summary.provider.clone();
                let tasks = &shell.orchestration_summaries[&lead].tasks;
                assert_eq!(tasks[0].provider, "codex");
                assert_eq!(tasks[0].model.as_deref(), Some("gpt-6"));
                assert_eq!(tasks[1].provider, provider);
                assert_eq!(tasks[1].model.as_deref(), Some("lead-model"));
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }
    fn control(
        lead: i64,
        request: &str,
        action: &str,
        input: Value,
    ) -> (Call, std::sync::mpsc::Receiver<Result<Value, String>>) {
        let (reply, result) = std::sync::mpsc::channel();
        (
            Call {
                session: lead,
                request_id: request.into(),
                action: action.into(),
                input,
                reply,
            },
            result,
        )
    }
    fn start_one(shell: &mut Shell, lead: i64, cx: &mut Context<Shell>) {
        shell.sessions[&lead].update(cx, |v, cx| {
            v.install_transfer(Settings::default(), None, cx)
        });
        shell.start_orchestration(
            lead,
            Plan {
                title: "Review".into(),
                summary: String::new(),
                tasks: vec![Task {
                    id: "a".into(),
                    title: "A".into(),
                    prompt: "Work".into(),
                    files: vec!["src".into()],
                    depends_on: Vec::new(),
                    harness: None,
                    model: None,
                    model_settings: Default::default(),
                }],
                max_workers: 1,
            },
            cx,
        );
    }
    fn repository() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .current_dir(dir.path())
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-b", "main"]);
        git(&["config", "user.email", "fixture@example.invalid"]);
        git(&["config", "user.name", "Fixture"]);
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/a.txt"), "a\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-m", "Initial"]);
        let root = dir.path().to_string_lossy().into_owned();
        (dir, root)
    }
    /// A run in `root` whose one task finished in `workspace`.
    fn completed_run(shell: &mut Shell, lead: i64, root: &str, workspace: &Workspace, task: &str) {
        let mut run = Run::new(
            Plan {
                title: "Review".into(),
                summary: String::new(),
                tasks: vec![Task {
                    id: "a".into(),
                    title: "A".into(),
                    prompt: "Work".into(),
                    files: vec!["src".into()],
                    depends_on: Vec::new(),
                    harness: None,
                    model: None,
                    model_settings: Default::default(),
                }],
                max_workers: 1,
            },
            root.to_owned(),
            "claude".into(),
            Vec::new(),
        );
        run.tasks[0].id = task.to_owned();
        run.dispatch();
        run.set_workspace(task, Some(workspace.clone()));
        run.settle(task, Outcome::Completed, "Done", None);
        shell
            .orchestrations
            .insert(lead, Live::new(run, Settings::default()));
    }
    #[gpui::test]
    fn review_merges_the_workers_changes_and_removes_its_worktree(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        let (_dir, root) = repository();
        let workspace = worktree::prepare(std::path::Path::new(&root), "t1")
            .unwrap()
            .unwrap();
        std::fs::write(
            std::path::Path::new(&workspace.path).join("src/a.txt"),
            "worker\n",
        )
        .unwrap();
        let result = window
            .update(cx, |shell, _, cx| {
                completed_run(shell, lead, &root, &workspace, "t1");
                let (call, result) = control(lead, "r1", "review", json!({"taskId":"t1"}));
                shell.handle_control_call(call, cx);
                result
            })
            .unwrap();
        cx.run_until_parked();
        let reply = result.try_recv().unwrap().unwrap();
        assert_eq!(reply["integrated"], true, "{reply}");
        assert_eq!(reply["cleaned"], true, "{reply}");
        assert_eq!(
            // Git may check this out with CRLF on Windows.
            std::fs::read_to_string(std::path::Path::new(&root).join("src/a.txt"))
                .unwrap()
                .replace("\r\n", "\n"),
            "worker\n"
        );
        assert!(!std::path::Path::new(&workspace.path).exists());
        window
            .update(cx, |shell, _, _| {
                let task = &shell.orchestrations[&lead].run.tasks[0];
                assert!(task.accepted);
                assert_eq!(task.workspace, None);
            })
            .unwrap();
    }
    #[gpui::test]
    fn a_review_that_cannot_merge_keeps_the_worktree_and_stays_reviewable(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        let (_dir, root) = repository();
        let workspace = worktree::prepare(std::path::Path::new(&root), "t1")
            .unwrap()
            .unwrap();
        std::fs::write(
            std::path::Path::new(&workspace.path).join("src/a.txt"),
            "worker\n",
        )
        .unwrap();
        std::fs::write(std::path::Path::new(&root).join("src/a.txt"), "lead\n").unwrap();
        let result = window
            .update(cx, |shell, _, cx| {
                completed_run(shell, lead, &root, &workspace, "t1");
                let (call, result) = control(lead, "r1", "review", json!({"taskId":"t1"}));
                shell.handle_control_call(call, cx);
                result
            })
            .unwrap();
        cx.run_until_parked();
        let error = result.try_recv().unwrap().unwrap_err();
        assert!(error.contains("the lead checkout changed"), "{error}");
        assert!(std::path::Path::new(&workspace.path).exists());
        window
            .update(cx, |shell, _, _| {
                let live = &shell.orchestrations[&lead];
                assert!(!live.run.tasks[0].accepted);
                assert!(live.integrating.is_empty(), "a retry may try again");
                assert!(live.run.requests.is_empty());
            })
            .unwrap();
    }
    #[gpui::test]
    fn stopping_keeps_a_changed_worktree_and_removes_a_clean_one(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        let (_dir, root) = repository();
        let project = std::path::Path::new(&root);
        let changed = worktree::prepare(project, "t1").unwrap().unwrap();
        let clean = worktree::prepare(project, "t2").unwrap().unwrap();
        std::fs::write(std::path::Path::new(&changed.path).join("src/a.txt"), "w\n").unwrap();
        window
            .update(cx, |shell, _, cx| {
                completed_run(shell, lead, &root, &changed, "t1");
                let live = shell.orchestrations.get_mut(&lead).unwrap();
                let mut second = live.run.tasks[0].clone();
                second.id = "t2".into();
                second.workspace = Some(clean.clone());
                live.run.tasks.push(second);
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(
            std::path::Path::new(&changed.path).exists(),
            "Nobody reviewed these changes"
        );
        assert!(!std::path::Path::new(&clean.path).exists());
        window
            .update(cx, |shell, _, _| {
                let tasks = &shell.orchestrations[&lead].run.tasks;
                assert!(tasks[0].workspace.is_some());
                assert_eq!(tasks[1].workspace, None);
            })
            .unwrap();
    }
    #[gpui::test]
    fn a_saved_run_pauses_on_restart_and_resumes_on_the_users_word(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                start_one(shell, lead, cx);
                let live = shell.orchestrations.get_mut(&lead).unwrap();
                let state = serde_json::to_string(&live.run).unwrap();
                shell.orchestrations.clear();
                locked(&shell.store)
                    .unwrap()
                    .save_orchestration_run(lead, &state)
                    .unwrap();
                shell.restore_orchestrations(cx);
                let run = &shell.orchestrations[&lead].run;
                assert_eq!(run.status, RunStatus::Paused);
                assert_eq!(run.tasks[0].status, Status::Interrupted);
                assert!(shell.orchestration_summaries[&lead].paused);
                assert!(
                    shell.in_live_orchestration(lead),
                    "the lead must not continue on its own after the restart"
                );
                assert!(!shell.in_live_orchestration(lead + 1000));
                let view = shell.sessions[&lead].read(cx);
                assert!(
                    view.orchestration_progress
                        .as_deref()
                        .unwrap()
                        .contains("Resume")
                );
                shell.sessions[&lead].update(cx, |v, _| v.busy = false);
                shell.resume_orchestration(lead, cx);
                let run = &shell.orchestrations[&lead].run;
                assert_eq!(run.status, RunStatus::Active);
                assert_eq!(run.tasks[0].status, Status::Running, "nothing else held it");
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }
    #[gpui::test]
    fn an_ended_run_is_not_restored(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                start_one(shell, lead, cx);
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |shell, _, cx| {
                shell.orchestrations.clear();
                shell.restore_orchestrations(cx);
                assert!(shell.orchestrations.is_empty());
            })
            .unwrap();
    }
    #[gpui::test]
    fn a_session_without_a_run_has_no_control(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                let (call, result) = control(lead, "r1", "list", json!({}));
                shell.handle_control_call(call, cx);
                let error = result.try_recv().unwrap().unwrap_err();
                assert!(error.contains("No orchestration run"), "{error}");
            })
            .unwrap();
    }
    #[gpui::test]
    fn the_lead_lists_and_cancels_through_control(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                start_one(shell, lead, cx);
                let (call, result) = control(lead, "r1", "list", json!({}));
                shell.handle_control_call(call, cx);
                let listed = result.try_recv().unwrap().unwrap();
                assert_eq!(listed["run"]["tasks"][0]["status"], "running");
                let task = listed["run"]["tasks"][0]["id"].clone();
                let (call, result) = control(lead, "r2", "cancel", json!({"taskId":task}));
                shell.handle_control_call(call, cx);
                assert_eq!(result.try_recv().unwrap().unwrap()["cancelled"], true);
                let (call, result) = control(lead, "bad/id", "list", json!({}));
                shell.handle_control_call(call, cx);
                assert!(result.try_recv().unwrap().is_err());
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }
    #[gpui::test]
    fn wait_parks_until_the_run_changes(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        let result = window
            .update(cx, |shell, _, cx| {
                start_one(shell, lead, cx);
                let (call, result) = control(lead, "r1", "wait", json!({"timeoutSeconds":20}));
                shell.handle_control_call(call, cx);
                assert!(result.try_recv().is_err(), "nothing changed yet");
                let needs = shell.orchestration_needs(lead, cx);
                let live = shell.orchestrations.get_mut(&lead).unwrap();
                let task = live.run.view(&needs)["tasks"][0]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                live.run.settle(&task, Outcome::Completed, "Done", None);
                shell.schedule_orchestration(lead, cx);
                result
            })
            .unwrap();
        let view = result.try_recv().unwrap().unwrap();
        assert_eq!(view["tasks"][0]["status"], "completed");
        window
            .update(cx, |shell, _, cx| {
                // Nothing left to wait for, so the next call returns at once.
                let (call, result) = control(lead, "r2", "wait", json!({"timeoutSeconds":20}));
                shell.handle_control_call(call, cx);
                assert!(result.try_recv().unwrap().is_ok());
                let (call, result) = control(lead, "r3", "wait", json!({"timeoutSeconds":99}));
                shell.handle_control_call(call, cx);
                assert!(result.try_recv().unwrap().is_err());
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }
    #[gpui::test]
    fn a_finished_run_clears_the_card_and_answers_parked_waits(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                start_one(shell, lead, cx);
                shell.sessions[&lead].update(cx, |v, _| {
                    v.set_control_environment(HashMap::from([(
                        gespan_core::pilot::bridge::CONTROL_MARKER.to_owned(),
                        "7".to_owned(),
                    )]))
                });
                let (call, parked) = control(lead, "r1", "wait", json!({"timeoutSeconds":20}));
                shell.handle_control_call(call, cx);
                shell.stop_orchestration(lead, cx);
                assert!(parked.try_recv().unwrap().is_ok());
                let view = shell.sessions[&lead].read(cx);
                assert!(view.orchestration_progress.is_none());
                assert!(!view.has_control_environment());
                assert!(shell.orchestration_summaries[&lead].tasks.len() == 1);
                assert!(!shell.orchestration_summaries[&lead].live);
            })
            .unwrap();
        cx.run_until_parked();
    }
    #[gpui::test]
    fn a_plan_started_on_hold_locks_its_card_and_dispatches_nothing(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&lead].update(cx, |v, cx| {
                    v.install_transfer(Settings::default(), None, cx)
                });
                cx.set_global(crate::hold::Hold(Some(gespan_core::hold::HoldState::new(
                    1,
                ))));
                shell.start_orchestration(
                    lead,
                    Plan {
                        title: "Review".into(),
                        summary: String::new(),
                        tasks: vec![Task {
                            id: "a".into(),
                            title: "A".into(),
                            prompt: "Work".into(),
                            files: vec!["src".into()],
                            depends_on: Vec::new(),
                            harness: None,
                            model: None,
                            model_settings: Default::default(),
                        }],
                        max_workers: 1,
                    },
                    cx,
                );
                let run = &shell.orchestrations.get(&lead).unwrap().run;
                assert!(run.tasks[0].status == Status::Queued);
                assert_eq!(
                    shell.sessions[&lead]
                        .read(cx)
                        .orchestration_progress
                        .as_deref(),
                    Some("Waiting for Resume"),
                    "Edits after this point would not reach the run"
                );
                cx.set_global(crate::hold::Hold(None));
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }
    #[gpui::test]
    fn the_worker_count_chosen_on_the_card_limits_dispatch(cx: &mut TestAppContext) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&lead].update(cx, |v, cx| {
                    v.install_transfer(Settings::default(), None, cx)
                });
                let tasks = ["src", "tests", "docs"]
                    .into_iter()
                    .map(|file| Task {
                        id: file.into(),
                        title: file.into(),
                        prompt: "Work".into(),
                        files: vec![file.into()],
                        depends_on: Vec::new(),
                        harness: None,
                        model: None,
                        model_settings: Default::default(),
                    })
                    .collect();
                shell.start_orchestration(
                    lead,
                    Plan {
                        title: "Review".into(),
                        summary: String::new(),
                        tasks,
                        max_workers: 2,
                    },
                    cx,
                );
                let run = &shell.orchestrations.get(&lead).unwrap().run;
                let starting = run
                    .tasks
                    .iter()
                    .filter(|t| t.status == Status::Running)
                    .count();
                assert_eq!(starting, 2);
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }
    #[gpui::test]
    fn a_leads_workers_join_the_session_tree_under_it(cx: &mut TestAppContext) {
        use gespan_core::orchestrator::tree::{Origin, Wake};
        let (window, _, lead) = crate::shell::tests::window(cx);
        let (_dir, root) = repository();
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&lead].update(cx, |v, cx| {
                    v.summary.cwd = root.clone();
                    v.install_transfer(Settings::default(), None, cx)
                });
                shell.start_orchestration(
                    lead,
                    Plan {
                        title: "One".into(),
                        summary: String::new(),
                        tasks: vec![Task {
                            id: "only".into(),
                            title: "Only".into(),
                            prompt: "Work".into(),
                            files: vec!["src".into()],
                            depends_on: Vec::new(),
                            harness: None,
                            model: None,
                            model_settings: Default::default(),
                        }],
                        max_workers: 1,
                    },
                    cx,
                );
                // Stopped before the worker exists: it is made and linked,
                // but never starts an agent.
                shell.stop_orchestration(lead, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |shell, _, _| {
                let worker = shell.orchestrations[&lead].run.tasks[0]
                    .session
                    .expect("the worker was made");
                let link = shell.session_tree.link(worker).copied().expect("linked");
                assert_eq!((link.parent, link.depth), (lead, 1));
                assert_eq!(
                    (link.origin, link.wake),
                    (Origin::Orchestration, Wake::Never)
                );
                let stored = locked(&shell.store).unwrap().session_links().unwrap();
                assert_eq!(stored.link(worker), Some(&link));
                assert!(
                    shell.orchestration_worker(worker),
                    "still a worker in the UI"
                );
            })
            .unwrap();
    }
    #[gpui::test]
    fn reviewed_dispatch_caps_workers_serializes_scopes_and_stops_before_launch(
        cx: &mut TestAppContext,
    ) {
        let (window, _, lead) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&lead].update(cx, |v, cx| {
                    v.install_transfer(Settings::default(), None, cx)
                });
                let tasks = ["src", "src/main.rs", "tests", "docs", "examples", "scripts"]
                    .into_iter()
                    .enumerate()
                    .map(|(ix, file)| Task {
                        id: format!("task-{ix}"),
                        title: format!("Assignment {ix}"),
                        prompt: "Inspect and report".into(),
                        files: vec![file.into()],
                        depends_on: Vec::new(),
                        harness: None,
                        model: None,
                        model_settings: Default::default(),
                    })
                    .collect();
                shell.start_orchestration(
                    lead,
                    Plan {
                        title: "Review".into(),
                        summary: String::new(),
                        tasks,
                        max_workers: orchestration::MAX_WORKERS,
                    },
                    cx,
                );
                let run = &shell.orchestrations.get(&lead).unwrap().run;
                assert_eq!(
                    run.tasks
                        .iter()
                        .filter(|t| t.status == Status::Running)
                        .count(),
                    4
                );
                assert!(
                    run.tasks[1].status == Status::Queued,
                    "overlapping src/main.rs waits for src"
                );
                shell.stop_orchestration(lead, cx);
                assert!(!shell.orchestrations[&lead].run.live());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |shell, _, cx| {
                assert!(shell.sessions.values().all(|v| !v.read(cx).busy))
            })
            .unwrap();
    }
}
