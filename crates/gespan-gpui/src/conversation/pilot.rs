use super::*;
use gespan_core::pilot::{Message, Pilot};
use gpui::{App, EntityInputHandler};
use std::path::PathBuf;
#[derive(Default)]
pub(super) struct ChatState {
    pub(super) pending: Vec<Message>,
    pub(super) emoji: bool,
    pub(super) delivered: std::collections::HashSet<String>,
    pub(super) sending: Option<String>,
    pub(super) failed: Vec<(String, String)>,
    pub(super) external: Option<(String, bool)>,
    /// ModelPicker with `hideSettings`: the model list opens on its own.
    pub(super) models: Option<(Entity<ModelList>, Vec<Subscription>)>,
    /// The setting pills' anchors, by `ComposerMenu::Setting` index.
    pub(super) setting_anchors: Vec<AnchorSlot>,
}
pub(crate) struct Submitted {
    pub text: String,
    pub attachments: Vec<PathBuf>,
}
pub(crate) struct QueueChanged {
    pub id: String,
    pub remove: bool,
}
impl EventEmitter<QueueChanged> for Conversation {}
impl EventEmitter<Submitted> for Conversation {}
impl Conversation {
    /// App launches are saved before installing a view. Reuse the normal durable
    /// draft/queue path instead of submitting an unrecorded seed prompt.
    pub(crate) fn install_app_launch(
        &mut self,
        settings: Settings,
        send: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.history_ready() {
            self.defer_history_action(
                move |this, cx| this.install_app_launch(settings, send, cx),
                cx,
            );
            return;
        }
        self.install_transfer(settings, None, cx);
        if send {
            self.draft_action(true, cx);
        }
        cx.emit(SessionChanged);
    }
    pub(crate) fn stop_app_session(&mut self, cx: &mut Context<Self>) {
        if self.needs_history_restore() {
            self.stop_if_busy(cx);
            self.defer_history_action(|this, cx| this.stop_app_session(cx), cx);
            return;
        }
        self.stop_if_busy(cx);
        self.follow_ups.state.paused = true;
        self.follow_ups.ready = false;
        self.follow_ups.requested = None;
        self.save_follow_ups(cx);
    }
    pub(crate) fn pilot_quote(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).is_composing() {
            return;
        }
        self.input.update(cx, |i, cx| {
            i.set_text(
                gespan_core::composer::append_selection_quote(&i.content, text),
                cx,
            );
        });
        window.focus(&self.input.focus_handle(cx), cx);
    }
    pub(crate) fn pilot_external_pending(&self) -> bool {
        self.pilot_ui.external.is_some()
    }
    pub(crate) fn pilot_external_send(
        &mut self,
        prompt: String,
        draft: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.busy
            || self.stopping
            || self.pilot_ui.external.is_some()
            || !self.input.read(cx).content.trim().is_empty()
        {
            return Err("Session is busy or has an unsent draft".into());
        }
        self.pilot_ui.external = Some((prompt, draft));
        if self.history_ready() {
            self.pilot_flush_external(cx);
        } else {
            self.load(cx);
        }
        cx.emit(SessionChanged);
        Ok(())
    }
    /// Tests: keep a follow-up queued, as when history is still loading, instead of starting a provider turn.
    #[cfg(test)]
    pub(crate) fn hold_history_for_test(&mut self) {
        self.loading = true;
    }
    /// Tests: show the chat as mid-turn, so the Pilot reads as working.
    #[cfg(test)]
    pub(crate) fn set_responding_for_test(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        cx.notify();
    }
    /// Tests: the chat took Pilot message `id`, as when its turn starts.
    #[cfg(test)]
    pub(crate) fn deliver_for_test(&mut self, id: String, cx: &mut Context<Self>) {
        self.pilot_message_delivered(id, cx);
        cx.notify();
    }
    pub(super) fn pilot_flush_external(&mut self, cx: &mut Context<Self>) {
        if !self.history_ready() || self.stopping {
            return;
        }
        if let Some((prompt, draft)) = self.pilot_ui.external.take() {
            if draft {
                self.input.update(cx, |i, cx| i.set_text(prompt, cx));
            } else {
                self.install_transfer(self.settings.clone(), Some(prompt), cx);
            }
        }
    }
    pub(crate) fn pilot_attention(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        div()
            .child(self.approval_shelf(window, cx))
            .when_some(self.questions.front(), |d, (card, _)| {
                d.child(div().mb_2().child(card.clone()))
            })
            .into_any_element()
    }
    pub(crate) fn configure_pilot(
        &mut self,
        pilot: Pilot,
        root: PathBuf,
        environment: std::collections::HashMap<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.input
            .update(cx, |input, cx| input.pilot_composer(&pilot.label(), cx));
        let name = pilot.label();
        self.transcript
            .update(cx, |t, _| t.pilot_mode(&pilot.mascot, pilot.color, &name));
        self.settings.environment = environment;
        self.pilot_ui.pending = pilot.outbox.clone();
        self.pilot_ui
            .delivered
            .retain(|id| pilot.outbox.iter().any(|m| &m.id == id));
        self.sync_pilot_pending(cx);
        self.settings.pilot = Some(gespan_core::agent::PilotContext {
            pilot,
            root,
            executable: std::env::current_exe().unwrap_or_default(),
        });
        cx.notify();
    }
    /// The user's queued messages show in the transcript as bubbles; the one
    /// just delivered is already a transcript row.
    pub(super) fn sync_pilot_pending(&mut self, cx: &mut Context<Self>) {
        let pending = self
            .pilot_ui
            .pending
            .iter()
            .filter(|m| !m.internal && !self.pilot_ui.delivered.contains(&m.id))
            .map(|m| crate::transcript::PendingMessage {
                id: m.id.clone(),
                text: m.text.clone().into(),
                error: m.error.clone(),
                sent_at: m.sent_at,
                attachments: m.attachments.iter().map(PathBuf::from).collect(),
            })
            .collect();
        self.transcript
            .update(cx, |t, cx| t.set_pending(pending, cx));
    }
    pub(crate) fn pilot_dispatch(&mut self, message: &Message, cx: &mut Context<Self>) -> bool {
        // On hold the message stays in the Pilot's mailbox until Resume.
        if crate::hold::active(cx) {
            return false;
        }
        if self.pilot_ui.delivered.contains(&message.id) || (self.busy && message.internal) {
            return false;
        }
        if !self.history_ready() {
            self.load(cx);
            return false;
        }
        // A switch stops the outgoing provider's turn so the queue goes to the
        // new one. The handoff turn itself runs on the new provider while the
        // switch is still pending, and this message is not delivered yet.
        if self.busy
            && self
                .settings
                .pending_provider_switch
                .as_ref()
                .is_some_and(|pending| self.turn_provider.as_deref() == Some(&pending.from))
        {
            self.stop(cx);
        }
        if self.stopping
            || !self.loaded
            || self.settings.usage_limit.is_some()
            || self.account_switching
        {
            return false;
        }
        if self.busy {
            if self.pilot_ui.sending.is_some()
                || !self.wants_steer(cx)
                || !self.follow_ups.ready
                || !Kind::from_id(&self.summary.provider).can_steer()
                || self
                    .questions
                    .iter()
                    .any(|(card, _)| card.read(cx).blocks_steering())
            {
                return false;
            }
            let prepared = self.completion.read(cx).prepare_prompt(&message.text);
            let steer = gespan_core::follow_up::Message {
                id: message.id.clone(),
                text: message.text.clone(),
                sent_at: message.sent_at,
                prepared_prompt: (prepared != message.text).then_some(prepared),
                attachments: message.attachments.iter().map(PathBuf::from).collect(),
                steer: true,
                ..Default::default()
            };
            if self.controls.as_ref().is_some_and(|controls| {
                controls
                    .send(Control {
                        id: message.id.clone(),
                        decision: Decision::Steer(steer),
                    })
                    .is_ok()
            }) {
                self.pilot_ui.sending = Some(message.id.clone());
                return true;
            }
            return false;
        }
        self.pilot_ui.sending = None;
        self.settings.pilot_message_id = Some(message.id.clone());
        self.settings.pilot_sent_at = message.sent_at;
        self.settings.internal_message = message.internal;
        self.settings.attachments = message.attachments.iter().map(PathBuf::from).collect();
        self.launch_prompt(message.text.clone(), false, cx);
        true
    }
    pub(crate) fn pilot_rows<'a>(&self, cx: &'a App) -> &'a [gespan_core::transcript::Row] {
        self.transcript.read(cx).source_rows()
    }
    pub(crate) fn pilot_patch_card(
        &mut self,
        index: usize,
        id: &str,
        value: serde_json::Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !self.history_ready() || self.stopping {
            self.load(cx);
            return Err("Conversation history is loading; retry the update when ready".into());
        }
        let current = self
            .transcript
            .read(cx)
            .source_rows()
            .get(index)
            .filter(|r| r.role == "pilot-card")
            .and_then(|r| serde_json::from_str::<serde_json::Value>(&r.text).ok());
        if current.as_ref().and_then(|v| v["id"].as_str()) != Some(id) {
            return Ok(());
        }
        let row = gespan_core::transcript::Row {
            role: "pilot-card".into(),
            text: value.to_string(),
            first: true,
            sent_at: self.transcript.read(cx).source_rows()[index].sent_at,
        };
        locked(&self.store)?.write_rows(self.summary.id, index, std::slice::from_ref(&row))?;
        self.transcript
            .update(cx, |t, cx| t.patch(index, vec![row], cx));
        cx.notify();
        Ok(())
    }
    /// Needs you while an approval, a usage limit or an unanswered
    /// `pilot.ask` question waits on the user; the rail, My tasks and the
    /// title-bar tab all read it.
    pub(crate) fn pilot_status(&self, cx: &App) -> &str {
        if self.needs_approval()
            || self.settings.usage_limit.is_some()
            || (self.transcript.read(cx).open_question().is_some()
                && self.pilot_ui.pending.iter().all(|m| m.internal))
        {
            "needs-you"
        } else if self.responding() {
            "working"
        } else {
            "idle"
        }
    }
    /// The question a Pilot's open decision card asks, for its rail row.
    pub(crate) fn pilot_question(&self, cx: &App) -> Option<String> {
        self.transcript
            .read(cx)
            .open_question()
            .and_then(|open| open.question)
            .map(|q| q.trim().to_owned())
            .filter(|q| !q.is_empty())
    }
    pub(crate) fn pilot_model(&self) -> Option<String> {
        self.model.clone()
    }
    /// Whether this chat's stored settings and history have loaded, so its
    /// provider and model are the user's, not placeholders.
    pub(crate) fn pilot_history_ready(&self) -> bool {
        self.history_ready()
    }
    pub(crate) fn branch_name(&self) -> Option<&str> {
        self.branch.as_deref()
    }
    pub(crate) fn pilot_model_label(&self) -> SharedString {
        self.model_label()
    }
    pub(crate) fn pilot_stop(&mut self, cx: &mut Context<Self>) {
        self.stop_if_busy(cx);
    }
    pub(crate) fn pilot_post(
        &mut self,
        role: &str,
        text: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !self.history_ready() {
            self.load(cx);
            return Err("Conversation history is loading; retry the report when ready".into());
        }
        if self.busy || self.stopping {
            return Err("Wait for the current turn before posting a report".into());
        }
        let mut posted = gespan_core::transcript::Transcript::default();
        posted.begin(role);
        if role == "pilot-card" {
            // Card JSON is one metadata row, including large summaries.
            posted.rows[0].text = text;
        } else {
            // Match the store's row boundaries so the next post starts after
            // the complete report, even when it spans multiple display rows.
            posted.append(&text);
        }
        let at = self.transcript.read(cx).source_rows().len();
        locked(&self.store)?.write_rows(self.summary.id, at, &posted.rows)?;
        self.transcript
            .update(cx, |t, cx| t.patch(at, posted.rows, cx));
        self.summary.has_messages = true;
        cx.emit(SessionChanged);
        cx.notify();
        Ok(())
    }
    pub(crate) fn pilot_access_options(&self) -> Vec<MenuItem> {
        let provider = Kind::from_id(&self.summary.provider);
        let mut items = vec![
            MenuAction::new("access:read-only", "Read-only")
                .icon("square-lock")
                .description("Inspect without changing files.")
                .checked(self.settings.access == AccessMode::ReadOnly)
                .into(),
        ];
        items.extend(ACCESS_MODES.iter().map(|(id, label, hint, glyph)| {
                    let hint = match (provider,*id) {
                        (Kind::Cursor,"supervised") => "Confirm commands using Cursor's permission policy; Cursor may accept edits automatically.",
                        (Kind::Pi | Kind::Omp,_) => "Tool confirmations follow this provider's configured extensions.",
                        _ => *hint,
                    };
                    let action = MenuAction::new(format!("access:{id}"), *label)
                        .icon(glyph)
                        .description(hint)
                        .checked(self.settings.access.id() == *id);
                    MenuItem::from(if *id == "full-access" {
                        action.icon_color(tint(AMBER_400, 0.9))
                    } else {
                        action
                    })
                }));
        if self.busy {
            items.push(MenuItem::Note("Changes apply to the next turn.".into()));
        }
        items
    }
    pub(crate) fn pilot_access(
        &mut self,
        mode: gespan_core::agent::AccessMode,
        cx: &mut Context<Self>,
    ) {
        if self.settings_pending() {
            self.defer_history_action(move |this, cx| this.pilot_access(mode, cx), cx);
            return;
        }
        self.settings.access = mode;
        super::remember_access(mode, cx);
        self.save_settings(cx);
        cx.notify();
    }
    pub(crate) fn pilot_delivered(&self) -> &std::collections::HashSet<String> {
        &self.pilot_ui.delivered
    }
    pub(super) fn pilot_message_delivered(&mut self, id: String, cx: &mut Context<Self>) {
        if self.pilot_ui.sending.as_ref() == Some(&id) {
            self.pilot_ui.sending = None;
        }
        self.pilot_ui.delivered.insert(id);
        self.sync_pilot_pending(cx);
    }
    pub(super) fn pilot_message_failed(&mut self, id: String, error: String) {
        if self.pilot_ui.sending.as_ref() == Some(&id) {
            self.pilot_ui.sending = None;
        }
        self.pilot_ui.failed.push((id, error));
    }
    /// Stop pauses a Pilot's queue as it does a session's: the first message
    /// the user queued fails, which holds the outbox until Retry or Discard.
    /// The Pilot's own messages are not shown, so they never hold it.
    pub(super) fn pilot_pause_queue(&mut self) {
        let waiting = |m: &&Message| {
            !self.pilot_ui.delivered.contains(&m.id)
                && self.pilot_ui.sending.as_ref() != Some(&m.id)
        };
        if self
            .pilot_ui
            .pending
            .iter()
            .filter(waiting)
            .any(|m| m.error.is_some())
        {
            return;
        }
        if let Some(head) = self
            .pilot_ui
            .pending
            .iter()
            .filter(waiting)
            .find(|m| !m.internal)
        {
            let id = head.id.clone();
            self.pilot_ui.failed.push((
                id,
                "Paused because you stopped the turn. Retry to send it.".into(),
            ));
        }
    }
    /// A steer the turn ended before accepting fails, as a session's does,
    /// rather than being sent again as a new turn it may already be part of.
    pub(super) fn pilot_turn_ended(&mut self) {
        if let Some(id) = self.pilot_ui.sending.clone() {
            self.pilot_message_failed(id, "The turn ended before this message was accepted".into());
        }
    }
    pub(crate) fn pilot_take_failures(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.pilot_ui.failed)
    }
    pub(crate) fn pilot_model_options(&self) -> Vec<MenuItem> {
        let mut items: Vec<MenuAction> = Vec::new();
        if self.model_info().is_some_and(|m| !m.efforts.is_empty()) {
            items.push(
                MenuAction::new("reasoning", self.effort_setting_label())
                    .value(self.effort_label())
                    .submenu(self.effort_items()),
            );
        }
        if self.model_info().is_some_and(|m| m.fast) {
            items.push(MenuAction::new("fast", "Fast").toggle(self.settings.fast));
        }
        if let Some(model) = self.model_info().filter(|m| !m.tiers.is_empty()) {
            let mut tiers =
                vec![MenuAction::new("tier:", "Standard").checked(self.selected_tier().is_none())];
            tiers.extend(model.tiers.iter().map(|(id, name)| {
                MenuAction::new(format!("tier:{id}"), name.clone())
                    .checked(self.selected_tier() == Some(id.as_str()))
            }));
            items.push(
                MenuAction::new("service-tier", "Service Tier")
                    .value(
                        self.selected_tier()
                            .and_then(|id| model.tiers.iter().find(|(key, _)| key == id))
                            .map(|(_, label)| label.as_str())
                            .unwrap_or_else(|| self.selected_tier().unwrap_or("Standard"))
                            .to_owned(),
                    )
                    .submenu(tiers),
            );
        }
        if self.model_info().is_some_and(|m| m.thinking) {
            items.push(
                MenuAction::new("thinking", "Thinking")
                    .toggle(self.settings.thinking.unwrap_or(false)),
            );
        }
        if let Some(model) = self.model_info() {
            for control in &model.controls {
                if Kind::from_id(&self.summary.provider) == Kind::OpenCode && control.id == "agent"
                {
                    continue;
                }
                let selected = self
                    .settings
                    .model_settings
                    .get(&control.id)
                    .unwrap_or(&control.current);
                let label = match control.id.as_str() {
                    "effort" | "reasoning" => "Effort",
                    _ => &control.name,
                };
                if model_control_toggle(control) {
                    items.push(
                        MenuAction::new(format!("model-toggle:{}", control.id), label.to_owned())
                            .toggle(selected == "true"),
                    );
                    continue;
                }
                let choices = control
                    .choices
                    .iter()
                    .map(|(value, name)| {
                        let key =
                            serde_json::to_string(&(control.id.clone(), value.clone())).unwrap();
                        MenuAction::new(format!("model-setting:{key}"), name.clone())
                            .checked(selected == value)
                    })
                    .collect();
                items.push(
                    MenuAction::new(format!("model-control:{}", control.id), label.to_owned())
                        .value(
                            control
                                .choices
                                .iter()
                                .find(|(value, _)| value == selected)
                                .map(|(_, name)| name)
                                .unwrap_or(selected)
                                .clone(),
                        )
                        .submenu(choices),
                );
            }
        }
        items.sort_by_key(|action| {
            let key = action
                .id
                .strip_prefix("model-control:")
                .or_else(|| action.id.strip_prefix("model-toggle:"))
                .unwrap_or(&action.id);
            match key {
                "fast" => 0,
                "lead" => 1,
                "effort" => 2,
                "sidekick" => 3,
                "reasoning" if Kind::from_id(&self.summary.provider) == Kind::Codex => 5,
                "reasoning" => 4,
                "reasoningEffort" | "reasoning_effort" => 5,
                "service-tier" | "serviceTier" => 6,
                "thinking" => 7,
                "variant" => 8,
                "agent" => 9,
                "context" => 10,
                _ => 99,
            }
        });
        items.into_iter().map(MenuItem::from).collect()
    }
    pub(crate) fn pilot_pick_model_option(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.busy || self.stopping {
            return Err("Wait for the current reply before changing model settings".into());
        }
        self.menu_choice(id, cx);
        cx.emit(SessionChanged);
        Ok(())
    }
    pub(crate) fn pilot_config(
        &mut self,
        provider: Kind,
        model: Option<String>,
        values: std::collections::HashMap<String, String>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.busy || self.stopping {
            return Err("Wait for the current reply before changing models".into());
        }
        if self.summary.provider != provider.id() {
            self.summary.provider = provider.id().into();
            self.summary.provider_id = None;
            self.forget_roster_sent();
            self.catalog.clear();
        }
        self.model = model;
        self.settings.effort = super::preferred_effort(provider.id(), cx);
        self.settings.fast = false;
        self.settings.thinking = None;
        self.settings.service_tier = None;
        if let Some(context) = &mut self.context {
            context.window = None;
        }
        self.settings.model_settings = values;
        self.resolved_model = None;
        self.refresh_catalog(cx);
        self.save_settings(cx);
        cx.emit(SessionChanged);
        cx.notify();
        Ok(())
    }
    pub(super) fn render_pilot(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pilot = self.settings.pilot.as_ref().unwrap().pilot.clone();
        let status = self.pilot_status(cx);
        let name = pilot.label();
        // PilotHeader's greeting: it shows only before the first message.
        let body = if !self.summary.has_messages {
            let greeting = div().flex().flex_col().items_center().justify_center().px_6().py_12()
                .child(crate::pilots::avatar::avatar(&pilot.mascot, pilot.color, status, 56., false))
                .child(div().mt(px(-8.)).h(px(32.)).px(px(14.)).flex().items_center().rounded_full().border_1().border_color(content(0.14)).bg(content(0.06)).text_size(px(13.)).font_weight(gpui::FontWeight::SEMIBOLD).child(name))
                .child(div().mt_3().max_w(px(384.)).text_center().text_size(px(13.)).line_height(px(21.)).text_color(content(0.5)).child(if let Some(repo)=pilot.reviewed_repo(){format!("I review pull requests for {}. I learn from your comments on the ones I reviewed; see what I learned in Learned.",repo.split_once(':').map_or(repo,|(_,name)|name))}else if pilot.projects.is_empty(){"Add the projects I should work on in my settings, or just ask me something.".into()}else{format!("I can see every session, note and folder in {}. Ask what’s going on, or hand me work.",pilot.projects.iter().map(|p|std::path::Path::new(p).file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>().join(", "))}));
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(greeting)
                .into_any_element()
        } else {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(self.transcript.clone())
                .children(self.find_bar(cx))
                .into_any_element()
        };
        self.dictation_context(cx);
        let root = self.attachment_drop_target("pilot-chat", cx);
        self.dictation_keys(root, cx)
            .capture_action(cx.listener(|this, _: &input::Paste, _, cx| {
                if this.paste_attachments(cx) {
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .when_some(self.menu.as_ref(), |d, menu| {
                d.child(
                    menu_popover(&menu.menu, Anchor::Slot(self.anchor(menu.kind).clone()), cx)
                        .side(Side::Top)
                        .when(menu.kind == ComposerMenu::Account, |p| {
                            p.width(250.).max_height(260.)
                        }),
                )
            })
            .children(self.model_list_popover(cx))
            .child(body)
            .child(
                div()
                    .w_full()
                    .max_w(px(COMPOSER_COLUMN))
                    .mx_auto()
                    .px_1p5()
                    .pb_1p5()
                    .flex()
                    .flex_col()
                    // The shelves above the composer take its width.
                    .child(self.composer_anchor.probe())
                    .children(self.queued_internal(cx))
                    .children(self.usage_notice(true, cx))
                    .children(self.auth_notice(cx))
                    .child(self.background_shelf(window, cx))
                    .child(self.approval_shelf(window, cx))
                    .children(self.open_choices(cx))
                    .child({
                        let composer = div()
                            .child(self.pilot_composer_box(window, cx))
                            .child(self.pilot_composer_tools(cx))
                            .into_any_element();
                        let focus = self.input.focus_handle(cx);
                        let card = self.questions.front().map(|(card, _)| card);
                        self.question_overlay
                            .wrap(composer, card, &focus, window, cx)
                    }),
            )
            .into_any_element()
    }

    /// PilotChat's one-tap answers above the composer: glass buttons for the
    /// question that ends the chat, until an answer is queued.
    fn open_choices(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // An answer already on its way (picked here, typed, or from My Tasks)
        // takes the buttons away, so one question gets one answer.
        if self.pilot_ui.pending.iter().any(|m| !m.internal) {
            return None;
        }
        let options = self.transcript.read(cx).open_choices();
        if options.is_empty() {
            return None;
        }
        let transcript = self.transcript.clone();
        Some(
            div()
                .debug_selector(|| "pilot-open-choices".into())
                .mb_2()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(options.into_iter().enumerate().map(|(ix, option)| {
                    let transcript = transcript.clone();
                    let label = option.clone();
                    div()
                        .id(("pilot-open-choice", ix))
                        .debug_selector(move || format!("pilot-open-choice-{ix}"))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .h(px(30.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .rounded(px(9.))
                        .border_1()
                        .border_color(content(0.09))
                        .bg(content(0.06))
                        .text_size(px(13.))
                        .text_color(content(1.))
                        .hover(|s| s.bg(content(0.1)))
                        .child(label)
                        .on_click(move |_, _, cx| {
                            let option = option.clone();
                            transcript.update(cx, |t, cx| t.choose(option, cx));
                        })
                }))
                .into_any_element(),
        )
    }
    /// Messages Gespan queued for the Pilot while it is busy. They wait as one
    /// line above the composer, however many there are, so the conversation and
    /// the message box keep their room; a failed one shows its error with retry
    /// and discard.
    fn queued_internal(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let internal = || self.pilot_ui.pending.iter().filter(|m| m.internal);
        let mut rows = Vec::new();
        if let Some(message) = internal().find(|m| m.error.is_some()) {
            let retry = message.id.clone();
            let remove = retry.clone();
            rows.push(
                div()
                    .id("pilot-queue-failed")
                    .debug_selector(|| "pilot-queue-failed".into())
                    .mb_1()
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .max_w(px(440.))
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .border_1()
                            .border_color(content(0.15))
                            .bg(content(0.04))
                            .text_size(px(13.))
                            .text_color(content(0.6))
                            .child(internal_header(&message.text))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(content(0.4))
                                    .child(message.error.clone().unwrap_or_default()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        icon_button(
                                            "pilot-queue-retry",
                                            "Retry queued message",
                                            "refresh-cw",
                                        )
                                        .on_click(
                                            cx.listener(move |_, _, _, cx| {
                                                cx.emit(QueueChanged {
                                                    id: retry.clone(),
                                                    remove: false,
                                                })
                                            }),
                                        ),
                                    )
                                    .child(
                                        icon_button(
                                            "pilot-queue-discard",
                                            "Discard queued message",
                                            "close",
                                        )
                                        .on_click(
                                            cx.listener(move |_, _, _, cx| {
                                                cx.emit(QueueChanged {
                                                    id: remove.clone(),
                                                    remove: true,
                                                })
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .into_any_element(),
            );
        }
        let waiting: Vec<_> = internal().filter(|m| m.error.is_none()).collect();
        if let Some(first) = waiting.first() {
            let label = match waiting.len() {
                1 => format!("{} waiting", internal_header(&first.text)),
                n => format!("{n} updates waiting"),
            };
            rows.push(
                div()
                    .id("pilot-queued")
                    .debug_selector(|| "pilot-queued".into())
                    .mb_1()
                    .px(px(12.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .text_size(px(11.5))
                    .text_color(content(0.45))
                    .child(div().size(px(6.)).rounded_full().bg(content(0.3)))
                    .child(label)
                    .into_any_element(),
            );
        }
        rows
    }
    /// Whether the model list and a composer menu are open.
    #[cfg(test)]
    pub(crate) fn pilot_menus_open(&self) -> (bool, bool) {
        (self.pilot_ui.models.is_some(), self.menu.is_some())
    }
    /// `ModelPicker` with `hideSettings`: its trigger opens the model list.
    pub(super) fn toggle_pilot_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pilot_ui.models.is_some() {
            self.close_pilot_models(window, cx);
            return;
        }
        if self.no_agent_hint(cx).is_some() {
            return;
        }
        self.menu = None;
        self.completion
            .update(cx, |completion, cx| completion.dismiss(cx));
        self.git_picker = None;
        self.git_events = None;
        let provider = Kind::from_id(&self.summary.provider);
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
        let events = vec![cx.subscribe_in(
            &list,
            window,
            |this, _, picked: &ModelPicked, window, cx| {
                if this.apply_model_pick(picked, cx) {
                    this.close_pilot_models(window, cx);
                }
            },
        )];
        window.focus(&list.read(cx).search_focus(cx), cx);
        self.pilot_ui.models = Some((list, events));
        cx.notify();
    }
    pub(super) fn model_list_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (list, _) = self.pilot_ui.models.as_ref()?;
        let this = cx.entity().downgrade();
        Some(
            popover("composer-models", Anchor::Slot(self.model_anchor.clone()))
                .side(Side::Top)
                .align(Align::End)
                .width(310.)
                .height(442.)
                .on_dismiss(move |window, cx| {
                    let _ = this.update(cx, |this, cx| this.close_pilot_models(window, cx));
                })
                .child(list.clone())
                .into_any_element(),
        )
    }
    fn close_pilot_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pilot_ui.models = None;
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }
    /// ModelControlPills' select menus: effort (with fast and service tier
    /// grouped under it), then each provider control.
    pub(super) fn pilot_setting_menu(
        &self,
        ix: usize,
    ) -> (&'static str, Vec<MenuItem>, f32, MenuStyle) {
        let Some(model) = self.model_info() else {
            return ("Model setting", Vec::new(), 210., MenuStyle::Explorer);
        };
        let mut items = Vec::new();
        if ix == 0 {
            let group = |items: &mut Vec<MenuItem>, label: &str, rows: Vec<MenuAction>| {
                if !items.is_empty() {
                    items.push(MenuItem::Separator);
                }
                items.push(MenuItem::Header(label.to_owned().into()));
                items.extend(rows.into_iter().map(MenuItem::from));
            };
            if !model.efforts.is_empty() {
                group(&mut items, self.effort_setting_label(), self.effort_items());
            }
            if model.fast {
                group(
                    &mut items,
                    "Fast",
                    vec![
                        MenuAction::new("fast:on", "On").checked(self.settings.fast),
                        MenuAction::new("fast:off", "Off").checked(!self.settings.fast),
                    ],
                );
            }
            if !model.tiers.is_empty() {
                let mut tiers = vec![
                    MenuAction::new("tier:", "Standard").checked(self.selected_tier().is_none()),
                ];
                tiers.extend(model.tiers.iter().map(|(id, name)| {
                    MenuAction::new(format!("tier:{id}"), name.clone())
                        .checked(self.selected_tier() == Some(id.as_str()))
                }));
                group(&mut items, "Service Tier", tiers);
            }
            if items
                .iter()
                .filter(|i| matches!(i, MenuItem::Header(_)))
                .count()
                == 1
            {
                items.retain(|i| !matches!(i, MenuItem::Header(_)));
            }
            return ("Effort", items, 210., MenuStyle::Explorer);
        }
        if let Some(control) = model.controls.get(ix - 1) {
            let selected = self
                .settings
                .model_settings
                .get(&control.id)
                .unwrap_or(&control.current);
            items.extend(control.choices.iter().map(|(value, name)| {
                let key = serde_json::to_string(&(control.id.clone(), value.clone())).unwrap();
                MenuItem::from(
                    MenuAction::new(format!("model-setting:{key}"), name.clone())
                        .checked(selected == value),
                )
            }));
        }
        ("Model setting", items, 210., MenuStyle::Explorer)
    }
    /// Whether the Pilot chat's send button sends: a message, and a coding
    /// agent detected.
    pub(crate) fn pilot_send_ready(&self, cx: &gpui::App) -> bool {
        self.loaded
            && !self.attaching
            && self.no_agent_hint(cx).is_none()
            && (!self.input.read(cx).content.trim().is_empty() || !self.attachments.is_empty())
    }
    /// Whether the send button stops the running turn instead: it is busy and
    /// there is nothing to send, as in a session's composer.
    pub(crate) fn pilot_stoppable(&self, cx: &gpui::App) -> bool {
        self.responding()
            && self.input.read(cx).content.trim().is_empty()
            && self.attachments.is_empty()
    }
    /// The send button: Stop while a turn runs and nothing is typed.
    pub(crate) fn pilot_send_or_stop(&mut self, cx: &mut Context<Self>) {
        if self.pilot_stoppable(cx) {
            self.stop(cx);
        } else if self.pilot_send_ready(cx) {
            self.send(cx);
        }
    }
    /// The form's box: the field and send, as `PilotComposer` lays them out
    /// when it has controls.
    fn pilot_composer_box(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let runner = self.composer_runner(cx);
        let focused = self.input.focus_handle(cx).contains_focused(window, cx);
        let stoppable = self.pilot_stoppable(cx);
        let ready = self.pilot_send_ready(cx) || stoppable;
        let no_agent = (!stoppable).then(|| self.no_agent_hint(cx)).flatten();
        div()
            .id("pilot-composer")
            .debug_selector(|| "pilot-composer".into())
            .relative()
            .rounded_lg()
            .border_1()
            .border_color(content(if focused { 0.2 } else { 0.1 }))
            .when(self.file_drag, |d| {
                d.border_color(accent_color().opacity(0.6))
            })
            .bg(content(0.03))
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
            .child(self.composer_anchor.probe())
            .children(runner)
            .children(self.attachment_chips(cx))
            .children(dictation::bar(&self.dictation, &self.input, cx))
            .child(
                // Even padding centres send beside one line, and keeps it at
                // the bottom as the text grows.
                div()
                    .flex()
                    .items_end()
                    .gap_1p5()
                    .p(px(5.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .self_center()
                            .px_1p5()
                            .py_1()
                            .child(self.input.clone()),
                    )
                    .child(
                        div()
                            .id("pilot-send")
                            .debug_selector(|| "pilot-send".into())
                            .role(Role::Button)
                            .aria_label(if stoppable { "Stop" } else { "Send" })
                            .flex_shrink_0()
                            .size(px(26.))
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when_some(no_agent, |d, hint| {
                                d.aria_description(hint).tooltip(move |_, cx| {
                                    cx.new(|_| super::HintTooltip(hint)).into()
                                })
                            })
                            .bg(white(if ready { 1. } else { 0.3 }))
                            .when(ready, |d| d.hover(|s| s.bg(white(0.9))))
                            .map(|d| {
                                let ink = black(if ready { 1. } else { 0.4 });
                                if stoppable {
                                    d.child(div().size(px(10.)).rounded(px(2.)).bg(ink))
                                } else {
                                    d.child(icon("pilot-arrow-up", 14.).text_color(ink))
                                }
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| this.pilot_send_or_stop(cx))),
                    ),
            )
            .children(self.attachment_drop_overlay(8.))
            .into_any_element()
    }
    pub(super) fn model_controls(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let text_control = |id: SharedString, open: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .flex_shrink_0()
                .h(px(26.))
                .min_w_0()
                .px_1p5()
                .gap_1p5()
                .rounded_md()
                .flex()
                .items_center()
                .text_size(px(12.))
                .text_color(content(if open { 1. } else { 0.55 }))
                .when(open, |d| d.bg(content(0.08)))
                .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let model = self.model_info().cloned();
        let mut pills: Vec<AnyElement> = Vec::new();
        if let Some(model) = &model {
            let anchors = 1 + model.controls.len();
            if self.pilot_ui.setting_anchors.len() < anchors {
                self.pilot_ui
                    .setting_anchors
                    .resize_with(anchors, AnchorSlot::default);
            }
            let grouped = !model.efforts.is_empty() || !model.tiers.is_empty();
            if grouped {
                let open = self.menu_is(ComposerMenu::Setting(0));
                let (glyph, label, value) = if model.efforts.is_empty() {
                    (
                        "zap",
                        "Service Tier",
                        self.selected_tier()
                            .and_then(|id| model.tiers.iter().find(|(t, _)| t == id))
                            .map_or("Standard".into(), |(_, name)| name.clone()),
                    )
                } else {
                    (
                        "gauge",
                        self.effort_setting_label(),
                        self.effort_label().to_string(),
                    )
                };
                pills.push(
                    text_control("pilot-effort".into(), open)
                        .max_w(px(112.))
                        .aria_label(format!("{label}: {value}"))
                        .aria_expanded(open)
                        .child(self.pilot_ui.setting_anchors[0].probe())
                        .child(icon(glyph, 14.).text_color(content(if open { 1. } else { 0.55 })))
                        .child(div().min_w_0().truncate().child(value))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_menu(ComposerMenu::Setting(0), window, cx)
                        }))
                        .into_any_element(),
                );
            }
            if model.fast && !grouped {
                let on = self.settings.fast;
                pills.push(
                    text_control("pilot-fast".into(), false)
                        .aria_label(format!("Fast mode: {}", if on { "On" } else { "Off" }))
                        .child(div().when(!on, |d| d.opacity(0.5)).child("Fast"))
                        .on_click(cx.listener(|this, _, _, cx| this.menu_choice("fast", cx)))
                        .into_any_element(),
                );
            }
            if model.thinking {
                let on = self.settings.thinking.unwrap_or(false);
                pills.push(
                    text_control("pilot-thinking".into(), false)
                        .aria_label(format!("Thinking: {}", if on { "On" } else { "Off" }))
                        .child(div().when(!on, |d| d.opacity(0.5)).child("Thinking"))
                        .on_click(cx.listener(|this, _, _, cx| this.menu_choice("thinking", cx)))
                        .into_any_element(),
                );
            }
            for (ix, control) in model.controls.iter().enumerate() {
                if Kind::from_id(&self.summary.provider) == Kind::OpenCode && control.id == "agent"
                {
                    continue;
                }
                let kind = ComposerMenu::Setting(ix + 1);
                let toggle = model_control_toggle(control);
                let open = !toggle && self.menu_is(kind);
                let selected = self
                    .settings
                    .model_settings
                    .get(&control.id)
                    .unwrap_or(&control.current);
                let value = control
                    .choices
                    .iter()
                    .find(|(value, _)| value == selected)
                    .map_or(selected.clone(), |(_, name)| name.clone());
                let toggle_id = format!("model-toggle:{}", control.id);
                let on = selected == "true";
                let title = if toggle {
                    format!("{}: {}", control.name, if on { "On" } else { "Off" })
                } else {
                    format!("{}: {value}", control.name)
                };
                pills.push(
                    text_control(format!("pilot-control-{ix}").into(), open)
                        .max_w(px(112.))
                        .aria_label(title)
                        .when(!toggle, |d| {
                            d.aria_expanded(open)
                                .child(self.pilot_ui.setting_anchors[ix + 1].probe())
                        })
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .when(toggle && !on, |d| d.opacity(0.5))
                                .child(if toggle { control.name.clone() } else { value }),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if toggle {
                                this.menu_choice(&toggle_id, cx);
                            } else {
                                this.toggle_menu(kind, window, cx);
                            }
                        }))
                        .into_any_element(),
                );
            }
        }
        pills
    }
    /// Under the box: attach and emoji on the left, the model, its settings
    /// and the context meter on the right, the last lined up under send.
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn pilot_composer_tools(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tool = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .group(id)
                .flex_shrink_0()
                .size(px(26.))
                .rounded_md()
                .flex()
                .items_center()
                .justify_center()
                .hover(|s| s.bg(content(0.08)))
        };
        let text_control = |id: SharedString, open: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .flex_shrink_0()
                .h(px(26.))
                .min_w_0()
                .px_1p5()
                .gap_1p5()
                .rounded_md()
                .flex()
                .items_center()
                .text_size(px(12.))
                .text_color(content(if open { 1. } else { 0.55 }))
                .when(open, |d| d.bg(content(0.08)))
                .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let pills = self.model_controls(cx);
        let models_open = self.pilot_ui.models.is_some();
        let ratio = self.context.and_then(|usage| usage.ratio());
        let headline = ratio
            .map(|r| format!("{:.0}% context used", r * 100.))
            .unwrap_or_else(|| "No context used yet".into());
        let detail = self.context.map(|usage| {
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
            .gap(px(2.))
            .pt_1()
            .pl_1()
            .pr_1p5()
            .child(
                tool("pilot-attach", "Attach files")
                    .debug_selector(|| "pilot-attach".into())
                    .child(
                        icon("pilot-attach", 17.)
                            .text_color(content(0.55))
                            .group_hover("pilot-attach", |s| s.text_color(content(1.))),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.choose_attachments(cx))),
            )
            .child(
                tool("pilot-emoji", "Add emoji")
                    .when(self.pilot_ui.emoji, |d| d.bg(content(0.08)))
                    .child(
                        icon("smile", 13.)
                            .text_color(content(if self.pilot_ui.emoji { 1. } else { 0.55 }))
                            .group_hover("pilot-emoji", |s| s.text_color(content(1.))),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if cfg!(target_os = "macos") {
                            window.focus(&this.input.focus_handle(cx), cx);
                            window.show_character_palette();
                            return;
                        }
                        this.pilot_ui.emoji = !this.pilot_ui.emoji;
                        cx.notify();
                    })),
            )
            .child(dictation::mic_button(
                &self.dictation,
                &self.input,
                dictation::MicStyle::Bare,
                cx,
            ))
            .when(self.pilot_ui.emoji, |d| {
                d.child(
                    div().flex().gap_1().children(
                        ["👍", "❤️", "🙂", "🎉", "👀", "✨", "🙏", "🚀"]
                            .into_iter()
                            .enumerate()
                            .map(|(ix, emoji)| {
                                div()
                                    .id(("pilot-emoji", ix))
                                    .text_size(px(18.))
                                    .rounded_md()
                                    .hover(|s| s.bg(content(0.1)))
                                    .child(emoji)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.input.update(cx, |i, cx| {
                                            i.replace_text_in_range(None, emoji, window, cx)
                                        });
                                        this.pilot_ui.emoji = false;
                                        cx.notify();
                                    }))
                            }),
                    ),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(self.watch_chip(cx))
                    .child(
                        text_control("pilot-model".into(), models_open)
                            .min_w_0()
                            .max_w(px(220.))
                            .flex_shrink(1.)
                            .debug_selector(|| "pilot-model".into())
                            .when_some(self.no_agent_hint(cx), |d, hint| {
                                d.aria_description(hint).opacity(0.5).tooltip(move |_, cx| {
                                    cx.new(|_| super::HintTooltip(hint)).into()
                                })
                            })
                            .aria_label(format!(
                                "{}, {}",
                                Kind::from_id(&self.summary.provider).label(),
                                self.model_label()
                            ))
                            .aria_expanded(models_open)
                            .child(self.model_anchor.probe())
                            .child(provider_icon(&self.summary.provider, 14.))
                            .child(div().min_w_0().truncate().child(self.model_label()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.no_agent_hint(cx).is_some() {
                                    this.open_agent_settings(window, cx);
                                } else {
                                    this.toggle_pilot_models(window, cx)
                                }
                            })),
                    )
                    .children(pills)
                    .child(
                        // A Pilot is one long conversation; this is how full its
                        // current thread is. It rotates threads itself.
                        div()
                            .id("pilot-context-meter")
                            .role(Role::Image)
                            .aria_label(format!(
                                "{headline}{}",
                                detail
                                    .as_ref()
                                    .map(|s| format!(", {s}"))
                                    .unwrap_or_default()
                            ))
                            .flex_shrink_0()
                            .size(px(26.))
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(content(0.08)))
                            .child(self.context_anchor.probe())
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                this.context_hovered = *hovered;
                                cx.notify();
                            }))
                            .child(crate::context_meter::ring(ratio.unwrap_or(0.)))
                            .when(self.context_hovered, |d| {
                                d.child(
                                    popover(
                                        "pilot-context-tooltip",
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
                    ),
            )
            .into_any_element()
    }
}

