use super::*;
use std::path::PathBuf;
pub(crate) struct StartOrchestration(pub gespan_core::orchestration::Plan);
pub(crate) struct StopOrchestration;
pub(crate) struct ResumeOrchestration;

impl Conversation {
    pub(crate) fn request_folder(&mut self, cx: &mut Context<Self>) {
        if self.settings.pilot.is_none() {
            self.completion
                .update(cx, |completion, cx| completion.dismiss(cx));
            cx.emit(ChooseFolder(self.composer_anchor.clone()));
            cx.notify();
        }
    }
    pub(crate) fn folder_chosen(&mut self, cx: &mut Context<Self>) {
        self.folder_selected = true;
        let text = self.input.read(cx).content.clone();
        if text.trim().eq_ignore_ascii_case("/add-to-folder") {
            self.input
                .update(cx, |input, cx| input.set_text(format!("{text} "), cx));
        }
    }
    pub(crate) fn set_roster(&mut self, roster: Option<String>) {
        self.roster = roster;
    }
    /// The roster this turn should carry: only when it differs from what
    /// the agent was last told, never for a remote chat or a raw slash
    /// command. It counts as told once the turn succeeds.
    pub(crate) fn pending_roster(&mut self, prompt: &str) -> Option<String> {
        self.roster_in_flight = None;
        if self.is_remote() {
            return None;
        }
        let Some(roster) = self.roster.clone() else {
            // Siblings that come back are news again.
            self.last_roster = None;
            return None;
        };
        let raw = gespan_core::provider::Kind::parse(&self.summary.provider)
            .is_some_and(|kind| gespan_core::provider::is_raw_command(kind, prompt));
        let fingerprint = gespan_core::orchestrator::roster::fingerprint(&roster);
        if raw || self.last_roster == Some(fingerprint) {
            return None;
        }
        self.roster_in_flight = Some(fingerprint);
        Some(roster)
    }
    /// A turn that failed or was stopped may never have reached the agent:
    /// its roster is sent again next time.
    pub(crate) fn roster_turn_ended(&mut self, succeeded: bool) {
        if let Some(fingerprint) = self.roster_in_flight.take()
            && succeeded
        {
            self.last_roster = Some(fingerprint);
        }
    }
    /// The final update arrived: how the turn ended, until the next starts.
    /// A stop the user asked for wins over what the runtime reported.
    pub(crate) fn record_turn_end(&mut self, update: &crate::runtime::Update, stopping: bool) {
        use crate::runtime::outcome::TurnOutcome;
        let outcome = if stopping {
            TurnOutcome::Stopped
        } else {
            (update.outcome.clone()).unwrap_or_else(|| TurnOutcome::Failed(update.status.clone()))
        };
        self.roster_turn_ended(outcome.succeeded());
        self.turn_ends += 1;
        self.last_outcome = Some(outcome);
    }
    /// What the orchestrator tree reports to a parent about the last turn.
    pub(crate) fn last_tree_outcome(&self) -> Option<gespan_core::orchestrator::tree::Outcome> {
        self.last_outcome.as_ref()?.tree_outcome()
    }
    pub(crate) fn forget_roster_sent(&mut self) {
        self.last_roster = None;
    }
    /// A lead's control capability, for as long as its run is live. Worker
    /// sessions never get it: only a lead's turns carry these variables.
    pub(crate) fn set_control_environment(
        &mut self,
        environment: std::collections::HashMap<String, String>,
    ) {
        self.app_environment
            .retain(|key, _| !key.starts_with("GESPAN_CONTROL_"));
        self.app_environment.extend(environment);
    }
    #[cfg(test)]
    pub(crate) fn has_control_environment(&self) -> bool {
        self.app_environment
            .keys()
            .any(|key| key.starts_with("GESPAN_CONTROL_"))
    }
    pub(crate) fn enable_mode(&mut self, id: &str, cx: &mut Context<Self>) {
        let enabled = match id {
            "draft" => self.follow_ups.draft_selected,
            "plan" => self.settings.plan,
            "orchestrator" => self.settings.orchestrator,
            _ => true,
        };
        if !enabled {
            self.toggle_mode(id, cx);
        }
    }
    pub(crate) fn clear_mode(&mut self, id: &str, cx: &mut Context<Self>) {
        let enabled = match id {
            "draft" => &mut self.follow_ups.draft_selected,
            "plan" => &mut self.settings.plan,
            "orchestrator" => &mut self.settings.orchestrator,
            _ => return,
        };
        if *enabled {
            // The input has already been edited. Clearing its old mode must
            // preserve the replacement text and the user's caret position.
            *enabled = false;
            self.save_settings(cx);
            cx.notify();
        }
    }
    pub(super) fn clear_submitted_mode(&mut self, cx: &mut Context<Self>) {
        // The accepted turn or queue item already owns its mode. The empty
        // composer starts a fresh draft.
        self.settings.plan = false;
        self.settings.orchestrator = false;
        self.input
            .update(cx, |input, cx| input.selected_command(None, cx));
        self.save_settings(cx);
        cx.notify();
    }
    pub(crate) fn toggle_mode(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.is_remote() && id == "orchestrator" {
            self.status = "This mode is not available on remote projects.".into();
            cx.notify();
            return;
        }
        if id != "draft" {
            self.follow_ups.draft_selected = false;
        }
        match id {
            "draft" => {
                self.follow_ups.draft_selected = !self.follow_ups.draft_selected;
                self.settings.plan = false;
                self.settings.orchestrator = false;
            }
            "plan" => {
                self.settings.plan = !self.settings.plan;
                self.settings.orchestrator = false;
            }
            "orchestrator" => {
                self.settings.orchestrator = !self.settings.orchestrator;
                self.settings.plan = false;
            }
            _ => return,
        }
        let selected = if self.follow_ups.draft_selected {
            Some("draft")
        } else if self.settings.orchestrator {
            Some("orchestrator")
        } else if self.settings.plan {
            Some("plan")
        } else {
            None
        };
        self.input.update(cx, |input, cx| {
            let leading = input::Command::leading(&input.content);
            if leading.map(input::Command::name) != selected {
                let body = leading.map_or(input.content.as_ref(), |mode| {
                    input.content[mode.name().len() + 1..].trim_start()
                });
                let next =
                    selected.map_or_else(|| body.to_owned(), |name| format!("/{name} {body}"));
                input.set_text(next, cx);
            }
        });
        self.save_settings(cx);
        cx.notify();
    }
    pub(super) fn consume_mode_command(
        &mut self,
        mut text: String,
        cx: &mut Context<Self>,
    ) -> String {
        for mode in ["plan", "orchestrator"] {
            if let Some(rest) = gespan_core::composer::consume_command(&text, mode) {
                let rest = rest.to_owned();
                match mode {
                    "plan" => {
                        self.settings.plan = true;
                        self.settings.orchestrator = false;
                    }
                    _ => {
                        self.settings.orchestrator = true;
                        self.settings.plan = false;
                    }
                }
                self.save_settings(cx);
                text = rest;
                break;
            }
        }
        text
    }
    pub(super) fn choose_attachments(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach files".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update(cx, |this, cx| this.add_attachments(paths, cx));
            }
        })
        .detach();
    }
    pub(super) fn paste_attachments(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(clipboard) = cx.read_from_clipboard() else {
            return false;
        };
        let paths: Vec<_> = clipboard
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                gpui::ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
                _ => None,
            })
            .flatten()
            .collect();
        if !paths.is_empty() {
            self.add_attachments(paths, cx);
            return true;
        }
        let images: Vec<_> = clipboard
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                gpui::ClipboardEntry::Image(image) => Some(image.clone()),
                _ => None,
            })
            .collect();
        if images.is_empty() {
            return false;
        }
        if self.attaching {
            return true;
        }
        self.attaching = true;
        let store = self.store.clone();
        let mut all = self.attachments.clone();
        let existing = all.len();
        let work = cx.background_executor().spawn(async move {
            if all.len() + images.len() > gespan_core::composer::MAX_ATTACHMENTS
                || images.iter().map(|i| i.bytes().len() as u64).sum::<u64>()
                    > gespan_core::composer::MAX_EMBED_BYTES
            {
                return Err("Attach up to 20 files totalling 20 MB.".to_owned());
            }
            let root = locked(&store)?
                .data_dir()
                .map(Path::to_path_buf)
                .unwrap_or_else(std::env::temp_dir)
                .join("attachments");
            std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
            for image in images {
                let path = root.join(format!(
                    "pasted-{}.{}",
                    gespan_core::pilot::new_id(),
                    image.format().extension()
                ));
                std::fs::write(&path, image.bytes()).map_err(|e| e.to_string())?;
                all.push(path);
            }
            gespan_core::composer::validate_attachments(&all)?;
            Ok(all.split_off(existing))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_attachment_read(result, cx);
            });
        })
        .detach();
        cx.notify();
        true
    }
    pub(super) fn add_attachments(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for path in paths {
            if !self.attachments.contains(&path) && !self.pending_attachments.contains(&path) {
                self.pending_attachments.push(path);
            }
        }
        // Rapid successive drops must wait for the active read, rather than
        // silently losing the later files (including during an image paste).
        if self.attaching || self.pending_attachments.is_empty() {
            return;
        }
        let incoming = std::mem::take(&mut self.pending_attachments);
        let mut all = self.attachments.clone();
        all.extend(incoming.iter().cloned());
        self.attaching = true;
        let work = cx.background_executor().spawn(async move {
            gespan_core::composer::validate_attachments(&all).map(|_| incoming)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_attachment_read(result, cx);
            });
        })
        .detach();
        cx.notify();
    }
    fn finish_attachment_read(
        &mut self,
        result: Result<Vec<PathBuf>, String>,
        cx: &mut Context<Self>,
    ) {
        self.attaching = false;
        match result {
            Ok(paths) => {
                // Keep removals made while the background validation ran.
                for path in paths {
                    if !self.attachments.contains(&path) {
                        self.attachments.push(path);
                    }
                }
                self.attachment_error = None;
            }
            Err(error) => self.attachment_error = Some(error),
        }
        let pending = std::mem::take(&mut self.pending_attachments);
        self.add_attachments(pending, cx);
        cx.notify();
    }
    pub(super) fn attachment_chips(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Removed chips release their thumbnail sprites with the entity.
        let attachments = &self.attachments;
        self.attachment_photos
            .retain(|path, _| attachments.contains(path));
        if self.attachments.is_empty() && self.attachment_error.is_none() && !self.attaching {
            return None;
        }
        for path in &self.attachments {
            if let Some(mime) = gespan_core::composer::image_mime(path)
                && !self.attachment_photos.contains_key(path)
            {
                let origin = crate::transcript::attachments::Origin::Path(path.clone());
                let photo = cx
                    .new(|cx| crate::transcript::attachments::Photo::new(origin, mime.into(), cx));
                self.attachment_photos.insert(path.clone(), photo);
            }
        }
        Some(
            div()
                .debug_selector(|| "composer-attachments".into())
                .px_3()
                .pt_3()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(self.attachments.iter().enumerate().map(|(ix, path)| {
                    let label = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let photo = self.attachment_photos.get(path).cloned();
                    let image = gespan_core::composer::image_mime(path).is_some();
                    let remove = div()
                        .id(("remove-attachment", ix))
                        .role(Role::Button)
                        .aria_label(format!("Remove {label}"))
                        .cursor_pointer()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(image, |d| {
                            d.absolute()
                                .top(px(-4.))
                                .right(px(-4.))
                                .size(px(20.))
                                .rounded_full()
                                .bg(content(0.2))
                                .text_color(content(0.7))
                                .hover(|s| s.bg(content(0.3)).text_color(content(1.)))
                        })
                        .when(!image, |d| {
                            d.h(px(26.))
                                .px(px(6.))
                                .rounded_md()
                                .bg(content(0.1))
                                .text_color(content(1.))
                                .hover(|s| s.bg(content(0.15)))
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(icon("close", if image { 12. } else { 10. }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if ix < this.attachments.len() {
                                this.attachments.remove(ix);
                                cx.notify();
                            }
                        }));
                    if image {
                        let preview = crate::image_lightbox::Open {
                            source: crate::image_lightbox::Source::Path(path.clone()),
                            alt: label.clone().into(),
                        };
                        return div()
                            .id(("attachment", ix))
                            .relative()
                            .size(px(36.))
                            .flex_shrink_0()
                            .role(Role::Button)
                            .focusable()
                            .debug_selector(move || format!("composer-image-{ix}"))
                            .aria_label(format!("Open {label} full screen"))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                window.dispatch_action(Box::new(preview.clone()), cx);
                            })
                            .children(photo)
                            .child(remove)
                            .into_any_element();
                    }
                    div()
                        .id(("attachment", ix))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(content(0.06))
                        .text_size(px(11.))
                        .child(crate::file_icons::file_type_icon(&label, false, false, 14.))
                        .child(div().max_w(px(190.)).truncate().child(label))
                        .child(remove)
                        .into_any_element()
                }))
                .when(self.attaching, |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(content(0.5))
                            .child("Attaching…"),
                    )
                })
                .when_some(self.attachment_error.clone(), |d, error| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(tint(AMBER_400, 0.9))
                            .child(error),
                    )
                })
                .into_any_element(),
        )
    }
    pub(super) fn finish_orchestration_plan(&mut self, cx: &mut Context<Self>) {
        if !self.planning_orchestration {
            return;
        }
        self.planning_orchestration = false;
        let rows = self.transcript.read(cx).source_rows();
        let start = rows.iter().rposition(|row| row.role == "user").unwrap_or(0);
        let text: String = rows[start..]
            .iter()
            .filter(|row| row.role == "assistant")
            .map(|row| row.text.as_str())
            .collect();
        match gespan_core::orchestration::parse(&text) {
            Ok(plan) => self.set_orchestration_plan(Some(plan)),
            Err(error) => self.orchestration_error = Some(error),
        }
    }
    pub(crate) fn set_orchestration_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.orchestration_paused = paused;
        cx.notify();
    }
    pub(crate) fn set_orchestration_progress(
        &mut self,
        progress: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.orchestration_progress = progress;
        if self.needs_history_restore() {
            self.load(cx);
        }
        cx.notify();
    }
    /// A turn the app sends a worker it already has.
    pub(crate) fn has_follow_ups(&self) -> bool {
        !self.follow_ups.state.messages.is_empty()
    }
    pub(crate) fn send_worker_turn(&mut self, prompt: String, cx: &mut Context<Self>) {
        self.launch_prompt(prompt, false, cx);
    }
    /// Guidance for the running turn, whatever the user's follow-up setting.
    pub(crate) fn steer_worker(&mut self, text: String, cx: &mut Context<Self>) {
        let mut message = self.message(text, Vec::new(), None, cx);
        message.steer = true;
        self.follow_ups.state.messages.push(message);
        self.save_follow_ups(cx);
        self.pump_follow_ups(cx);
    }
    /// What this session is blocked on, as its lead reads it.
    pub(crate) fn pending_input(
        &self,
        cx: &gpui::App,
    ) -> Option<gespan_core::orchestration::run::NeedsInput> {
        use gespan_core::orchestration::run::NeedsInput;
        if let Some((card, _)) = self.questions.front() {
            let request = card.read(cx).request();
            return Some(NeedsInput {
                kind: "question",
                request_id: request.id.clone(),
                label: request.title.clone(),
                detail: None,
                questions: Some(serde_json::Value::Array(
                    request.items.iter().map(question_json).collect(),
                )),
            });
        }
        self.approvals.front().map(|approval| NeedsInput {
            kind: "approval",
            request_id: approval.id.clone(),
            label: approval.title.clone(),
            detail: (!approval.detail.is_empty()).then(|| approval.detail.clone()),
            questions: None,
        })
    }
    /// The lead's reply takes the same path as the question card's.
    pub(crate) fn answer_pending_question(
        &mut self,
        id: &str,
        answers: Option<Vec<Vec<String>>>,
        cx: &mut Context<Self>,
    ) {
        if let Some((card, _)) = self.questions.front() {
            let reply = crate::questions::Answered {
                id: id.to_owned(),
                answers,
            };
            card.update(cx, |_, cx| cx.emit(reply));
        }
    }
    /// The newest request the user made: what a run was started to do.
    pub(crate) fn last_user_text(&self, cx: &gpui::App) -> String {
        self.transcript
            .read(cx)
            .source_rows()
            .iter()
            .rev()
            .find(|row| row.role == "user")
            .map(|row| row.text.clone())
            .unwrap_or_default()
    }
    /// Everything the agent said since the last user message, in full.
    pub(crate) fn last_reply(&self, cx: &gpui::App) -> String {
        let rows = self.transcript.read(cx).source_rows();
        let start = rows.iter().rposition(|row| row.role == "user").unwrap_or(0);
        gespan_core::response::prose(&rows[start..])
    }
    #[cfg(test)]
    pub(crate) fn set_status_for_test(&mut self, status: &str) {
        self.status = status.into();
    }
    /// Its last turn was held: it has not finished, so nothing settles yet.
    pub(crate) fn turn_held(&self) -> bool {
        self.last_outcome == Some(crate::runtime::outcome::TurnOutcome::Held)
    }
    /// Whether the last turn ended without an error, with its status and
    /// reply for reports. A stop is the user's choice, not a failure.
    pub(crate) fn external_report(&self, cx: &gpui::App) -> (bool, String) {
        let (outcome, report) = self.external_outcome(cx);
        (!outcome.failed(), report)
    }
    /// Whether the last turn truly succeeded, for work that others build on:
    /// a stopped worker must not unlock the tasks that wait for it.
    pub(crate) fn external_success(&self, cx: &gpui::App) -> (bool, String) {
        let (outcome, report) = self.external_outcome(cx);
        (outcome.succeeded(), report)
    }
    /// How the last turn ended, with its status and reply for reports. It
    /// stays until the next turn ends, so a parent always hears of it; an
    /// error shown since (a refused launch, a failed `/compact`) wins.
    pub(crate) fn external_outcome(
        &self,
        cx: &gpui::App,
    ) -> (crate::runtime::outcome::TurnOutcome, String) {
        use crate::runtime::outcome::TurnOutcome;
        let rows = self.transcript.read(cx).source_rows();
        let start = rows.iter().rposition(|row| row.role == "user").unwrap_or(0);
        let text = gespan_core::response::prose(&rows[start..]);
        // Only a success can be overtaken by an error shown since; a stop or
        // hold stays one, whatever words the status uses.
        let outcome = match self.last_outcome.clone() {
            Some(TurnOutcome::Succeeded) if self.status != "Ready" => {
                TurnOutcome::from_status(&self.status)
            }
            Some(outcome) => outcome,
            None => TurnOutcome::from_status(&self.status),
        };
        (
            outcome,
            gespan_core::response::limit(&format!("{}\n{}", self.status, text), 12_000),
        )
    }
    pub(crate) fn ready_for_external(&self, cx: &gpui::App) -> bool {
        self.history_ready()
            && !self.editing_last_turn.pending()
            && !self.busy
            && !self.stopping
            && !self.preparing_worktree
            && !self.attaching
            && self.input.read(cx).content.is_empty()
            && self.attachments.is_empty()
    }
    /// Managed runs must wait for history restoration and worktree setup as
    /// well as the provider, including submissions deferred by the editor.
    pub(crate) fn external_submission_pending(&self) -> bool {
        self.busy
            || self.stopping
            || self.preparing_worktree
            || self.attaching
            || self.account_switching
            || self.loading
            || (!self.history_actions.is_empty() && self.history_ready())
            || self.editing_last_turn.pending()
            || self.pilot_external_pending()
    }
    /// An evicted history can be restored for a managed run; a user's draft
    /// or an already accepted message must keep ownership of this composer.
    pub(crate) fn available_for_managed_run(&self, cx: &gpui::App) -> bool {
        !self.busy
            && !self.stopping
            && !self.preparing_worktree
            && !self.attaching
            && !self.account_switching
            && !self.editing_last_turn.pending()
            && !self.pilot_external_pending()
            && self.input.read(cx).content.is_empty()
            && self.attachments.is_empty()
            && self.follow_ups.state.messages.is_empty()
            && self.follow_ups.state.draft.is_none()
            && !self.settings.worktree_removed
    }
    pub(crate) fn send_coordinator_report(&mut self, prompt: String, cx: &mut Context<Self>) {
        if !self.history_ready() || self.stopping {
            self.defer_history_action(move |this, cx| this.send_coordinator_report(prompt, cx), cx);
            return;
        }
        let internal = self.settings.internal_message;
        self.settings.internal_message = true;
        self.launch_prompt(prompt, false, cx);
        self.settings.internal_message = internal;
    }
}

fn question_json(item: &gespan_core::agent::QuestionItem) -> serde_json::Value {
    serde_json::json!({
        "id": item.id,
        "prompt": item.prompt,
        "multiple": item.multiple,
        "allowCustom": item.allow_custom,
        "options": item.options.iter().map(|option| serde_json::json!({
            "id": option.id,
            "label": option.label,
            "description": option.description,
        })).collect::<Vec<_>>(),
    })
}
