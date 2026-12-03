use super::*;
use crate::glass;
use chrono::{Local, TimeZone};

/// One labelled row for a trigger property: its name and what it does on the
/// left, its field on the right, and why its value can't be saved, if so.
fn trigger_property_row(
    trigger: usize,
    row: usize,
    property: &TriggerProperty,
    input: &Entity<Input>,
    cx: &App,
) -> AnyElement {
    let error = automations::trigger_property_error(property, &input.read(cx).content);
    let selector = format!("trigger-{trigger}-{}", property.key);
    div()
        .debug_selector(move || selector)
        .when(row > 0, |d| d.border_t_1().border_color(content(0.08)))
        .px(px(12.))
        .py(px(8.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(16.))
        .gap_y(px(6.))
        .child(
            div()
                .flex_1()
                .min_w(px(140.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(content(0.8))
                        .child(property.label),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(content(0.45))
                        .child(property.hint),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(160.))
                .max_w(px(280.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .bg(content(0.08))
                        .border_1()
                        .border_color(if error.is_some() {
                            gpui::Hsla::from(rgb(0xf87171))
                        } else {
                            content(0.12)
                        })
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .child(input.clone()),
                )
                .when_some(error, |d, error| {
                    d.child(
                        div()
                            .id(SharedString::from(format!(
                                "trigger-{trigger}-{}-error",
                                property.key
                            )))
                            .role(Role::Alert)
                            .aria_label(error)
                            .text_size(px(11.))
                            .text_color(rgb(0xfca5a5))
                            .child(error),
                    )
                }),
        )
        .into_any_element()
}

pub(super) fn toggle(id: impl Into<gpui::ElementId>, on: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(if on {
            "Pause automation"
        } else {
            "Enable automation"
        })
        .cursor_pointer()
        .w(px(30.))
        .h(px(18.))
        .flex_shrink_0()
        .rounded_full()
        .px(px(2.))
        .flex()
        .items_center()
        .when(on, |d| d.bg(accent_color()).justify_end())
        .when(!on, |d| {
            d.bg(if is_light() {
                content(0.2)
            } else {
                white(0.14)
            })
        })
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(rgb(0xffffff))
                .shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(1.), black(0.4)).blur_radius(px(3.)),
                ]),
        )
}
fn options(values: &[(&str, &str)]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}
pub(super) fn events(kind: &str) -> Vec<(String, String)> {
    options(match kind {
        "time" => &[
            ("hourly", "Hourly"),
            ("daily", "Daily"),
            ("weekdays", "Weekdays"),
            ("weekly", "Weekly"),
        ],
        "github" => &[
            ("draft_opened", "Draft opened"),
            ("pull_request_opened", "Pull request opened"),
            ("issue_opened", "Issue opened"),
            ("pull_request_comment", "Pull request comment"),
            ("pull_request_review_command", "Comment asks for a review"),
            ("pull_request_review_requested", "Review requested"),
            ("check_failed", "Check failed"),
            ("pull_request_merged", "Pull request merged"),
            ("issue_assigned", "Issue assigned"),
        ],
        "gitlab" => &[
            ("merge_request_opened", "Merge request opened"),
            ("merge_request_comment", "Merge request comment"),
            ("merge_request_review_command", "Comment asks for a review"),
            ("issue_opened", "Issue opened"),
        ],
        "linear" => &[("issue_created", "Issue created")],
        "jira" => &[("issue_created", "Issue appeared")],
        "azuredevops" => &[
            ("pull_request_appeared", "Pull request appeared"),
            ("work_item_appeared", "Work item appeared"),
        ],
        _ => &[],
    })
}
/// The Working copy setting's label, also shown on the Runs in project card.
pub(super) fn workspace_label(mode: &str) -> &'static str {
    match mode {
        "worktree" => "Fresh worktree",
        "existing" => "Existing worktree",
        _ => "Current",
    }
}
/// What a run can do. A review automation can't wake a Pilot.
fn action_options(review: bool) -> Vec<(String, String)> {
    if review {
        options(&[("session", "Start a session")])
    } else {
        options(&[("session", "Start a session"), ("pilot", "Wake a Pilot")])
    }
}
/// The access mode's label, also shown on the Agent card.
pub(super) fn access_label(mode: &str) -> &'static str {
    match mode {
        "read-only" => "Read-only",
        "supervised" => "Supervised",
        "auto-accept-edits" => "Auto-accept edits",
        "full-access" => "Full access",
        _ => "Auto",
    }
}
/// The access mode a run gets: a review always runs read-only, whatever mode
/// a legacy automation stored.
pub(super) fn effective_mode(draft: &AutomationUpsert) -> &str {
    if draft.review_results.is_some() {
        "read-only"
    } else {
        &draft.runtime_mode
    }
}
/// Why the access chip is locked, shown as its tooltip.
pub(super) fn access_hint(draft: &AutomationUpsert) -> Option<&'static str> {
    (draft.harness != "fx" && draft.review_results.is_some())
        .then_some("Reviews always run read-only")
}
pub(super) fn is_effort(id: &str) -> bool {
    matches!(
        id,
        "reasoningEffort" | "reasoning_effort" | "effort" | "reasoning"
    )
}
/// The saved reasoning effort, for when the model's controls have not loaded.
pub(super) fn saved_effort(draft: &AutomationUpsert) -> Option<String> {
    ["reasoningEffort", "reasoning_effort", "effort", "reasoning"]
        .iter()
        .find_map(|key| draft.model_settings.get(*key))
        .filter(|value| !value.is_empty())
        .map(|value| effort_name(value))
}
fn section(label: &'static str) -> gpui::Div {
    glass::eyebrow(label).px(px(4.))
}
/// The glass card a settings section's rows sit in.
fn panel() -> gpui::Div {
    glass::card().overflow_hidden()
}
fn settings_row(label: &'static str, hint: &'static str, control: impl IntoElement) -> gpui::Div {
    div()
        .min_h(px(54.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(glass::hairline())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(content(0.75))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(content(0.4))
                        .child(hint),
                ),
        )
        .child(control)
}
impl Editor {
    /// Switch the agent and model; a review's Results that the new agent
    /// can't deliver fall back to keeping the review in Gespan.
    pub(super) fn set_model(&mut self, kind: Kind, model: Option<String>, cx: &mut App) {
        let current = gespan_core::store::native_model(&self.draft.model, &self.draft.harness);
        let picked = model
            .as_deref()
            .and_then(|model| gespan_core::store::native_model(model, kind.id()));
        if Kind::from_id(&self.draft.harness) == kind && current == picked {
            return;
        }
        self.draft.harness = kind.id().into();
        self.draft.model = model.unwrap_or_default();
        if self
            .draft
            .review_results
            .is_some_and(|r| !review_setup::results_for(&self.draft.harness).contains(&r))
        {
            self.draft.review_results = Some(gespan_core::review_policy::ReviewResults::Gespan);
        }
        self.completion
            .update(cx, |completion, cx| completion.set_provider(kind.id(), cx));
        self.dirty = true;
    }
}
impl Automations {
    /// The project this automation runs in, under its name: a labelled field
    /// that opens the project picker on click, Enter, Space or Down, and a
    /// Tab stop of its own. Once saved it shows a lock, and picking a project
    /// duplicates the automation there instead of moving it. It keeps room for the name, and its row wraps it
    /// onto a line of its own when the editor is narrow.
    fn render_project_control(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let cwd = self
            .editor
            .as_ref()
            .map(|e| e.draft.cwd.clone())
            .unwrap_or_default();
        let open = self.project_picker.is_some();
        // A saved automation keeps its project; the control then duplicates.
        let frozen = self.editor.as_ref().is_some_and(|e| e.saved);
        let name: SharedString = if cwd.is_empty() {
            "Choose project".into()
        } else {
            self.project_label(&cwd).into()
        };
        div()
            .id("automation-project")
            .debug_selector(|| "automation-project".into())
            .role(Role::Button)
            .aria_label(self.project_control_label())
            .aria_description(if frozen {
                format!(
                    "{cwd}. Fixed for this automation. Opens a picker to duplicate it into another project"
                )
            } else if cwd.is_empty() {
                "Choose the project this automation runs in".to_string()
            } else {
                format!("{cwd}. Choose the project this automation runs in")
            })
            .aria_expanded(open)
            .track_focus(&self.project_focus)
            .tab_index(0)
            .relative()
            .flex_shrink(1.)
            .min_w(px(168.))
            .max_w(px(360.))
            .h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(content(if open { 0.3 } else { 0.12 }))
            .bg(content(if open { 0.1 } else { 0.06 }))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .cursor_pointer()
            .hover(|s| s.bg(content(0.1)).border_color(content(0.2)))
            // A clear ring, so Tab visibly lands here.
            .focus_visible(|s| s.border_color(accent_color()).bg(content(0.1)))
            .child(self.project_anchor.probe())
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(content(0.5))
                    .child("Project"),
            )
            .child(div().flex_shrink_0().child(self.project_mark(&cwd, 14.)))
            .child(
                div()
                    .debug_selector(|| "automation-project-name".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(content(if cwd.is_empty() { 0.6 } else { 0.95 }))
                    .child(name),
            )
            .child(
                icon(if frozen { "lock" } else { "chevron-down" }, 12.)
                    .flex_shrink_0()
                    .text_color(content(0.55)),
            )
            .on_click(cx.listener(|this, _, window, cx| this.choose_project(window, cx)))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                // Like the app's other menu triggers: Enter, Space or Down.
                // Opening moves focus to the picker, so the key-up click GPUI
                // would synthesize for Enter and Space never fires as well.
                if matches!(event.keystroke.key.as_str(), "enter" | "space" | "down")
                    && !event.keystroke.modifiers.modified()
                {
                    this.choose_project(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }))
    }
    fn select_control(
        &self,
        id: impl Into<gpui::ElementId>,
        label: String,
        field: Choice,
        values: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let anchor = AnchorSlot::default();
        let captured = anchor.clone();
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .relative()
            .h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .bg(content(0.1))
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(content(1.))
            .hover(|s| s.bg(content(0.14)))
            .child(anchor.probe())
            .when(matches!(field, Choice::Access), |d| {
                let mode = self
                    .editor
                    .as_ref()
                    .map(|e| e.draft.runtime_mode.as_str())
                    .unwrap_or("auto");
                d.child(icon(
                    match mode {
                        "supervised" => "lock",
                        "auto-accept-edits" => "pencil",
                        "full-access" => "shield",
                        _ => "sparkles",
                    },
                    14.,
                ))
            })
            .child(label)
            .child(icon("chevron-down", 12.).text_color(content(0.45)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if matches!(field, Choice::Conversation)
                    && this
                        .editor
                        .as_ref()
                        .is_some_and(|e| e.draft.workspace_mode == "worktree")
                {
                    return;
                }
                this.choice = Some(ChoiceMenu {
                    field: field.clone(),
                    options: values.clone(),
                    anchor: captured.clone(),
                });
                this.trigger_menu = None;
                this.models = None;
                this.project_picker = None;
                cx.notify();
            }))
    }
    pub(super) fn apply_choice(&mut self, field: Choice, value: String, cx: &mut Context<Self>) {
        if matches!(
            field,
            Choice::SetupRepo | Choice::SetupWhich | Choice::SetupResults
        ) {
            self.apply_setup_choice(field, value);
            cx.notify();
            return;
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        let review = editor.draft.review_results.is_some();
        // A review can't wake a Pilot (core refuses it) and always runs
        // read-only, and Results is only a review's. These change nothing.
        if (review && matches!(field, Choice::Access))
            || (review && matches!(field, Choice::Action) && value == "pilot")
            || (!review && matches!(field, Choice::Results))
        {
            return;
        }
        match field {
            // The session settings stay in the draft while a Pilot is chosen,
            // so switching back shows them as they were.
            Choice::Action => {
                editor.draft.action = if value == "pilot" {
                    AutomationAction::Pilot {
                        pilot_id: editor
                            .last_pilot
                            .clone()
                            .filter(|id| self.pilots.iter().any(|(pilot, _)| pilot == id))
                            .or_else(|| self.pilots.first().map(|(id, _)| id.clone()))
                            .unwrap_or_default(),
                    }
                } else {
                    AutomationAction::Session
                };
            }
            Choice::Pilot => {
                editor.last_pilot = Some(value.clone());
                editor.draft.action = AutomationAction::Pilot { pilot_id: value };
            }
            Choice::Access => editor.draft.runtime_mode = value,
            Choice::Workspace => {
                editor.draft.workspace_mode = value;
                editor.draft.worktree_cwd.clear();
                if editor.draft.workspace_mode == "worktree" {
                    editor.draft.reuse_session = false;
                }
            }
            Choice::Conversation => editor.draft.reuse_session = value == "reuse",
            Choice::Folder => editor.draft.session_folder_id = value,
            Choice::Grace => editor.draft.missed_run_grace_minutes = value.parse().unwrap_or(720),
            Choice::ModelSetting(key) => {
                set_control_value(&mut editor.draft, key, value);
            }
            Choice::AddTrigger => {
                if let Some((kind, event)) = value.split_once(':') {
                    let triggers = editor.draft.triggers.get_or_insert_with(Vec::new);
                    if triggers.len() < 20 {
                        triggers.push(AutomationTrigger::new(kind, event));
                    }
                }
            }
            Choice::TriggerEvent(id) | Choice::Schedule(id) => {
                if let Some(trigger) = editor
                    .draft
                    .triggers
                    .as_mut()
                    .and_then(|ts| ts.iter_mut().find(|t| t.id == id))
                {
                    trigger.event = value.clone();
                    if trigger.kind == "time" {
                        trigger.schedule_kind = value;
                    }
                }
            }
            Choice::Minute(id) => {
                if let Some(trigger) = editor
                    .draft
                    .triggers
                    .as_mut()
                    .and_then(|ts| ts.iter_mut().find(|t| t.id == id))
                {
                    trigger.minute = value.parse().unwrap_or(0);
                }
            }
            Choice::Time(id) => {
                if let Some(trigger) = editor
                    .draft
                    .triggers
                    .as_mut()
                    .and_then(|ts| ts.iter_mut().find(|t| t.id == id))
                {
                    trigger.time = value.clone();
                }
                if let Some(fields) = editor.fields.iter().find(|f| f.id == id) {
                    fields
                        .time
                        .update(cx, |input, cx| input.set_text(value, cx));
                }
            }
            Choice::Weekday(id) => {
                if let Some(trigger) = editor
                    .draft
                    .triggers
                    .as_mut()
                    .and_then(|ts| ts.iter_mut().find(|t| t.id == id))
                {
                    trigger.day_of_week = value.parse().unwrap_or(1);
                }
            }
            // Handled above: the review sheet has no editor.
            Choice::SetupRepo | Choice::SetupWhich | Choice::SetupResults => {}
            Choice::Results => {
                if let Some(results) = review_setup::results_from_id(&value)
                    && review_setup::results_for(&editor.draft.harness).contains(&results)
                {
                    editor.draft.review_results = Some(results);
                }
            }
            Choice::ReviewWhen => {
                let repo = self
                    .automations
                    .iter()
                    .find(|automation| Some(&automation.id) == self.selected.as_ref())
                    .and_then(|automation| system::reviewed_repo(automation).map(str::to_string));
                let which = review_setup::WHICH
                    .iter()
                    .find(|(_, id, _)| *id == value)
                    .map(|(which, ..)| *which);
                if let (Some(repo), Some(which)) = (repo, which)
                    && let Ok(triggers) = system::review_triggers(&repo, which)
                {
                    editor.draft.triggers = Some(triggers);
                    editor
                        .draft
                        .sync_triggers(gespan_core::time::now_ms() as i64);
                }
            }
        }
        editor.dirty = true;
        self.choice = None;
        self.rebuild_trigger_fields(cx);
        cx.notify();
    }
    pub(super) fn render_model_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = &self.editor else {
            return div().into_any_element();
        };
        if cx
            .try_global::<crate::settings::Preferences>()
            .is_some_and(|p| p.model_controls == "beside")
            || self.model_controls.is_empty()
        {
            return div().into_any_element();
        }
        div()
            .p(px(8.))
            .border_b_1()
            .border_color(content(0.08))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(
                self.model_controls
                    .iter()
                    .enumerate()
                    .map(|(index, control)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .text_size(px(12.))
                            .text_color(content(0.7))
                            .child(control.name.clone())
                            .child(self.select_control(
                                ("automation-model-menu-setting", index),
                                control_label(control, &editor.draft),
                                Choice::ModelSetting(control.id.clone()),
                                control.choices.clone(),
                                cx,
                            ))
                    }),
            )
            .into_any_element()
    }
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render_trigger(
        &self,
        trigger: &AutomationTrigger,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fields = self
            .editor
            .as_ref()
            .and_then(|e| e.fields.iter().find(|f| f.id == trigger.id));
        let id = trigger.id.clone();
        let mut sentence = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(6.))
            .gap_y(px(4.))
            .text_size(px(13.))
            .text_color(content(0.7));
        if trigger.kind == "time" {
            let prefix = match trigger.schedule_kind.as_str() {
                "hourly" => "Every hour at",
                "daily" => "Every day at",
                "weekly" => "Every week on",
                _ => "Every weekday at",
            };
            let frequency_anchor = AnchorSlot::default();
            let captured = frequency_anchor.clone();
            let schedule_id = id.clone();
            // The schedule reads as one sentence. Keep frequency editable
            // without adding an extra pill to the sentence.
            sentence = sentence.child(
                div()
                    .id(("trigger-frequency", index))
                    .relative()
                    .role(Role::Button)
                    .aria_label(format!("Schedule: {prefix}"))
                    .rounded(px(3.))
                    .hover(|s| s.bg(content(0.05)))
                    .child(frequency_anchor.probe())
                    .child(prefix)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choice = Some(ChoiceMenu {
                            field: Choice::Schedule(schedule_id.clone()),
                            options: events("time"),
                            anchor: captured.clone(),
                        });
                        cx.notify();
                    })),
            );
            if trigger.schedule_kind == "weekly" {
                sentence = sentence
                    .child(
                        self.select_control(
                            ("trigger-day", index),
                            automations::WEEKDAYS
                                .get(trigger.day_of_week as usize)
                                .unwrap_or(&"Monday")
                                .to_string(),
                            Choice::Weekday(id.clone()),
                            automations::WEEKDAYS
                                .iter()
                                .enumerate()
                                .map(|(i, s)| (i.to_string(), s.to_string()))
                                .collect(),
                            cx,
                        ),
                    )
                    .child("at");
            }
            let mut preview_trigger = trigger.clone();
            if let Some(fields) = fields {
                preview_trigger.time = fields.time.read(cx).content.to_string();
            }
            if trigger.schedule_kind == "hourly" {
                sentence = sentence.child(
                    self.select_control(
                        ("trigger-minute", index),
                        format!(":{:02}", trigger.minute),
                        Choice::Minute(id.clone()),
                        (0..60)
                            .map(|m| (m.to_string(), format!(":{m:02}")))
                            .collect(),
                        cx,
                    ),
                );
            } else {
                let time = preview_trigger.time.clone();
                let mut times = (0..24)
                    .flat_map(|hour| {
                        [0, 30].map(move |minute| {
                            let value = format!("{hour:02}:{minute:02}");
                            (value.clone(), value)
                        })
                    })
                    .collect::<Vec<_>>();
                if !times.iter().any(|(value, _)| value == &time) {
                    times.insert(0, (time.clone(), time.clone()));
                }
                sentence = sentence.child(self.select_control(
                    ("trigger-time", index),
                    time,
                    Choice::Time(id.clone()),
                    times,
                    cx,
                ));
            }
            sentence = sentence
                .child(div().text_color(content(0.45)).child(gmt_offset()))
                .child(
                    div()
                        .ml(px(4.))
                        .text_color(content(0.35))
                        .child(next_run_preview(
                            preview_trigger.next_at(gespan_core::time::now_ms() as i64),
                        )),
                );
        } else {
            sentence = sentence.child(
                self.select_control(
                    ("trigger-event", index),
                    automations::event_label(&trigger.kind, &trigger.event),
                    Choice::TriggerEvent(id.clone()),
                    events(&trigger.kind),
                    cx,
                )
                .aria_label(format!(
                    "Event: {}",
                    automations::event_label(&trigger.kind, &trigger.event)
                )),
            );
        }
        let row = div()
            .group("automation-trigger")
            .min_h(px(40.))
            .py(px(4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(trigger_mark(&trigger.kind, 14.))
            .child(sentence)
            .child(
                div()
                    .id(SharedString::from(format!("remove-trigger-{id}")))
                    .role(Role::Button)
                    .aria_label("Remove trigger")
                    .size(px(28.))
                    .flex_shrink_0()
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(content(0.35))
                    .opacity(0.)
                    .group_hover("automation-trigger", |s| s.opacity(1.))
                    .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
                    .child(icon("close", 14.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(editor) = &mut this.editor {
                            editor
                                .draft
                                .triggers
                                .get_or_insert_with(Vec::new)
                                .retain(|t| t.id != id);
                            editor.dirty = true;
                        }
                        this.rebuild_trigger_fields(cx);
                        cx.notify();
                    })),
            );
        let mut result = div().child(row);
        if let Some(fields) = fields
            && !fields.properties.is_empty()
        {
            result = result.child(
                div()
                    .id(("trigger-properties", index))
                    .debug_selector({
                        let selector = format!("trigger-properties-{index}");
                        move || selector
                    })
                    .role(Role::Group)
                    .aria_label(format!(
                        "{} settings",
                        automations::event_label(&trigger.kind, &trigger.event)
                    ))
                    .ml(px(24.))
                    .mb(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(content(0.08))
                    .children(fields.properties.iter().enumerate().map(
                        |(row, (property, input))| {
                            trigger_property_row(index, row, property, input, cx)
                        },
                    )),
            );
        }
        result.into_any_element()
    }
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    pub(super) fn render_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        let editor = self.editor.as_ref().expect("editor");
        let draft = &editor.draft;
        let system = self.selected_review_repo().is_some();
        let valid = !editor.name.read(cx).content.trim().is_empty()
            && !editor.prompt.read(cx).content.trim().is_empty()
            && !draft.cwd.trim().is_empty()
            && self.property_error(cx).is_none();
        let mut actions = div().flex_shrink_0().flex().items_center().gap(px(8.));
        if !editor.saved || editor.dirty {
            actions = actions.child(
                ghost_button(
                    "automation-reset",
                    if editor.saved && editor.dirty {
                        "Reset"
                    } else {
                        "Cancel"
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(id) = this.selected.clone() {
                        this.select(id, cx);
                    } else {
                        this.show_gallery(cx);
                    }
                })),
            );
        }
        if editor.saved {
            actions = actions.child(
                button(
                    "automation-run",
                    if self.running {
                        "Starting…"
                    } else {
                        "Run now"
                    },
                )
                .child(icon("queue-play", 13.))
                .on_click(cx.listener(|this, _, _, cx| this.run(cx))),
            );
        }
        let disabled = !valid || self.saving || (editor.saved && !editor.dirty);
        actions = actions.child(
            primary_button(
                "automation-save",
                if self.saving {
                    "Saving…"
                } else if editor.saved {
                    "Save"
                } else {
                    "Create"
                },
            )
            .when(disabled, |d| d.opacity(0.4))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !disabled {
                    this.save(cx);
                }
            })),
        );
        let header = div()
            .flex_shrink_0()
            .border_b_1()
            .border_color(glass::hairline())
            .child(
                div()
                    .w_full()
                    .max_w(px(1024.))
                    .mx_auto()
                    .px(px(36.))
                    .pt(px(26.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(24.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(20.))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .map(|d| {
                                                // A system automation's name is Gespan's.
                                                if system {
                                                    d.debug_selector(|| {
                                                        "automation-system-name".into()
                                                    })
                                                    .child(draft.name.clone())
                                                } else {
                                                    d.child(editor.name.clone())
                                                }
                                            }),
                                    )
                                    .when(system, |d| d.child(system_badge())),
                            )
                            .child(actions),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .text_color(content(0.5))
                            .child(toggle("automation-enabled", draft.enabled).on_click(
                                cx.listener(|this, _, _, cx| {
                                    if let Some(e) = &mut this.editor {
                                        e.draft.enabled = !e.draft.enabled;
                                        e.dirty = true;
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(if draft.enabled { "Active" } else { "Inactive" })
                            .child(div().ml(px(8.)).h(px(12.)).w(px(1.)).bg(content(0.15)))
                            .map(|d| {
                                // Its folder is the repo's; moving it happens in Settings › Git.
                                if system {
                                    d.child(
                                        div()
                                            .debug_selector(|| "automation-system-folder".into())
                                            .child(project_name(&draft.cwd)),
                                    )
                                } else {
                                    d.child(self.render_project_control(cx))
                                }
                            })
                            .when(editor.saved && !system, |d| {
                                d.child(
                                    icon_button(
                                        "automation-delete-menu",
                                        "Delete automation",
                                        "trash",
                                    )
                                    .debug_selector(|| "automation-delete-menu".into())
                                    .on_click(cx.listener(
                                        |this, _, window, cx| this.ask_delete(window, cx),
                                    )),
                                )
                            }),
                    )
                    .child(div().pt(px(6.)).child(self.render_summary_cards(cx)))
                    .when(editor.saved, |d| {
                        d.child(
                            div().flex().child(
                                glass::segmented()
                                    .id("automation-tabs")
                                    .role(Role::TabList)
                                    .aria_label("Automation")
                                    .children(
                                        [("Instructions", false), ("Recent runs", true)].map(
                                            |(label, history)| {
                                                let id = if history {
                                                    "automation-history-tab"
                                                } else {
                                                    "automation-settings-tab"
                                                };
                                                let selected = self.history == history;
                                                glass::segment(id, label, selected)
                                                    .debug_selector(move || id.into())
                                                    .role(Role::Tab)
                                                    .aria_label(label)
                                                    .aria_selected(selected)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.history = history;
                                                        this.choice = None;
                                                        cx.notify();
                                                    }))
                                            },
                                        ),
                                    ),
                            ),
                        )
                    }),
            );
        let panel = if self.history && editor.saved {
            self.render_history(cx)
        } else {
            self.render_settings(cx)
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            .child(panel)
            .into_any_element()
    }
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let editor = self.editor.as_ref().expect("editor");
        let draft = &editor.draft;
        let triggers = draft.triggers.clone().unwrap_or_default();
        let triggers_section = div().child(section("Triggers")).child(
            panel()
                .mt(px(12.))
                .when(!triggers.is_empty(), |d| {
                    d.child(
                        div().px(px(12.)).py(px(6.)).children(
                            triggers
                                .iter()
                                .enumerate()
                                .map(|(i, t)| self.render_trigger(t, i, cx)),
                        ),
                    )
                    .child(div().h(px(1.)).bg(glass::hairline()))
                })
                .child(
                    div()
                        .id("automation-add-trigger")
                        .relative()
                        .role(Role::Button)
                        .aria_label("Add Trigger")
                        .h(px(48.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .text_color(content(0.55))
                        .hover(|s| s.bg(glass::hover_fill()).text_color(content(1.)))
                        .child(self.trigger_anchor.probe())
                        .child(icon("plus", 14.))
                        .child("Add Trigger")
                        .when(triggers.len() >= 20, |d| d.opacity(0.4))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_trigger_menu(window, cx);
                        })),
                ),
        );
        let pilot = draft.action.pilot_id();
        let kind = Kind::from_id(&draft.harness);
        let model = gespan_core::store::native_model(&draft.model, &draft.harness);
        let access = access_label(&draft.runtime_mode);
        let beside = cx
            .try_global::<crate::settings::Preferences>()
            .is_some_and(|p| p.model_controls == "beside");
        let effort_label = (!beside)
            .then(|| {
                self.model_controls
                    .iter()
                    .find(|control| is_effort(&control.id))
                    .map(|control| control_label(control, draft))
            })
            .flatten();
        let mut controls = div()
            .px(px(8.))
            .pb(px(8.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .id("automation-model")
                    .relative()
                    .role(Role::Button)
                    .aria_label("Choose automation model")
                    .debug_selector(|| "automation-model".into())
                    .px(px(6.))
                    .h(px(26.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(11.))
                    .text_color(content(1.))
                    .bg(content(0.1))
                    .hover(|s| s.bg(content(0.14)))
                    .child(self.model_anchor.probe())
                    .child(provider_icon(kind.id(), 16.))
                    .child(cached_model_name(kind, model.as_deref()))
                    .when_some(effort_label, |d, effort| {
                        d.child(div().text_color(content(0.5)).child(effort))
                    })
                    .child(icon("chevron-down", 12.).text_color(content(0.5)))
                    .on_click(cx.listener(|this, _, window, cx| this.choose_model(window, cx))),
            );
        for (index, control) in self.model_controls.iter().enumerate().filter(|_| beside) {
            controls = controls.child(
                self.select_control(
                    ("automation-model-setting", index),
                    control_label(control, draft),
                    Choice::ModelSetting(control.id.clone()),
                    control.choices.clone(),
                    cx,
                )
                .h(px(26.))
                .px(px(6.))
                .text_size(px(11.)),
            );
        }
        if let Some(hint) = access_hint(draft) {
            // Launch forces a review read-only, so there is nothing to choose.
            controls = controls.child(
                div()
                    .id("automation-access")
                    .role(Role::Button)
                    .aria_label("Read-only. Reviews always run read-only")
                    .debug_selector(|| "automation-access".into())
                    .h(px(26.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(6.))
                    .bg(content(0.06))
                    .text_size(px(11.))
                    .text_color(content(0.6))
                    .child(icon("lock", 14.))
                    .child("Read-only")
                    .tooltip(move |_, cx| {
                        cx.new(|_| crate::conversation::HintTooltip(hint)).into()
                    }),
            );
        } else if draft.harness != "fx" {
            controls = controls.child(
                self.select_control(
                    "automation-access",
                    access.into(),
                    Choice::Access,
                    options(&[
                        ("read-only", "Read-only"),
                        ("supervised", "Supervised"),
                        ("auto-accept-edits", "Auto-accept edits"),
                        ("auto", "Auto"),
                        ("full-access", "Full access"),
                    ]),
                    cx,
                )
                .debug_selector(|| "automation-access".into())
                .h(px(26.))
                .px(px(6.))
                .text_size(px(11.)),
            );
        }
        // A system code review shows only what its role lets the user change.
        if let Some(repo) = self.selected_review_repo() {
            return self.render_system_settings(repo, controls, cx);
        }
        let instructions = div()
            .child(section("Instructions"))
            .child(
                glass::card()
                    .relative()
                    .mt(px(12.))
                    .child(editor.completion.read(cx).composer_probe())
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(12.))
                            .child(editor.completion.clone()),
                    )
                    // A Pilot answers with its own agent, model and access.
                    .when(pilot.is_none(), |d| d.child(controls)),
            )
            .child(
                div()
                    .mt(px(8.))
                    .px(px(4.))
                    .text_size(px(11.))
                    .text_color(content(0.35))
                    .child("Skills, @file references, and built-in commands work here."),
            );
        let mut folder_options = vec![(String::new(), "No folder".into())];
        folder_options.extend(self.folders.iter().map(|f| (f.id.clone(), f.name.clone())));
        if !draft.session_folder_id.is_empty()
            && !folder_options
                .iter()
                .any(|(id, _)| id == &draft.session_folder_id)
        {
            folder_options.push((
                draft.session_folder_id.clone(),
                draft.session_folder_id.clone(),
            ));
        }
        let folder_label = folder_options
            .iter()
            .find(|(id, _)| id == &draft.session_folder_id)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| "No folder".into());
        let workspace = self.select_control(
            "automation-workspace",
            workspace_label(&draft.workspace_mode).into(),
            Choice::Workspace,
            options(&[("current", "Current"), ("worktree", "Fresh worktree")]),
            cx,
        );
        let conversation = self
            .select_control(
                "automation-conversation",
                if draft.reuse_session {
                    "Continue last"
                } else {
                    "Start fresh"
                }
                .into(),
                Choice::Conversation,
                if draft.workspace_mode == "worktree" {
                    vec![("fresh".into(), "Start fresh".into())]
                } else {
                    options(&[("fresh", "Start fresh"), ("reuse", "Continue last")])
                },
                cx,
            )
            .when(draft.workspace_mode == "worktree", |d| d.opacity(0.5));
        let action = self.select_control(
            "automation-action",
            if pilot.is_some() {
                "Wake a Pilot"
            } else {
                "Start a session"
            }
            .into(),
            Choice::Action,
            action_options(draft.review_results.is_some()),
            cx,
        );
        let pilot_row = pilot.map(|id| {
            settings_row(
                "Pilot",
                "The run's prompt is queued on its chat",
                self.select_control(
                    "automation-pilot",
                    if id.is_empty() {
                        if self.pilots.is_empty() {
                            "No Pilots yet".into()
                        } else {
                            "Choose a Pilot".into()
                        }
                    } else {
                        self.pilot_label(id)
                    },
                    Choice::Pilot,
                    self.pilots.clone(),
                    cx,
                )
                .debug_selector(|| "automation-pilot".into()),
            )
            .border_b_0()
        });
        let does = div().child(section("Do")).child(
            panel()
                .mt(px(12.))
                .child(
                    settings_row(
                        "Do",
                        "Start a session, or hand the run to a Pilot",
                        action.debug_selector(|| "automation-action".into()),
                    )
                    .when(pilot.is_none(), |d| d.border_b_0()),
                )
                .children(pilot_row),
        );
        let results_row = draft.review_results.map(|current| {
            let allowed = review_setup::results_for(&draft.harness);
            let warning = review_setup::post_warning(current).map(|text| {
                div()
                    .id("automation-results-post-warning")
                    .debug_selector(|| "automation-results-post-warning".into())
                    .role(Role::Note)
                    .px(px(16.))
                    .pb(px(10.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(content(0.6))
                    .child(text)
            });
            let row = settings_row(
                "Results",
                "What happens with the review",
                self.select_control(
                    "automation-results",
                    review_setup::results_label(current).into(),
                    Choice::Results,
                    review_setup::RESULTS
                        .iter()
                        .filter(|(results, ..)| allowed.contains(results))
                        .map(|(_, id, label)| (id.to_string(), label.to_string()))
                        .collect(),
                    cx,
                )
                .debug_selector(|| "automation-results".into()),
            );
            // The warning sits beneath the choice, inside the same row.
            div()
                .flex()
                .flex_col()
                .border_b_1()
                .border_color(glass::hairline())
                .child(row.border_b_0())
                .children(warning)
        });
        let session = div().mt(px(32.)).child(section("Session")).child(
            panel()
                .debug_selector(|| "automation-session-settings".into())
                .mt(px(12.))
                .child(settings_row(
                    "Working copy",
                    "This repo, or a fresh worktree",
                    workspace,
                ))
                .child(settings_row(
                    "Conversation",
                    "New chat, or continue the last run",
                    conversation,
                ))
                .child(
                    settings_row(
                        "Session folder",
                        "Where runs appear in the sidebar",
                        self.select_control(
                            "automation-folder",
                            folder_label,
                            Choice::Folder,
                            folder_options,
                            cx,
                        ),
                    )
                    .when(results_row.is_none(), |d| d.border_b_0()),
                )
                .children(results_row.map(|row| row.border_b_0())),
        );
        let grace_options = options(&[
            ("0", "Do not catch up"),
            ("30", "30 minutes"),
            ("120", "2 hours"),
            ("720", "12 hours"),
            ("1440", "24 hours"),
        ]);
        let grace = grace_options
            .iter()
            .find(|(id, _)| *id == draft.missed_run_grace_minutes.to_string())
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| format!("{} minutes", draft.missed_run_grace_minutes));
        let advanced = panel()
            .child(
                div()
                    .id("automation-advanced")
                    .role(Role::Button)
                    .aria_label("Advanced")
                    .min_h(px(56.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(content(0.75))
                                    .child("Advanced"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(content(0.4))
                                    .child("Catch-up window for missed runs"),
                            ),
                    )
                    .child(icon(
                        if self.advanced {
                            "chevron-up"
                        } else {
                            "chevron-down"
                        },
                        14.,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.advanced = !this.advanced;
                        cx.notify();
                    })),
            )
            .when(self.advanced, |d| {
                d.child(settings_row(
                    "Missed-run grace",
                    "Catch up if a scheduled run was missed",
                    self.select_control(
                        "automation-grace",
                        grace,
                        Choice::Grace,
                        grace_options,
                        cx,
                    ),
                ))
            });
        // Sections are the scroll's own children, in `layout::Section` order,
        // so a summary card can scroll to one.
        let frame = |section: gpui::Div| {
            div()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .px(px(36.))
                .child(section)
        };
        div()
            .id("automation-settings-scroll")
            .debug_selector(|| "automation-settings-scroll".into())
            .track_scroll(&self.settings_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pt(px(20.))
            .pb(px(40.))
            .flex()
            .flex_col()
            .gap(px(32.))
            .child(frame(triggers_section))
            .child(frame(instructions))
            // "Do" shares the Session slot: `layout::Section` indexes these.
            .child(frame(does.when(pilot.is_none(), |d| d.child(session))))
            .child(frame(advanced))
            .into_any_element()
    }
    /// Recent runs: the automation's runs as the All runs feed draws them,
    /// grouped by day, without its own name and project on every row.
    pub(super) fn history_rows(&self) -> Vec<crate::runs::RunRow> {
        let now = gespan_core::time::now_ms() as i64;
        let owner = self
            .editor
            .as_ref()
            .map(|e| (e.draft.name.as_str(), e.draft.cwd.as_str()));
        self.runs
            .iter()
            .take(100)
            .map(|run| crate::runs::RunRow::new(run, owner, now))
            .collect()
    }
    fn render_history(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.history_rows();
        let table = if rows.is_empty() {
            panel().mt(px(12.)).child(
                div()
                    .px(px(16.))
                    .py(px(64.))
                    .text_center()
                    .text_size(px(12.))
                    .text_color(content(0.4))
                    .child("This automation has not run yet."),
            )
        } else {
            let today_start = crate::runs::local_day_start(gespan_core::time::now_ms() as i64);
            div().mt(px(12.)).flex().flex_col().gap(px(20.)).children(
                crate::runs::group_by_day(rows, today_start)
                    .into_iter()
                    .enumerate()
                    .map(|(index, (label, rows))| {
                        let count = rows.len();
                        let cards = rows
                            .iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let session = row.session.clone();
                                crate::runs::run_row(
                                    row,
                                    &self.text,
                                    crate::runs::Look {
                                        first: i == 0,
                                        last: i + 1 == count,
                                        automation: false,
                                        project: false,
                                    },
                                    cx.listener(move |_, _, _, cx| {
                                        if let Some(id) = &session {
                                            cx.emit(Event::OpenSession(id.clone()));
                                        }
                                    }),
                                )
                                .into_any_element()
                            })
                            .collect();
                        crate::runs::section(
                            format!("automation-history-day-{index}"),
                            label,
                            content(0.92),
                            cards,
                        )
                    }),
            )
        };
        let see_all = div()
            .id("automation-see-all-runs")
            .debug_selector(|| "automation-see-all-runs".into())
            .role(Role::Link)
            .aria_label("See all runs")
            .h(px(24.))
            .px(px(6.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(content(0.6))
            .hover(|s| s.bg(content(0.05)).text_color(content(1.)))
            .child("See all runs")
            .child(icon("chevron-right", 12.))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(automation) = this.selected.clone() {
                    let automation_name = this.automation_name(&automation);
                    this.show_all_runs(
                        crate::runs::RunsFilter {
                            automation: Some(automation),
                            automation_name,
                            ..Default::default()
                        },
                        cx,
                    );
                }
            }));
        div()
            .id("automation-history-scroll")
            .debug_selector(|| "automation-history-scroll".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                self.text.region(
                    "automation-history-text",
                    div()
                        .w_full()
                        .max_w(px(1024.))
                        .mx_auto()
                        .px(px(32.))
                        .pt(px(20.))
                        .pb(px(40.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(section("Recent runs"))
                                .child(see_all),
                        )
                        .child(table),
                ),
            )
            .into_any_element()
    }
}
pub(super) fn control_label(
    control: &gespan_core::catalog::ModelControl,
    draft: &AutomationUpsert,
) -> String {
    let value = control_value(control, draft);
    let label = control
        .choices
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, l)| l)
        .unwrap_or(value);
    effort_name(label)
}
fn effort_name(label: &str) -> String {
    match label {
        "low" => "Low".into(),
        "medium" => "Medium".into(),
        "high" => "High".into(),
        "xhigh" => "Extra high".into(),
        "minimal" => "Minimal".into(),
        "none" => "None".into(),
        _ => label.to_string(),
    }
}
fn control_value<'a>(
    control: &'a gespan_core::catalog::ModelControl,
    draft: &'a AutomationUpsert,
) -> &'a String {
    let aliases: &[&str] = match control.id.as_str() {
        "reasoningEffort" | "reasoning_effort" | "effort" | "reasoning" => {
            &["reasoningEffort", "reasoning_effort", "effort", "reasoning"]
        }
        "serviceTier" | "service_tier" => &["serviceTier", "service_tier"],
        _ => &[],
    };
    aliases
        .iter()
        .find_map(|key| draft.model_settings.get(*key))
        .or_else(|| draft.model_settings.get(&control.id))
        .unwrap_or(&control.current)
}
fn set_control_value(draft: &mut AutomationUpsert, key: String, value: String) {
    let (canonical, aliases): (&str, &[&str]) = match key.as_str() {
        "reasoningEffort" | "reasoning_effort" | "effort" | "reasoning" => (
            "reasoningEffort",
            &["reasoningEffort", "reasoning_effort", "effort", "reasoning"],
        ),
        "serviceTier" | "service_tier" => ("serviceTier", &["serviceTier", "service_tier"]),
        _ => (key.as_str(), &[]),
    };
    for alias in aliases {
        draft.model_settings.remove(*alias);
    }
    draft.model_settings.insert(canonical.to_string(), value);
}
fn gmt_offset() -> String {
    let minutes = Local::now().offset().local_minus_utc() / 60;
    let sign = if minutes >= 0 { '+' } else { '-' };
    let absolute = minutes.unsigned_abs();
    if absolute.is_multiple_of(60) {
        format!("GMT{sign}{}", absolute / 60)
    } else {
        format!("GMT{sign}{}:{:02}", absolute / 60, absolute % 60)
    }
}
pub(super) fn next_run_preview(timestamp: i64) -> String {
    let Some(date) = Local
        .timestamp_millis_opt(timestamp)
        .single()
        .filter(|_| timestamp > 0)
    else {
        return "Next run —".into();
    };
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut zone = gmt_offset();
    #[cfg(unix)]
    {
        let seconds = (timestamp / 1000) as libc::time_t;
        let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
        // Use the system abbreviation (BST, PDT, etc.) for the scheduled date.
        if !unsafe { libc::localtime_r(&seconds, local.as_mut_ptr()) }.is_null() {
            let local = unsafe { local.assume_init() };
            let mut name = [0u8; 64];
            let length = unsafe {
                libc::strftime(name.as_mut_ptr().cast(), name.len(), c"%Z".as_ptr(), &local)
            };
            if length > 0 {
                zone = String::from_utf8_lossy(&name[..length]).into_owned();
            }
        }
    }
    format!("Next run {} {zone}", date.format("%a %-d %b, %H:%M"))
}

