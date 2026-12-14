//! Flow visits run as background sessions, launched like automation runs.
//! `crate::flows::Host` owns the routing; this is its session driver.
use super::automation_runs::{WorktreeChoice, launch_available, managed_settings};
use super::pilot_flows::PilotFlowEvent;
use super::*;
use crate::flows::{Host, Probe, SessionDriver, Settled, Waiting, fill_worktree};
use gespan_core::flow::{Flow, FlowRun, FlowStore, FlowVisit, LaunchRequest, RunStatus, Runner};

pub(crate) type StoreHandle = Arc<Mutex<FlowStore>>;

const STILL_OPENING: &str = "Flows are still opening";
/// `FlowStore::delete`'s refusal, for a run the store has not seen yet.
const FLOW_ACTIVE: &str = "Flow has an active run";

#[derive(Default)]
pub(super) struct State {
    pub store: Option<StoreHandle>,
    /// Taken while it applies effects, so the driver can borrow the shell.
    pub(super) host: Option<Host>,
    opening: bool,
    writes: Option<gpui::Task<()>>,
    /// Flow sessions whose running turn is waiting for the user's approval.
    pub waiting: HashMap<i64, Waiting>,
    /// The owning Pilot of each active Pilot run, from the run's writes, so
    /// its `Finished` (which names only the run) reaches that Pilot.
    pub pilot_runs: HashMap<String, String>,
    /// Pilot run events not yet handed to the Pilots entity, oldest first.
    pub pilot_events: Vec<(String, super::pilot_flows::PilotFlowEvent)>,
    pub pilot_events_scheduled: bool,
    /// Launches tests hold instead of opening sessions, when set.
    #[cfg(test)]
    pub held_launches: Option<Vec<LaunchRequest>>,
}

impl State {
    /// A Flow turn still in flight; its history must stay loaded to settle.
    pub(super) fn awaits(&self, session: i64) -> bool {
        self.host.as_ref().is_some_and(|host| host.awaits(session))
    }
}

fn now() -> i64 {
    gespan_core::time::now_ms().min(i64::MAX as u64) as i64
}

pub(super) fn store_lock(
    store: &StoreHandle,
) -> Result<std::sync::MutexGuard<'_, FlowStore>, String> {
    store.lock().map_err(|_| "Flows are unavailable".into())
}

struct Driver<'a, 'c> {
    shell: &'a mut Shell,
    cx: &'a mut Context<'c, Shell>,
}

impl SessionDriver for Driver<'_, '_> {
    fn launch(&mut self, request: LaunchRequest) {
        self.shell.launch_flow_visit(request, self.cx);
    }
    fn follow_up(&mut self, session: i64, prompt: String) -> Option<u64> {
        let view = self.shell.sessions.get(&session)?.clone();
        let (before, settings) = {
            let view = view.read(self.cx);
            (view.submission_generation, view.settings.clone())
        };
        view.update(self.cx, |view, cx| view.quick_submit(prompt, settings, cx));
        Some(before)
    }
    fn stop(&mut self, session: i64) {
        if let Some(view) = self.shell.sessions.get(&session) {
            view.update(self.cx, |view, cx| view.stop_if_busy(cx));
        }
    }
    fn persist(&mut self, run: FlowRun, visit: Option<FlowVisit>) {
        // `Persist` precedes every `Finished`, so the owner is known by then.
        if let Some(owner) = run.flow.owner.clone() {
            self.shell
                .flows_state
                .pilot_runs
                .insert(run.id.clone(), owner);
        }
        self.shell.persist_flow_run(run, visit, self.cx);
    }
    fn changed(&mut self, _run_id: &str) {
        self.shell.refresh_flows_view(self.cx);
        self.cx.notify();
    }
    fn visit_finished(&mut self, run: FlowRun, visit: FlowVisit) {
        self.shell
            .pilot_flow_event(PilotFlowEvent::Step { run, visit }, self.cx);
    }
    fn run_finished(&mut self, run_id: &str, status: RunStatus) {
        let run_id = run_id.to_owned();
        if status == RunStatus::Succeeded {
            self.shell.clean_up_after_flow_run(run_id.clone(), self.cx);
        }
        self.shell
            .pilot_flow_event(PilotFlowEvent::Finished { run_id, status }, self.cx);
    }
}