/// What a queued internal message is called in the chat: an automation's run
/// by its automation, anything else a completion update.
pub(crate) fn internal_header(text: &str) -> String {
    text.lines()
        .next()
        .and_then(|line| line.strip_prefix("[Automation: ")?.strip_suffix(']'))
        .filter(|name| !name.trim().is_empty())
        .map_or_else(
            || "Completion update".into(),
            |name| format!("Automation: {name}"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::{store::Store, transcript::Transcript};
    use gpui::TestAppContext;
    use serde_json::json;
    use std::sync::Mutex;

    #[gpui::test]
    fn long_reports_preserve_card_and_follow_up_positions(cx: &mut TestAppContext) {
        for report in [
            "x".repeat(gespan_core::transcript::ROW_BYTES + 1),
            "A finding\n".repeat(26),
            "**Habit report**\n\n🙂 café 漢字\n\n".repeat(100),
        ] {
            let mut store = Store::open_gespan(Path::new(":memory:")).unwrap();
            let session = store.create("codex", "/project").unwrap();
            let mut history = Transcript::default();
            history.begin("user");
            history.append("Earlier question");
            history.begin("assistant");
            history.append("Earlier reply");
            store.write_rows(session.id, 0, &history.rows).unwrap();
            let chat = cx.new(|cx| Conversation::new(session, Arc::new(Mutex::new(store)), cx));
            chat.update(cx, |chat, cx| {
                chat.loaded = true;
                chat.transcript
                    .update(cx, |view, cx| view.patch(0, history.rows.clone(), cx));
                chat.pilot_post("assistant", report.clone(), cx).unwrap();
                let card_index = chat.pilot_rows(cx).len();
                let mut card = json!({
                    "id":"report-card", "type":"document", "documentId":"report-document",
                    "title":"Bug triage", "summary":"Detailed findings 🙂. ".repeat(200),
                });
                chat.pilot_post("pilot-card", card.to_string(), cx).unwrap();
                card["title"] = json!("Updated bug triage");
                chat.pilot_patch_card(card_index, "report-card", card.clone(), cx)
                    .unwrap();
                chat.pilot_post("assistant", "Another report".into(), cx)
                    .unwrap();

                let rows = chat.pilot_rows(cx);
                assert_eq!(&rows[..history.rows.len()], history.rows);
                assert_eq!(
                    rows[history.rows.len()..card_index]
                        .iter()
                        .map(|row| row.text.as_str())
                        .collect::<String>(),
                    report,
                );
                assert!(
                    rows.iter()
                        .filter(|row| row.role == "assistant")
                        .all(|row| {
                            row.text.len() <= gespan_core::transcript::ROW_BYTES
                                && row.text.matches('\n').count() <= 12
                        })
                );
                assert_eq!(
                    rows.iter().filter(|row| row.role == "pilot-card").count(),
                    1
                );
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&rows[card_index].text).unwrap(),
                    card,
                );
                assert_eq!(rows.last().unwrap().text, "Another report");
                let mut reloaded = locked(&chat.store)
                    .unwrap()
                    .load(chat.summary.id)
                    .unwrap()
                    .rows;
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&reloaded[card_index].text).unwrap(),
                    card,
                );
                // Restoring the card id can change JSON object field order.
                reloaded[card_index].text = rows[card_index].text.clone();
                assert_eq!(
                    reloaded, rows,
                    "reloading keeps the displayed rows and their message boundaries",
                );
            });
        }
    }
}
