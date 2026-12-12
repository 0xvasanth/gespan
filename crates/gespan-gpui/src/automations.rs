//! Native counterpart of AutomationsView: persisted list, example gallery,
//! trigger editor and run history. All scheduling lives in gespan-core.
use crate::{
    glass,
    input::{self, Input},
    pickers::{ModelList, ModelPicked, ProjectPicked, ProjectPicker, cached_model_name},
    popover::{Anchor, AnchorSlot, popover},
    runtime::{Database, locked},
    theme::*,
};
use gespan_core::{
    automations::{
        self, Automation, AutomationAction, AutomationRun, AutomationTrigger, AutomationUpsert,
        DueAutomationRun, Service, TriggerProperty, system,
    },
    provider::Kind,
    session_groups::Folder,
};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, SharedString,
    Subscription, Window, div, prelude::*, px, rgb,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[cfg(test)]
mod all_runs_tests;
#[cfg(test)]
mod contract_tests;
mod editor;
mod gallery;
mod layout;
#[cfg(test)]
mod layout_tests;
mod review_setup;
#[cfg(test)]
mod review_setup_tests;
mod trigger_menu;

/// Event providers and schedules are separate from agent harness branding.
fn trigger_mark(kind: &str, side: f32) -> AnyElement {
    if kind == "gitlab" {
        return gpui::img("inbox-gitlab-color.svg")
            .size(px(side))
            .flex_shrink_0()
            .object_fit(gpui::ObjectFit::Contain)
            .into_any_element();
    }
    let (path, color) = match kind {
        "time" => ("clock", content(0.45)),
        "github" => ("inbox-github", content(0.65)),
        "linear" => ("inbox-linear", content(0.65)),
        "jira" => ("inbox-jira", rgb(0x2684ff).into()),
        "azuredevops" => ("inbox-azuredevops", content(0.65)),
        _ => ("zap", content(0.45)),
    };
    icon(path, side).text_color(color).into_any_element()
}