/// The lock shown beside a system automation's name, here and in the list.
pub(super) fn system_badge() -> gpui::Stateful<gpui::Div> {
    div()
        .id("automation-system-badge")
        .debug_selector(|| "automation-system-badge".into())
        .role(Role::Note)
        .aria_label("System automation, made by Gespan")
        .flex_none()
        .h(px(20.))
        .px(px(8.))
        .rounded_full()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(10.5))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(content(0.84))
        .bg(content(0.07))
        .border_1()
        .border_color(content(0.14))
        .child(icon("lock", 10.))
        .child("SYSTEM")
}

impl Automations {
    /// The repo the selected automation reviews, when it is a system code
    /// review.
    pub(super) fn selected_review_repo(&self) -> Option<String> {
        let selected = self.selected.as_ref()?;
        self.automations
            .iter()
            .find(|automation| &automation.id == selected)
            .and_then(|automation| system::reviewed_repo(automation).map(str::to_string))
    }

    /// A system code review's settings: when it reviews, the reviewer and
    /// where findings go, then what Gespan keeps locked.
    fn render_system_settings(
        &self,
        repo: String,
        reviewer: gpui::Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editor = self.editor.as_ref().expect("editor");
        let draft = &editor.draft;
        let which_now = self
            .automations
            .iter()
            .find(|automation| Some(&automation.id) == self.selected.as_ref())
            .and_then(system::which_of);
        // The draft's triggers change before Save; read the choice from them.
        let which = draft
            .triggers
            .as_ref()
            .and_then(|triggers| {
                let probe = Automation {
                    triggers: Some(triggers.clone()),
                    ..self
                        .automations
                        .iter()
                        .find(|automation| Some(&automation.id) == self.selected.as_ref())?
                        .clone()
                };
                system::which_of(&probe)
            })
            .or(which_now);
        let which_options: Vec<(String, String)> = system::which_choices(&repo)
            .iter()
            .filter_map(|choice| review_setup::WHICH.iter().find(|(w, ..)| w == choice))
            .map(|(_, id, label)| (id.to_string(), format!("When a pull request {label}")))
            .collect();
        let which_label = which
            .map(|which| format!("When a pull request {}", review_setup::which_label(which)))
            .unwrap_or_else(|| "Choose when".into());
        let results = draft
            .review_results
            .unwrap_or(gespan_core::review_policy::ReviewResults::Gespan);
        let allowed = review_setup::results_for(&draft.harness);
        let results_control = self
            .select_control(
                "automation-results",
                review_setup::results_label(results).into(),
                Choice::Results,
                review_setup::RESULTS
                    .iter()
                    .filter(|(r, ..)| allowed.contains(r))
                    .map(|(_, id, label)| (id.to_string(), label.to_string()))
                    .collect(),
                cx,
            )
            .debug_selector(|| "automation-results".into());
        let warning = review_setup::post_warning(results).map(|text| {
            div()
                .debug_selector(|| "automation-results-post-warning".into())
                .px(px(16.))
                .pb(px(10.))
                .text_size(px(11.))
                .text_color(content(0.6))
                .child(text)
        });
        let change = div().child(section("You can change")).child(
            panel()
                .mt(px(12.))
                .debug_selector(|| "automation-system-settings".into())
                .child(settings_row(
                    "Reviews when",
                    "What starts a review of this repo",
                    self.select_control(
                        "automation-review-when",
                        which_label,
                        Choice::ReviewWhen,
                        which_options,
                        cx,
                    )
                    .debug_selector(|| "automation-review-when".into()),
                ))
                .child(settings_row("Reviewer", "Provider and model", reviewer))
                .child(
                    settings_row(
                        "Findings go",
                        "Where each review's findings land",
                        results_control,
                    )
                    .border_b_0(),
                )
                .children(warning),
        );
        let locked_row = |label: &'static str, value: String| {
            div()
                .min_h(px(44.))
                .px(px(16.))
                .border_b_1()
                .border_color(glass::hairline())
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(12.5))
                .text_color(content(0.62))
                .child(icon("lock", 12.))
                .child(label)
                .child(div().ml_auto().text_color(content(0.82)).child(value))
        };
        let (host, name) = repo.split_once(':').unwrap_or(("", repo.as_str()));
        let locked = div().child(section("Set by Gespan")).child(
            panel()
                .mt(px(12.))
                .debug_selector(|| "automation-system-locked".into())
                .child(locked_row("Instructions", "Gespan's review prompt".into()))
                .child(locked_row(
                    "Repo and folder",
                    format!("{name} on {host} · {}", project_name(&draft.cwd)),
                ))
                .child(locked_row(
                    "Run mode",
                    "Read-only, strict command policy".into(),
                ))
                .child(locked_row("Name and delete", "Not available".into()).border_b_0()),
        );
        let note = div()
            .debug_selector(|| "automation-system-note".into())
            .px(px(4.))
            .text_size(px(12.))
            .text_color(content(0.55))
            .child("Gespan made this for the repo's code review. Turning it off, here or in Settings › Git, pauses it and keeps its history.");
        let frame = |section: gpui::Div| {
            div()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .px(px(36.))
                .child(section)
        };
        div()
            .id("automation-settings-scroll")
            .debug_selector(|| "automation-settings-scroll".into())
            .track_scroll(&self.settings_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pt(px(20.))
            .pb(px(40.))
            .flex()
            .flex_col()
            .gap(px(32.))
            .child(frame(change))
            .child(frame(locked))
            .child(frame(note))
            .into_any_element()
    }
}