impl Shell {
    pub(super) fn initialize_flows(&mut self, cx: &mut Context<Self>) {
        if self.flows_state.opening || self.flows_state.store.is_some() {
            return;
        }
        self.flows_state.opening = true;
        let store = self.store.clone();
        let work = cx.background_executor().spawn(async move {
            let path = locked(&store)?.database_path().to_path_buf();
            let flows = FlowStore::open(&path)?;
            let active = flows
                .active_runs()?
                .into_iter()
                .map(|run| flows.visits(&run.id).map(|visits| (run, visits)))
                .collect::<Result<Vec<_>, String>>()?;
            Ok::<_, String>((Arc::new(Mutex::new(flows)), active))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.flows_state.opening = false;
                match result {
                    Ok((store, active)) => {
                        if let Some(view) = &this.flows {
                            view.update(cx, |view, cx| view.set_store(store.clone(), cx));
                        }
                        this.flows_state.store = Some(store);
                        this.flows_state.host = Some(Host::new(Runner::new(
                            now,
                            gespan_core::automations::new_id,
                        )));
                        this.with_flow_host(cx, |host, driver| host.recover(driver, active));
                    }
                    Err(error) => {
                        this.error = Some(format!("Could not open Flows: {error}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// Reloads the Flows view after a run changed or a write landed.
    pub(super) fn refresh_flows_view(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.flows {
            view.update(cx, |view, cx| view.refresh(cx));
        }
    }

    /// Starts a saved Flow. Errors are the definition's or the inputs'.
    pub(crate) fn start_flow(
        &mut self,
        flow: &Flow,
        inputs: &HashMap<String, String>,
        cx: &mut Context<Self>,
    ) -> Result<FlowRun, Vec<String>> {
        self.with_flow_host(cx, |host, driver| host.start(driver, flow, inputs, None))
            .unwrap_or_else(|| Err(vec![STILL_OPENING.into()]))
    }

    pub(crate) fn resolve_flow_approval(
        &mut self,
        run_id: &str,
        approved: bool,
        note: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.with_flow_host(cx, |host, driver| {
            host.resolve_approval(driver, run_id, approved, note)
        })
        .ok_or_else(|| STILL_OPENING.to_owned())?;
        self.keep_flow_answer(run_id, approved, note);
        Ok(())
    }

    pub(crate) fn cancel_flow_run(
        &mut self,
        run_id: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.with_flow_host(cx, |host, driver| host.cancel(driver, run_id))
            .ok_or_else(|| STILL_OPENING.into())
    }

    /// Re-enters `state_id` of a failed or cancelled run, in its worktree.
    /// A refusal found after loading the run is reported to the Flows view.
    pub(crate) fn resume_flow_run(
        &mut self,
        run_id: String,
        state_id: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(store) = self
            .flows_state
            .store
            .clone()
            .filter(|_| self.flows_state.host.is_some())
        else {
            return Err(STILL_OPENING.into());
        };
        let sessions = self.store.clone();
        let work = cx.background_executor().spawn(async move {
            let (mut run, visits) = {
                let store = store_lock(&store)?;
                let run = store.run(&run_id)?.ok_or("The Flow run no longer exists")?;
                (run, store.visits(&run_id)?)
            };
            // A restart before the first turn settled lost the worktree the
            // run made; its session's saved settings still have it.
            let sessions = locked(&sessions)?;
            fill_worktree(&mut run, &visits, |session| {
                sessions
                    .agent_settings(session)
                    .ok()
                    .flatten()
                    .and_then(|settings| settings.worktree_cwd)
            });
            Ok::<_, String>((run, visits))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                let resumed = result.and_then(|(run, visits)| {
                    match this.with_flow_host(cx, |host, driver| {
                        host.resume(driver, run, visits, &state_id)
                    }) {
                        None => Err(STILL_OPENING.to_string()),
                        Some(false) => Err(format!("This run cannot resume from {state_id}")),
                        Some(true) => Ok(()),
                    }
                });
                if let Err(error) = resumed {
                    this.flow_error(format!("Could not resume Flow: {error}"), cx);
                }
            });
        })
        .detach();
        Ok(())
    }

    /// Shows a Flow error in the Flows view, or the shell's banner without it.
    fn flow_error(&mut self, error: String, cx: &mut Context<Self>) {
        match &self.flows {
            Some(view) => view.update(cx, |view, cx| view.set_error(error, cx)),
            None => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }

    /// Deletes a Flow unless a run of it is in flight. The runner knows of a
    /// run before its records are written, so it is asked as well as the store.
    pub(crate) fn delete_flow(&mut self, id: &str, cx: &mut Context<Self>) -> Result<(), String> {
        self.refuse_active_flow(id)?;
        if let Some(view) = &self.flows {
            view.update(cx, |view, cx| view.delete(id.to_owned(), cx));
        }
        Ok(())
    }

    /// `FlowStore::delete`'s refusal for a run the runner holds, which the
    /// store may not have seen yet.
    pub(super) fn refuse_active_flow(&self, id: &str) -> Result<(), String> {
        if self
            .flows_state
            .host
            .as_ref()
            .is_some_and(|host| host.has_active(id))
        {
            return Err(FLOW_ACTIVE.into());
        }
        Ok(())
    }

    /// The user deleted session `id`; a Flow visit running in it fails.
    pub(super) fn flow_session_closed(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.flows_state.awaits(id) {
            self.with_flow_host(cx, |host, driver| host.session_closed(driver, id));
        }
        self.sync_flow_waiting(id, cx);
    }

    /// The `SessionChanged` hook: records a Flow visit's worktree as soon as
    /// its session has one, settles its finished turn, and tracks whether it
    /// waits for the user's approval.
    pub(super) fn flow_session_changed(&mut self, id: i64, cx: &mut Context<Self>) {
        self.settle_flow_session(id, cx);
        self.sync_flow_waiting(id, cx);
    }

    fn settle_flow_session(&mut self, id: i64, cx: &mut Context<Self>) {
        if !self.flows_state.awaits(id) {
            return;
        }
        let Some(view) = self.sessions.get(&id).cloned() else {
            return;
        };
        // Before the turn ends: a cancel or restart must not lose it.
        if let Some(path) = view.read(cx).settings.worktree_cwd.clone() {
            self.with_flow_host(cx, |host, driver| host.worktree(driver, id, &path));
        }
        let view = view.read(cx);
        let probe = Probe {
            // A held turn has not finished: it settles after Resume.
            pending: view.external_submission_pending() || view.turn_held(),
            generation: view.submission_generation,
        };
        if !self
            .flows_state
            .host
            .as_ref()
            .is_some_and(|host| host.ready(id, probe))
        {
            return;
        }
        let settled = Settled::read(
            view.transcript.read(cx).source_rows(),
            view.external_report(cx),
            view.notification_was_cancelled(),
            view.settings.worktree_cwd.clone(),
        );
        self.with_flow_host(cx, |host, driver| host.settle(driver, id, probe, settled));
    }

    /// Shows or clears session `id`'s approval wait in the Flows view.
    fn sync_flow_waiting(&mut self, id: i64, cx: &mut Context<Self>) {
        let waiting = self
            .flows_state
            .host
            .as_ref()
            .and_then(|host| host.run_of(id))
            .zip(self.sessions.get(&id))
            .and_then(|(run_id, view)| {
                let view = view.read(cx);
                view.needs_approval().then(|| Waiting {
                    run_id: run_id.to_owned(),
                    session_title: view.summary.title.clone(),
                })
            });
        let changed = match waiting {
            Some(waiting) => self.flows_state.waiting.insert(id, waiting.clone()) != Some(waiting),
            None => self.flows_state.waiting.remove(&id).is_some(),
        };
        if changed && let Some(view) = &self.flows {
            let waiting = self.flows_state.waiting.clone();
            view.update(cx, |view, cx| view.set_waiting(waiting, cx));
        }
    }

    /// Runs `f` with the host and a driver over this shell, then probes the
    /// sessions it re-armed. `None` until the Flow store has opened.
    pub(super) fn with_flow_host<R>(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Host, &mut dyn SessionDriver) -> R,
    ) -> Option<R> {
        let mut host = self.flows_state.host.take()?;
        let result = f(&mut host, &mut Driver { shell: self, cx });
        let recheck = host.take_rechecks();
        self.flows_state.host = Some(host);
        for id in recheck {
            self.flow_session_changed(id, cx);
        }
        Some(result)
    }

    fn launch_flow_visit(&mut self, request: LaunchRequest, cx: &mut Context<Self>) {
        #[cfg(test)]
        if let Some(held) = &mut self.flows_state.held_launches {
            held.push(request);
            return;
        }
        // Read now: the run may end (and leave the map) before its session exists.
        let owner = self.flows_state.pilot_runs.get(&request.run_id).cloned();
        let kind = Kind::from_id(&request.harness);
        let mut settings =
            managed_settings(Default::default(), kind, &request.cwd, &request.model, cx);
        // The run snapshot's mode, so a resume launches as the run started.
        settings.access = gespan_core::agent::AccessMode::from_id(&request.access);
        let store = self.store.clone();
        let launch = request.clone();
        let work = cx.background_executor().spawn(async move {
            launch_available(
                "Flow",
                &launch.harness,
                &launch.cwd,
                launch.worktree_cwd.as_deref(),
            )?;
            // Later visits reuse the first visit's worktree; the first makes
            // one when the project is a Git repository.
            let worktree = match launch.worktree_cwd.clone() {
                Some(path) => WorktreeChoice::Reuse(path),
                None if gespan_core::git::worktrees(std::path::Path::new(&launch.cwd)).is_ok() => {
                    WorktreeChoice::New
                }
                None => WorktreeChoice::Current,
            };
            worktree.apply(&mut settings);
            let store = locked(&store)?;
            let mut summary = store.create(&launch.harness, &launch.cwd)?;
            summary.title = launch.title.clone();
            store.title(summary.id, &summary.title)?;
            store.save_agent_settings(summary.id, &settings)?;
            Ok::<_, String>((summary, settings))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok((summary, settings)) => {
                    let id = summary.id;
                    let project = summary.cwd.clone();
                    this.add(summary, cx);
                    // A Pilot's run files its step sessions in the Pilot's folder. Deferred:
                    // filing reads this Shell, which is being updated now.
                    if let (Some(owner), Some(pilots)) = (owner, this.pilots.clone()) {
                        cx.defer(move |cx| {
                            pilots.update(cx, |m, cx| m.file_flow_session(&owner, project, id, cx));
                        });
                    }
                    let before = this.sessions[&id].read(cx).submission_generation;
                    let submit = this
                        .with_flow_host(cx, |host, driver| {
                            host.launched(driver, &request.run_id, &request.visit_id, id, before)
                        })
                        .unwrap_or(false);
                    if submit {
                        this.submit_in_background(id, request.prompt, settings, cx);
                        if let Some(host) = &mut this.flows_state.host {
                            host.submitted(id);
                        }
                        this.flow_session_changed(id, cx);
                    }
                    this.persist(cx);
                }
                Err(error) => {
                    this.with_flow_host(cx, |host, driver| {
                        host.launch_failed(driver, &request.run_id, &request.visit_id, error)
                    });
                }
            });
        })
        .detach();
    }

    /// Writes run in order, one after another, like automation results.
    /// After the run's last write, so its visits are all there to read.
    fn clean_up_after_flow_run(&mut self, run_id: String, cx: &mut Context<Self>) {
        let Some(store) = self.flows_state.store.clone() else {
            return;
        };
        let previous = self.flows_state.writes.take();
        self.flows_state.writes = Some(cx.spawn(async move |this, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let work = cx.background_executor().spawn(async move {
                let store = store_lock(&store)?;
                let run = store.run(&run_id)?.ok_or("The Flow run no longer exists")?;
                Ok::<_, String>((run, store.visits(&run_id)?))
            });
            let Ok((run, visits)) = work.await else {
                return;
            };
            let Some(path) = run.worktree_cwd else {
                return;
            };
            let ids = visits
                .iter()
                .filter_map(|visit| visit.session_id.as_deref()?.parse().ok())
                .collect();
            let _ = this.update(cx, |this, cx| {
                this.remove_finished_run_worktree(run.flow.cwd.clone(), path, ids, cx)
            });
        }));
    }
    fn persist_flow_run(&mut self, run: FlowRun, visit: Option<FlowVisit>, cx: &mut Context<Self>) {
        let Some(store) = self.flows_state.store.clone() else {
            return;
        };
        let previous = self.flows_state.writes.take();
        self.flows_state.writes = Some(cx.spawn(async move |this, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let work = cx.background_executor().spawn(async move {
                let store = store_lock(&store)?;
                store.save_run(&run)?;
                if let Some(visit) = visit {
                    store.save_visit(&visit)?;
                }
                Ok::<_, String>(())
            });
            let result = work.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => {
                    this.refresh_flows_view(cx);
                    // The run may have started or stopped waiting for approval.
                    this.refresh_my_tasks(cx);
                }
                Err(error) => {
                    this.error = Some(format!("Could not save Flow run: {error}"));
                    cx.notify();
                }
            });
        }));
    }

    /// Resolves once every run write queued so far has finished, so a reader
    /// that follows a change (a roadmap reloading after `flows.editRun`)
    /// sees it in the store.
    pub(crate) fn flow_writes_saved(
        &mut self,
        cx: &mut Context<Self>,
    ) -> impl std::future::Future<Output = ()> + use<> {
        let (done, saved) = async_channel::bounded::<()>(1);
        let previous = self.flows_state.writes.take();
        self.flows_state.writes = Some(cx.spawn(async move |_, _| {
            if let Some(previous) = previous {
                previous.await;
            }
            drop(done);
        }));
        async move {
            let _ = saved.recv().await;
        }
    }
}

#[cfg(test)]
mod tests;