pub(crate) enum Event {
    Close,
    Launch(Box<DueAutomationRun>),
    OpenSession(String),
    /// The review setup sheet's "Sign in": run `gh auth login` in a
    /// terminal, then call `recheck_github` once it exits.
    SignInGithub {
        cwd: String,
    },
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Template {
    id: String,
    category: String,
    #[serde(default)]
    popular: bool,
    icon: String,
    name: String,
    description: String,
    prompt: String,
    trigger: serde_json::Value,
    trigger_label: String,
    /// A quick setup the card opens instead of the editor: "review".
    #[serde(default)]
    setup: Option<String>,
}
struct TriggerFields {
    id: String,
    time: Entity<Input>,
    /// One field per property the trigger's kind declares, in its order.
    properties: Vec<(TriggerProperty, Entity<Input>)>,
}
impl TriggerFields {
    fn property(&self, key: &str) -> Option<&Entity<Input>> {
        self.properties
            .iter()
            .find(|(property, _)| property.key == key)
            .map(|(_, input)| input)
    }
}
struct Editor {
    draft: AutomationUpsert,
    name: Entity<Input>,
    prompt: Entity<Input>,
    completion: Entity<crate::composer_completion::Completion>,
    fields: Vec<TriggerFields>,
    saved: bool,
    dirty: bool,
    /// The Pilot last chosen here, so "Wake a Pilot" comes back to it.
    last_pilot: Option<String>,
    _subscriptions: Vec<Subscription>,
}
#[derive(Clone)]
enum Choice {
    /// What a run does: start a session or wake a Pilot.
    Action,
    Pilot,
    Access,
    Workspace,
    Conversation,
    Folder,
    Grace,
    AddTrigger,
    TriggerEvent(String),
    Schedule(String),
    Time(String),
    Minute(String),
    Weekday(String),
    ModelSetting(String),
    /// The review setup sheet's sentence.
    SetupRepo,
    SetupWhich,
    SetupResults,
    /// What a review automation does with its review.
    Results,
    /// When a system code review reviews.
    ReviewWhen,
}
struct ChoiceMenu {
    field: Choice,
    options: Vec<(String, String)>,
    anchor: AnchorSlot,
}

#[expect(clippy::struct_excessive_bools, reason = "older than the limit")]
pub(crate) struct Automations {
    /// The gallery's selectable text.
    pub(crate) text: crate::selectable::SelectionScope,
    service: Arc<Mutex<Service>>,
    database: Option<Database>,
    cwd: String,
    projects: Vec<String>,
    appearances: HashMap<String, gespan_core::project_appearance::ProjectAppearance>,
    automations: Vec<Automation>,
    runs: Vec<AutomationRun>,
    /// Runs per day over the last ten days, by automation id.
    sparklines: HashMap<String, Vec<usize>>,
    /// Per sparkline day, whether a run failed, by automation id.
    spark_failed: HashMap<String, Vec<bool>>,
    settings_scroll: gpui::ScrollHandle,
    selected: Option<String>,
    editor: Option<Editor>,
    loading: bool,
    error: Option<String>,
    saving: bool,
    running: bool,
    gallery: bool,
    category: String,
    templates: Vec<Template>,
    filter: Entity<Input>,
    focus: FocusHandle,
    _filter_subscription: Subscription,
    history: bool,
    advanced: bool,
    confirm_delete: bool,
    folders: Vec<Folder>,
    /// Every Pilot's id and name, for the "Wake a Pilot" picker.
    pilots: Vec<(String, String)>,
    choice: Option<ChoiceMenu>,
    models: Option<Entity<ModelList>>,
    model_controls: Vec<gespan_core::catalog::ModelControl>,
    project_picker: Option<Entity<ProjectPicker>>,
    picker_subscription: Option<Subscription>,
    project_anchor: AnchorSlot,
    /// The editor's project control, a Tab stop that the picker hands focus
    /// back to.
    project_focus: FocusHandle,
    /// The editor's project's repositories per forge, for prefilling.
    repositories: HashMap<String, Vec<String>>,
    repositories_cwd: String,
    /// Triggers whose Repository was prefilled (or had one already).
    prefilled: HashSet<String>,
    /// Inputs whose next change is a prefill, not an edit.
    quiet: HashSet<gpui::EntityId>,
    model_anchor: AnchorSlot,
    trigger_anchor: AnchorSlot,
    trigger_menu: Option<Entity<trigger_menu::TriggerMenu>>,
    trigger_subscription: Option<Subscription>,
    trigger_connections: HashMap<String, bool>,
    request_generation: u64,
    /// The two-click review setup, shown in place of the gallery.
    review_setup: Option<review_setup::ReviewSetup>,
    /// An automation to open once the next list arrives (Settings › Git's Open).
    open_after_refresh: Option<String>,
    review_generation: u64,
    github_probe: review_setup::GithubProbe,
    /// "All runs" is chosen in the list: the right pane is the run feed.
    all_runs: bool,
    /// Across every automation: runs going (queued included), automations
    /// failing, runs started today.
    totals: (usize, usize, usize),
    /// Automations whose latest finished run failed.
    failing: HashSet<String>,
    /// Every automation's runs, shown while "All runs" is chosen.
    feed: Entity<crate::runs::Runs>,
    _feed_events: Subscription,
    /// The page is on screen, so the feed may reload on its timer.
    visible: bool,
}
impl EventEmitter<Event> for Automations {}
impl Focusable for Automations {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Automations {
    pub(crate) fn new(
        service: Arc<Mutex<Service>>,
        cwd: String,
        projects: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter =
            cx.new(|cx| Input::field("Filter automations", "Filter automations", content(0.4), cx));
        let subscription = cx.subscribe(&filter, |_, _, _: &input::Changed, cx| cx.notify());
        let feed = cx.new(|cx| crate::runs::Runs::new(service.clone(), cx));
        let feed_events = cx.subscribe(
            &feed,
            |this, _, event: &crate::runs::Event, cx| match event {
                crate::runs::Event::OpenSession(id) => cx.emit(Event::OpenSession(id.clone())),
                crate::runs::Event::EditAutomation(id) => this.select(id.clone(), cx),
                crate::runs::Event::RunNow(id) => this.run_automation(id.clone(), cx),
            },
        );
        // The feed redraws the list's All runs counts.
        let feed_changed = cx.observe(&feed, |_, _, cx| cx.notify());
        let mut this = Self {
            text: crate::selectable::SelectionScope::new(cx),
            service,
            database: None,
            cwd,
            projects,
            appearances: HashMap::new(),
            automations: Vec::new(),
            runs: Vec::new(),
            sparklines: HashMap::new(),
            spark_failed: HashMap::new(),
            settings_scroll: gpui::ScrollHandle::new(),
            selected: None,
            editor: None,
            loading: true,
            error: None,
            saving: false,
            running: false,
            gallery: true,
            category: "popular".into(),
            templates: serde_json::from_str(include_str!("automations/templates.json"))
                .unwrap_or_default(),
            filter,
            focus: cx.focus_handle(),
            _filter_subscription: subscription,
            history: false,
            advanced: false,
            confirm_delete: false,
            folders: Vec::new(),
            pilots: Vec::new(),
            choice: None,
            models: None,
            model_controls: Vec::new(),
            project_picker: None,
            picker_subscription: None,
            project_anchor: AnchorSlot::default(),
            project_focus: cx.focus_handle().tab_stop(true),
            repositories: HashMap::new(),
            repositories_cwd: String::new(),
            prefilled: HashSet::new(),
            quiet: HashSet::new(),
            model_anchor: AnchorSlot::default(),
            trigger_anchor: AnchorSlot::default(),
            trigger_menu: None,
            trigger_subscription: None,
            trigger_connections: HashMap::new(),
            request_generation: 0,
            review_setup: None,
            open_after_refresh: None,
            review_generation: 0,
            github_probe: review_setup::github_probe(),
            all_runs: true,
            totals: (0, 0, 0),
            failing: HashSet::new(),
            feed,
            _feed_events: feed_events,
            visible: false,
        };
        feed_changed.detach();
        this.refresh(cx);
        this
    }
    pub(crate) fn set_database(&mut self, database: Database, cx: &mut Context<Self>) {
        self.database = Some(database);
        self.load_folders(cx);
    }
    pub(crate) fn set_appearances(
        &mut self,
        appearances: HashMap<String, gespan_core::project_appearance::ProjectAppearance>,
        cx: &mut Context<Self>,
    ) {
        self.appearances = appearances;
        cx.notify();
    }
    #[cfg(test)]
    pub(crate) fn editing(&self) -> bool {
        self.editor.is_some() && !self.gallery
    }
    #[cfg(test)]
    pub(crate) fn project_picker_open(&self) -> bool {
        self.project_picker.is_some()
    }
    /// Whether keyboard focus is in this page, a picker it opened included.
    pub(crate) fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }
    pub(crate) fn set_pilots(&mut self, pilots: Vec<(String, String)>, cx: &mut Context<Self>) {
        if self.pilots != pilots {
            self.pilots = pilots;
            cx.notify();
        }
    }
    /// The name of Pilot `id`, or what stands in for one that is gone.
    fn pilot_label(&self, id: &str) -> String {
        self.pilots
            .iter()
            .find(|(pilot, _)| pilot == id)
            .map_or_else(|| "Unavailable Pilot".into(), |(_, name)| name.clone())
    }
    /// The name of the automation `id`, once the list has loaded it.
    pub(crate) fn automation_name(&self, id: &str) -> Option<String> {
        self.automations
            .iter()
            .find(|automation| automation.id == id)
            .map(|automation| automation.name.clone())
    }
    fn project_label(&self, path: &str) -> String {
        self.appearances
            .get(path)
            .map_or_else(|| project_name(path), |appearance| appearance.label(path))
    }
    /// Above the project picker of a saved automation: it stays where it is,
    /// and picking makes a copy.
    fn duplicate_hint(&self) -> Option<String> {
        let editor = self.editor.as_ref().filter(|e| e.saved)?;
        Some(format!(
            "This automation stays in {}. Pick a project to duplicate it into.",
            self.project_label(&editor.draft.cwd)
        ))
    }
    /// What the editor's project control says to a screen reader: the
    /// project this automation runs in, or that none is chosen yet.
    pub(super) fn project_control_label(&self) -> String {
        match self.editor.as_ref().map(|e| e.draft.cwd.as_str()) {
            Some(cwd) if !cwd.is_empty() => format!("Project: {}", self.project_label(cwd)),
            _ => "Project: none chosen".into(),
        }
    }
    /// The list's group mark: a small square in the project's colour.
    fn project_swatch(&self, path: &str) -> AnyElement {
        let color = self
            .appearances
            .get(path)
            .cloned()
            .unwrap_or_default()
            .color(path);
        div()
            .size(px(14.))
            .flex_shrink_0()
            .rounded(px(4.))
            .bg(rgb(color))
            .into_any_element()
    }
    fn project_mark(&self, path: &str, side: f32) -> AnyElement {
        crate::project_settings::project_icon(
            &self.appearances.get(path).cloned().unwrap_or_default(),
            path,
            side,
        )
    }
    pub(crate) fn set_context(
        &mut self,
        cwd: String,
        projects: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if self.cwd != cwd {
            self.review_setup = None;
        }
        self.cwd = cwd;
        self.projects = projects;
        self.load_folders(cx);
        cx.notify();
    }
    /// Whether the right pane shows the run feed: "All runs" is chosen and
    /// there is something to have run. With no automations the gallery
    /// shows instead, so the first one is one click away.
    pub(crate) fn showing_runs(&self) -> bool {
        self.all_runs && self.review_setup.is_none() && !self.automations.is_empty()
    }
    /// "All runs" is the list's choice, whether or not there is a feed to
    /// show yet.
    #[cfg(test)]
    pub(crate) fn all_runs_chosen(&self) -> bool {
        self.all_runs
    }
    pub(crate) fn feed(&self) -> &Entity<crate::runs::Runs> {
        &self.feed
    }
    /// The page came on screen.
    pub(crate) fn shown(&mut self, cx: &mut Context<Self>) {
        self.visible = true;
        self.sync_feed(cx);
    }
    /// The page left the screen: the feed stops reloading.
    pub(crate) fn hidden(&mut self, cx: &mut Context<Self>) {
        self.visible = false;
        self.feed.update(cx, |feed, _| feed.hidden());
    }
    /// The feed reloads on its timer only while it is on screen.
    fn sync_feed(&mut self, cx: &mut Context<Self>) {
        let on = self.visible && self.all_runs;
        self.feed.update(cx, |feed, cx| {
            if on {
                feed.shown(cx);
            } else {
                feed.hidden();
            }
        });
    }
    /// Chooses "All runs" with `filter`: the feed of every automation's runs,
    /// or one automation's when the filter names it.
    pub(crate) fn show_all_runs(
        &mut self,
        filter: crate::runs::RunsFilter,
        cx: &mut Context<Self>,
    ) {
        self.leave_detail();
        self.all_runs = true;
        self.feed.update(cx, |feed, cx| feed.set_filter(filter, cx));
        self.sync_feed(cx);
        cx.notify();
    }
    /// "All runs" keeping the project and status it last showed; one
    /// automation's filter belongs to "See all runs" and is dropped.
    pub(crate) fn show_every_run(&mut self, cx: &mut Context<Self>) {
        let filter = crate::runs::RunsFilter {
            automation: None,
            automation_name: None,
            ..self.feed.read(cx).filter().clone()
        };
        self.show_all_runs(filter, cx);
    }
    /// Closes whatever the right pane held: an editor, the gallery or the
    /// review sheet.
    fn leave_detail(&mut self) {
        self.editor = None;
        self.review_setup = None;
        self.selected = None;
        self.runs.clear();
        self.gallery = false;
        self.history = false;
        self.confirm_delete = false;
        self.choice = None;
        self.trigger_menu = None;
        self.models = None;
        self.project_picker = None;
        self.error = None;
        self.request_generation += 1;
    }
    fn show_gallery(&mut self, cx: &mut Context<Self>) {
        self.all_runs = false;
        self.sync_feed(cx);
        self.editor = None;
        self.review_setup = None;
        self.selected = None;
        self.runs.clear();
        self.gallery = true;
        self.history = false;
        self.confirm_delete = false;
        self.choice = None;
        self.trigger_menu = None;
        self.models = None;
        self.project_picker = None;
        self.error = None;
        self.request_generation += 1;
        cx.notify();
    }
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.feed.update(cx, |feed, cx| feed.refresh(cx));
        let service = self.service.clone();
        let selected = self.selected.clone();
        let selected_for_work = selected.clone();
        let work = cx.background_executor().spawn(async move {
            let mut service = service
                .lock()
                .map_err(|_| "Automations unavailable".to_string())?;
            let list = service.list()?;
            let now = gespan_core::time::now_ms() as i64;
            let mut sparklines = HashMap::new();
            let mut failed = HashMap::new();
            let mut runs = None;
            let mut every = Vec::new();
            // Each automation keeps at most 100 runs, so this stays small.
            for automation in &list {
                let history = service.runs(&automation.id)?;
                every.extend(history.iter().cloned());
                sparklines.insert(
                    automation.id.clone(),
                    automations::runs_per_day(&history, layout::SPARK_DAYS, now),
                );
                failed.insert(
                    automation.id.clone(),
                    layout::failed_days(&history, layout::SPARK_DAYS, now),
                );
                if selected_for_work.as_deref() == Some(automation.id.as_str()) {
                    runs = Some(history);
                }
            }
            let runs = match (runs, selected_for_work.as_deref()) {
                (Some(runs), _) => runs,
                (None, Some(id)) => service.runs(id)?,
                (None, None) => Vec::new(),
            };
            let (running, _) = crate::runs::rail_counts(&every);
            let today_start = crate::runs::local_day_start(now);
            let (_, today, _) = crate::runs::counts(&every, today_start);
            let failing: HashSet<String> = crate::runs::failing(&every)
                .into_iter()
                .map(|run| run.automation_id.clone())
                .collect();
            let totals = (running, failing.len(), today);
            Ok::<_, String>((list, runs, sparklines, failed, totals, failing))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match result {
                    Ok((list, runs, sparklines, failed, totals, failing)) => {
                        this.automations = list;
                        this.totals = totals;
                        this.failing = failing;
                        this.sparklines = sparklines;
                        this.spark_failed = failed;
                        if this.selected == selected {
                            this.runs = runs;
                        }
                        if let Some(id) = this.open_after_refresh.take()
                            && this.automations.iter().any(|a| a.id == id)
                        {
                            this.select(id, cx);
                        }
                        if this
                            .selected
                            .as_ref()
                            .is_some_and(|id| !this.automations.iter().any(|a| &a.id == id))
                        {
                            this.selected = None;
                            if !this.editor.as_ref().is_some_and(|e| e.dirty) {
                                this.editor = None;
                                this.all_runs = true;
                                this.sync_feed(cx);
                            }
                        }
                    }
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn load_folders(&mut self, cx: &mut Context<Self>) {
        let Some(database) = self.database.clone() else {
            return;
        };
        let cwd = self
            .editor
            .as_ref()
            .map(|e| e.draft.cwd.clone())
            .unwrap_or_else(|| self.cwd.clone());
        let expected = cwd.clone();
        let work = cx
            .background_executor()
            .spawn(async move { locked(&database)?.groups(&cwd) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                if this
                    .editor
                    .as_ref()
                    .map(|e| e.draft.cwd.as_str())
                    .unwrap_or(&this.cwd)
                    == expected
                {
                    this.folders = result.map(|g| g.folders).unwrap_or_default();
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn begin(&mut self, template: Option<Template>, cx: &mut Context<Self>) {
        let preferences = cx.try_global::<crate::settings::Preferences>();
        let (kind, model) = crate::installed_providers::new_session_choice(
            preferences.unwrap_or(&Default::default()),
            Some(&self.cwd),
            cx,
        );
        let model = model.unwrap_or_default();
        let mut draft = AutomationUpsert::new(self.cwd.clone(), kind.id().into(), model);
        if let Some(template) = template {
            draft.name = template.name;
            draft.prompt = template.prompt;
            let kind = template.trigger["kind"].as_str().unwrap_or("time");
            let event = template.trigger["event"].as_str().unwrap_or("weekdays");
            let mut trigger = AutomationTrigger::new(kind, event);
            if let Some(value) = template.trigger["time"].as_str() {
                trigger.time = value.into();
            }
            if let Some(value) = template.trigger["dayOfWeek"].as_i64() {
                trigger.day_of_week = value;
            }
            if let Some(value) = template.trigger["minute"].as_i64() {
                trigger.minute = value;
            }
            draft.triggers = Some(vec![trigger]);
        }
        self.selected = None;
        self.runs.clear();
        self.set_editor(draft, false, cx);
    }
    /// The Inbox's "New pull request automation": the editor, with a
    /// trigger on `event` from `provider`.
    pub(crate) fn new_pull_request_automation(
        &mut self,
        provider: &str,
        event: &str,
        cx: &mut Context<Self>,
    ) {
        self.begin(None, cx);
        if let Some(editor) = &mut self.editor {
            editor.draft.triggers = Some(vec![AutomationTrigger::new(provider, event)]);
        }
        self.rebuild_trigger_fields(cx);
        cx.notify();
    }
    /// The Inbox's "Review with an agent" when the project has no review
    /// automation: the review setup sheet.
    /// Opens `id` in the editor once the list holds it.
    pub(crate) fn show_automation(&mut self, id: String, cx: &mut Context<Self>) {
        self.open_after_refresh = Some(id);
        self.refresh(cx);
    }
    pub(crate) fn start_review_setup(&mut self, cx: &mut Context<Self>) {
        self.open_review_setup(cx);
    }
    fn select(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(automation) = self.automations.iter().find(|a| a.id == id) else {
            return;
        };
        let draft = AutomationUpsert::from_automation(automation);
        self.selected = Some(id);
        self.runs.clear();
        self.set_editor(draft, true, cx);
        self.refresh(cx);
    }
    fn set_editor(&mut self, draft: AutomationUpsert, saved: bool, cx: &mut Context<Self>) {
        let name = cx.new(|cx| {
            let mut input = Input::automation_name(cx);
            input.set_text(draft.name.clone(), cx);
            input
        });
        let prompt = cx.new(|cx| {
            let mut input = Input::automation_instructions(cx);
            input.set_text(draft.prompt.clone(), cx);
            input
        });
        let completion = cx.new(|cx| {
            let completion =
                crate::composer_completion::Completion::new(prompt.clone(), draft.cwd.clone(), cx)
                    .inline_field();
            if let Some(store) = &self.database {
                completion.with_store(store.clone())
            } else {
                completion
            }
        });
        completion.update(cx, |completion, cx| {
            completion.set_provider(&draft.harness, cx)
        });
        let mut subscriptions = Vec::new();
        for field in [&name, &prompt] {
            subscriptions.push(cx.subscribe(field, |this, _, _: &input::Changed, cx| {
                if let Some(editor) = &mut this.editor {
                    editor.dirty = true;
                }
                cx.notify();
            }));
        }
        let last_pilot = draft.action.pilot_id().map(str::to_string);
        self.review_setup = None;
        self.editor = Some(Editor {
            draft,
            last_pilot,
            name,
            prompt,
            completion,
            fields: Vec::new(),
            saved,
            dirty: !saved,
            _subscriptions: subscriptions,
        });
        self.rebuild_trigger_fields(cx);
        self.gallery = false;
        self.all_runs = false;
        self.sync_feed(cx);
        self.history = false;
        self.confirm_delete = false;
        self.choice = None;
        self.trigger_menu = None;
        self.models = None;
        self.project_picker = None;
        self.error = None;
        self.load_folders(cx);
        self.load_controls(cx);
        cx.notify();
    }
    fn rebuild_trigger_fields(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let triggers = editor.draft.triggers.clone().unwrap_or_default();
        editor
            .fields
            .retain(|fields| triggers.iter().any(|t| t.id == fields.id));
        for trigger in triggers {
            if editor.fields.iter().any(|f| f.id == trigger.id) {
                continue;
            }
            let field = |label: &str, placeholder: &str, text: String, cx: &mut Context<Self>| {
                cx.new(|cx| {
                    let mut input = Input::field(
                        label.to_string(),
                        placeholder.to_string(),
                        content(0.35),
                        cx,
                    );
                    input.set_text(text, cx);
                    input
                })
            };
            let time = field("Trigger time", "09:00", trigger.time.clone(), cx);
            let properties = automations::trigger_properties(&trigger.kind)
                .iter()
                .map(|property| {
                    let input = field(
                        property.label,
                        property.placeholder,
                        trigger.property(property.key),
                        cx,
                    );
                    (*property, input)
                })
                .collect::<Vec<_>>();
            for input in std::iter::once(&time).chain(properties.iter().map(|(_, input)| input)) {
                editor._subscriptions.push(cx.subscribe(
                    input,
                    |this, input, _: &input::Changed, cx| {
                        // A prefilled Repository is not the user's edit.
                        if !this.quiet.remove(&input.entity_id())
                            && let Some(e) = &mut this.editor
                        {
                            e.dirty = true;
                        }
                        cx.notify();
                    },
                ));
            }
            editor.fields.push(TriggerFields {
                id: trigger.id,
                time,
                properties,
            });
        }
        self.load_repositories(cx);
    }
    /// The first problem with a trigger property, as (trigger id, key, why).
    pub(super) fn property_error(&self, cx: &App) -> Option<(String, &'static str, &'static str)> {
        let editor = self.editor.as_ref()?;
        editor.fields.iter().find_map(|fields| {
            fields.properties.iter().find_map(|(property, input)| {
                automations::trigger_property_error(property, &input.read(cx).content)
                    .map(|why| (fields.id.clone(), property.key, why))
            })
        })
    }
    /// Looks up the editor's project's repositories for each forge its
    /// triggers use, to prefill their Repository.
    fn load_repositories(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let cwd = editor.draft.cwd.clone();
        if self.repositories_cwd != cwd {
            self.repositories_cwd = cwd.clone();
            self.repositories.clear();
        }
        let Some(data_dir) = self
            .database
            .as_ref()
            .and_then(|database| locked(database).ok()?.data_dir().map(PathBuf::from))
        else {
            self.prefill_repositories(cx);
            return;
        };
        let mut wanted: Vec<String> = editor
            .draft
            .triggers
            .iter()
            .flatten()
            .filter(|trigger| {
                automations::trigger_properties(&trigger.kind)
                    .iter()
                    .any(|p| p.kind == automations::TriggerPropertyKind::Repository)
            })
            .map(|trigger| trigger.kind.clone())
            .filter(|kind| !self.repositories.contains_key(kind))
            .collect();
        wanted.sort();
        wanted.dedup();
        for provider in wanted {
            // Asked once per project and forge; a failure leaves it empty.
            self.repositories.insert(provider.clone(), Vec::new());
            let (data_dir, project, expected) =
                (data_dir.clone(), PathBuf::from(&cwd), cwd.clone());
            let work = cx.background_executor().spawn(async move {
                gespan_core::inbox::project_repositories(&data_dir, &provider, &project)
                    .map(|repos| (provider, repos))
            });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                let _ = this.update(cx, |this, cx| {
                    if let Ok((provider, repos)) = result
                        && this.repositories_cwd == expected
                    {
                        this.repositories.insert(provider, repos);
                        this.prefill_repositories(cx);
                    }
                });
            })
            .detach();
        }
        self.prefill_repositories(cx);
    }
    /// Fills each empty Repository with the project's own repository, once
    /// per trigger, so clearing it afterwards sticks. A saved automation with
    /// none already matched this repository's events, so filling it in does
    /// not count as an unsaved change.
    pub(super) fn prefill_repositories(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let mut filled = false;
        for trigger in editor.draft.triggers.iter().flatten() {
            if self.prefilled.contains(&trigger.id) {
                continue;
            }
            let Some(repository) = self.repositories.get(&trigger.kind).and_then(|r| r.first())
            else {
                continue;
            };
            let Some(input) = editor
                .fields
                .iter()
                .find(|f| f.id == trigger.id)
                .and_then(|f| f.property("repository"))
            else {
                continue;
            };
            self.prefilled.insert(trigger.id.clone());
            if input.read(cx).content.trim().is_empty() {
                self.quiet.insert(input.entity_id());
                input.update(cx, |input, cx| input.set_text(repository.clone(), cx));
                filled = true;
            }
        }
        if filled {
            cx.notify();
        }
    }
    fn collected(&self, cx: &App) -> Option<AutomationUpsert> {
        let editor = self.editor.as_ref()?;
        let mut draft = editor.draft.clone();
        draft.name = editor.name.read(cx).content.trim().to_string();
        draft.prompt = editor.prompt.read(cx).content.to_string();
        for trigger in draft.triggers.get_or_insert_with(Vec::new) {
            if let Some(fields) = editor.fields.iter().find(|f| f.id == trigger.id) {
                trigger.time = fields.time.read(cx).content.trim().to_string();
                for (property, input) in &fields.properties {
                    trigger.set_property(property.key, &input.read(cx).content);
                }
            }
        }
        draft.sync_triggers(gespan_core::time::now_ms() as i64);
        Some(draft)
    }
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.collected(cx) else {
            return;
        };
        self.upsert(draft, cx);
    }
    /// Saves `draft` and opens what was saved, selected in the list.
    fn upsert(&mut self, draft: AutomationUpsert, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.saving = true;
        self.error = None;
        let service = self.service.clone();
        let work = cx.background_executor().spawn(async move {
            service
                .lock()
                .map_err(|_| "Automations unavailable".to_string())?
                .upsert(draft)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.saving = false;
                match result {
                    Ok(saved) => {
                        this.selected = Some(saved.id.clone());
                        this.set_editor(AutomationUpsert::from_automation(&saved), true, cx);
                        this.refresh(cx);
                    }
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn toggle(&mut self, id: String, enabled: bool, cx: &mut Context<Self>) {
        let service = self.service.clone();
        let work = cx.background_executor().spawn(async move {
            service
                .lock()
                .map_err(|_| "Automations unavailable".to_string())?
                .set_enabled(&id, enabled)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(saved) => {
                        if let Some(editor) = &mut this.editor
                            && editor.draft.id == saved.id
                            && !editor.dirty
                        {
                            editor.draft.enabled = saved.enabled;
                        }
                    }
                    Err(error) => this.error = Some(error),
                }
                this.refresh(cx);
            });
        })
        .detach();
    }
    /// The editor's "Run now": runs the open automation.
    fn run(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone() {
            self.run_automation(id, cx);
        }
    }
    /// Runs automation `id` now, as a test run.
    pub(crate) fn run_automation(&mut self, id: String, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let Some(automation) = self.automations.iter().find(|a| a.id == id).cloned() else {
            return;
        };
        self.running = true;
        let service = self.service.clone();
        let work = cx.background_executor().spawn(async move {
            let run = service
                .lock()
                .map_err(|_| "Automations unavailable".to_string())?
                .run_now(&automation.id, gespan_core::time::now_ms() as i64)?;
            Ok::<_, String>(DueAutomationRun { automation, run })
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.running = false;
                match result {
                    Ok(run) => cx.emit(Event::Launch(Box::new(run))),
                    Err(error) => this.error = Some(error),
                }
                this.refresh(cx);
            });
        })
        .detach();
        cx.notify();
    }
    /// Asks with the standard confirmation before deleting the open automation.
    fn ask_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = window.prompt(
            gpui::PromptLevel::Warning,
            "Delete this automation?",
            Some("Its run history will be deleted too."),
            &["Delete", "Cancel"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if prompt.await == Ok(0) {
                let _ = this.update(cx, |this, cx| this.delete(cx));
            }
        })
        .detach();
    }
    fn delete(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let service = self.service.clone();
        let work = cx.background_executor().spawn(async move {
            service
                .lock()
                .map_err(|_| "Automations unavailable".to_string())?
                .delete(&id)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.confirm_delete = false;
                match result {
                    Ok(()) => {
                        this.editor = None;
                        this.selected = None;
                        this.gallery = true;
                        this.runs.clear();
                    }
                    Err(error) => this.error = Some(error),
                }
                this.refresh(cx);
            });
        })
        .detach();
    }
    fn load_controls(&mut self, cx: &mut Context<Self>) {
        self.model_controls.clear();
        self.request_generation += 1;
        let generation = self.request_generation;
        let Some(editor) = &self.editor else {
            return;
        };
        let kind = Kind::from_id(&editor.draft.harness);
        let model = gespan_core::store::native_model(&editor.draft.model, &editor.draft.harness)
            .unwrap_or_default();
        let profile = crate::accounts::get(cx)
            .map(|a| a.read(cx).selected(kind, &editor.draft.cwd))
            .unwrap_or_default();
        let work = cx
            .background_executor()
            .spawn(async move { gespan_core::catalog::models_for(kind, &profile) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.request_generation != generation {
                    return;
                }
                if let Ok(models) = result
                    && let Some(model) = models
                        .iter()
                        .find(|m| m.id == model)
                        .or_else(|| models.iter().find(|m| m.default))
                {
                    this.model_controls = model.controls.clone();
                    if !model.efforts.is_empty()
                        && !this.model_controls.iter().any(|c| {
                            matches!(
                                c.id.as_str(),
                                "reasoningEffort" | "reasoning_effort" | "effort" | "reasoning"
                            )
                        })
                    {
                        this.model_controls
                            .push(gespan_core::catalog::ModelControl {
                                id: "reasoningEffort".into(),
                                name: "Reasoning".into(),
                                current: model
                                    .default_effort
                                    .clone()
                                    .unwrap_or_else(|| "medium".into()),
                                choices: model
                                    .efforts
                                    .iter()
                                    .map(|e| (e.clone(), e.clone()))
                                    .collect(),
                            });
                    }
                    if !model.tiers.is_empty()
                        && !this
                            .model_controls
                            .iter()
                            .any(|c| c.id == "serviceTier" || c.id == "service_tier")
                    {
                        let mut choices = vec![("default".into(), "Standard".into())];
                        choices.extend(model.tiers.clone());
                        this.model_controls
                            .push(gespan_core::catalog::ModelControl {
                                id: "serviceTier".into(),
                                name: "Speed".into(),
                                current: "default".into(),
                                choices,
                            });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn choose_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The review sheet's Model phrase, else the editor's model.
        let (harness, model, cwd) = match (&self.review_setup, &self.editor) {
            (Some(setup), _) => (&setup.input.harness, &setup.input.model, &setup.input.cwd),
            (None, Some(editor)) => (
                &editor.draft.harness,
                &editor.draft.model,
                &editor.draft.cwd,
            ),
            (None, None) => return,
        };
        let kind = Kind::from_id(harness);
        let profile = crate::accounts::get(cx)
            .map(|a| a.read(cx).selected(kind, cwd))
            .unwrap_or_default();
        let picker = cx.new(|cx| {
            ModelList::new_for(
                kind,
                gespan_core::store::native_model(model, harness),
                cwd,
                profile,
                cx,
            )
        });
        self.picker_subscription = Some(cx.subscribe_in(
            &picker,
            window,
            |this, _, picked: &ModelPicked, window, cx| {
                if this.review_setup.is_some() {
                    this.set_review_model(picked.0, picked.1.clone(), cx);
                    this.models = None;
                    window.focus(&this.focus, cx);
                    cx.notify();
                    return;
                }
                if let Some(editor) = &mut this.editor {
                    editor.set_model(picked.0, picked.1.clone(), cx);
                }
                this.models = None;
                this.load_controls(cx);
                window.focus(&this.focus, cx);
                cx.notify();
            },
        ));
        window.focus(&picker.read(cx).search_focus(cx), cx);
        self.models = Some(picker);
        self.choice = None;
        self.trigger_menu = None;
        cx.notify();
    }
    /// Opens the project picker. A new automation picks its project; a saved
    /// one keeps its project for good, so picking duplicates it there.
    fn choose_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let duplicate = editor.saved;
        let picker = cx.new(|cx| {
            ProjectPicker::new(&self.projects, &editor.draft.cwd, cx)
                .appearance(self.appearances.clone())
        });
        self.picker_subscription = Some(cx.subscribe_in(
            &picker,
            window,
            move |this, _, picked: &ProjectPicked, window, cx| {
                this.project_picker = None;
                match picked {
                    ProjectPicked::Project(path) if duplicate => {
                        this.duplicate_into(path, cx);
                    }
                    ProjectPicked::Project(path) => {
                        if let Some(editor) = &mut this.editor {
                            editor.draft.cwd = path.clone();
                            editor.draft.session_folder_id.clear();
                            editor
                                .completion
                                .update(cx, |completion, cx| completion.set_cwd(path, cx));
                            editor.dirty = true;
                        }
                        this.load_folders(cx);
                        this.load_controls(cx);
                    }
                    ProjectPicked::New => this.browse_project(cx),
                    ProjectPicked::Remote => {}
                }
                window.focus(&this.project_focus, cx);
                cx.notify();
            },
        ));
        window.focus(&picker.read(cx).search_focus(cx), cx);
        self.project_picker = Some(picker);
        self.choice = None;
        self.trigger_menu = None;
        cx.notify();
    }
    /// Opens a new, unsaved copy of the automation being edited, set to run
    /// in `cwd`. The original stays as it is, in its own project.
    pub(super) fn duplicate_into(&mut self, cwd: &str, cx: &mut Context<Self>) {
        let Some(draft) = self.collected(cx) else {
            return;
        };
        let copy = draft.duplicate_into(cwd);
        self.selected = None;
        self.runs.clear();
        self.set_editor(copy, false, cx);
        if let Some(editor) = &mut self.editor {
            editor.dirty = true;
        }
        cx.notify();
    }
    fn browse_project(&mut self, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose project".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = prompt.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(Ok(Some(paths))) = result
                    && let Some(path) = paths.first()
                {
                    let path = path.to_string_lossy().to_string();
                    if !this.projects.contains(&path) {
                        this.projects.push(path.clone());
                    }
                    if this.editor.as_ref().is_some_and(|e| e.saved) {
                        this.duplicate_into(&path, cx);
                        return;
                    }
                    if let Some(e) = &mut this.editor {
                        e.draft.cwd = path;
                        e.completion
                            .update(cx, |completion, cx| completion.set_cwd(&e.draft.cwd, cx));
                        e.draft.session_folder_id.clear();
                        e.dirty = true;
                    }
                    this.load_folders(cx);
                    this.load_controls(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

fn project_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.into())
}
/// A glass plate button: the page's secondary actions.
fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    glass::button(id, label, glass::Button::Glass).role(Role::Button)
}
/// The one main answer on a sheet: Create, Save, Turn on.
fn primary_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    glass::button(id, label, glass::Button::Primary).role(Role::Button)
}
/// The quiet way out: Cancel, Reset.
fn ghost_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    glass::button(id, label, glass::Button::Ghost).role(Role::Button)
}
impl Render for Automations {
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.filter.read(cx).content.to_lowercase();
        let visible: Vec<_> = self
            .automations
            .iter()
            .filter(|a| {
                format!("{} {} {}", a.name, a.prompt, a.cwd)
                    .to_lowercase()
                    .contains(query.trim())
            })
            .cloned()
            .collect();
        let list = self.render_list(&visible, &query, cx);
        let aside = div()
            .w(px(340.))
            .flex_shrink_0()
            .border_r_1()
            .border_color(glass::hairline())
            .bg(if is_light() {
                content(0.03)
            } else {
                black(0.12)
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(18.))
                    .pt(px(22.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(glass::page_header(
                        "Automations",
                        "What starts on its own, and every run it made.",
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                glass::field()
                                    .flex_1()
                                    .min_w_0()
                                    .child(icon("search", 14.).text_color(content(0.55)))
                                    .child(div().flex_1().min_w_0().child(self.filter.clone())),
                            )
                            .child(
                                // Reversed so the plus leads the word.
                                glass::button("new-automation", "New", glass::Button::Primary)
                                    .debug_selector(|| "new-automation".into())
                                    .role(Role::Button)
                                    .aria_label("New automation")
                                    .px(px(12.))
                                    .gap(px(6.))
                                    .flex_row_reverse()
                                    .child(icon("plus", 13.).text_color(background_base()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_gallery(cx);
                                    })),
                            ),
                    ),
            )
            .child(list);
        let main_content = if self.review_setup.is_some() {
            self.render_review_setup(cx)
        } else if self.showing_runs() {
            self.feed.clone().into_any_element()
        } else if self.gallery || self.editor.is_none() {
            self.render_gallery(cx)
        } else {
            self.render_editor(cx)
        };
        let mut root = div()
            .id("automations-view")
            .role(Role::Region)
            .aria_label("Automations")
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .text_color(content(1.))
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    // Let the trigger menu close its active submenu first.
                    if this.trigger_menu.is_some() {
                        cx.propagate();
                        return;
                    }
                    if this.confirm_delete {
                        this.confirm_delete = false;
                    } else if this.choice.is_some()
                        || this.trigger_menu.is_some()
                        || this.models.is_some()
                        || this.project_picker.is_some()
                    {
                        if this.project_picker.is_some() {
                            window.focus(&this.project_focus, cx);
                        }
                        this.choice = None;
                        this.trigger_menu = None;
                        this.models = None;
                        this.project_picker = None;
                    } else if this.feed.read(cx).menu_open() {
                        cx.propagate();
                        return;
                    } else if !this.showing_runs() && !this.automations.is_empty() {
                        // An editor, the gallery or the review sheet gives
                        // way to All runs; All runs closes the page.
                        this.show_every_run(cx);
                    } else if this.review_setup.is_some()
                        || (this.editor.is_some() && !this.gallery)
                    {
                        this.show_gallery(cx);
                    } else {
                        cx.emit(Event::Close);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                div().flex_1().min_h_0().flex().child(aside).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .when_some(self.error.clone(), |d, error| {
                            d.child(
                                div()
                                    .m(px(16.))
                                    .p(px(10.))
                                    .rounded(px(8.))
                                    .bg(gpui::rgba(0xf8717114))
                                    .text_size(px(12.))
                                    .text_color(rgb(0xfca5a5))
                                    .child(error),
                            )
                        })
                        .child(main_content),
                ),
            );
        if let Some(menu) = &self.trigger_menu {
            root = root.child(
                menu.read(cx)
                    .popover(Anchor::Slot(self.trigger_anchor.clone()), cx),
            );
        }
        if let Some(menu) = &self.choice {
            let weak = cx.weak_entity();
            let field = menu.field.clone();
            root = root.child(
                popover("automation-choice", Anchor::Slot(menu.anchor.clone()))
                    .width(250.)
                    .on_dismiss(move |_, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.choice = None;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .id("automation-choices")
                            .max_h(px(360.))
                            .overflow_y_scroll()
                            .p(px(4.))
                            .children(menu.options.iter().enumerate().map(
                                |(index, (value, label))| {
                                    let field = field.clone();
                                    let value = value.clone();
                                    div()
                                        .id(("automation-choice", index))
                                        .role(Role::MenuItem)
                                        .aria_label(label.clone())
                                        .px(px(8.))
                                        .py(px(8.))
                                        .rounded(px(6.))
                                        .text_size(px(13.))
                                        .hover(|s| s.bg(content(0.07)))
                                        .child(label.clone())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.apply_choice(field.clone(), value.clone(), cx)
                                        }))
                                },
                            )),
                    ),
            );
        }
        if let Some(picker) = &self.models {
            let weak = cx.weak_entity();
            root = root.child(
                popover(
                    "automation-model-picker",
                    Anchor::Slot(self.model_anchor.clone()),
                )
                .width(340.)
                .on_dismiss(move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.models = None;
                        cx.notify();
                    });
                })
                .child(self.render_model_settings(cx))
                .child(div().h(px(440.)).child(picker.clone())),
            );
        }
        if let Some(picker) = &self.project_picker {
            let weak = cx.weak_entity();
            root = root.child(
                popover(
                    "automation-project-picker",
                    Anchor::Slot(self.project_anchor.clone()),
                )
                .width(320.)
                .on_dismiss(move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.project_picker = None;
                        cx.notify();
                    });
                })
                .when_some(self.duplicate_hint(), |d, hint| {
                    d.child(
                        div()
                            .id("automation-duplicate-hint")
                            .debug_selector(|| "automation-duplicate-hint".into())
                            .role(Role::Note)
                            .px(px(12.))
                            .py(px(10.))
                            .border_b_1()
                            .border_color(content(0.07))
                            .text_size(px(12.))
                            .text_color(content(0.6))
                            .child(hint),
                    )
                })
                .child(picker.clone()),
            );
        }
        root
    }
}
