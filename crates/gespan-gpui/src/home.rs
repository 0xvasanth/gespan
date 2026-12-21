//! Home: one page that says how the day is going (V3, "one list by
//! project"). What needs you, then every project with its live chats
//! inline; beside them four tiles and today's events, each a click away
//! from its own page.
//!
//! Nothing here is stored. The shell hands the page a [`Data`] snapshot of
//! what it already knows (Tasks, the open agents, the Inbox, the projects
//! and their Pilots) and the page reads the automation run records itself,
//! the way Runs does.
//!
//! - `model`: the snapshot and the pure functions over it.
//! - `panels`: the header, the tiles (a [`TileKind`] table), Needs you and
//!   Today, and the shapes they share.
//! - `by_project`: the projects list.
use crate::{
    glass::{self, Button, Tone},
    my_tasks::{self, Source},
    theme::*,
};
use chrono::{Local, TimeZone, Timelike};
use gespan_core::agent::Decision;
use gespan_core::automations::{AutomationRun, Service};
use gespan_core::tasks::Kind;
use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, Role,
    SharedString, Task, Window, canvas, div, prelude::*, px, relative,
};
use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

mod by_project;
mod figures;
mod model;
mod panels;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use by_project::{groups, pilot_line};
use figures::*;
pub(crate) use figures::{AutomationFacts, RunOwner};
pub(crate) use model::*;
use panels::*;

const DAY_MS: i64 = 86_400_000;
/// How often the page asks the shell for a fresh snapshot while shown.
const TICK: Duration = Duration::from_secs(5);
/// Run records reload every this many ticks (30 seconds, as on Runs).
const RUNS_EVERY: u32 = 6;
/// Enough runs for a busy month; the service caps a read at 500.
const RUN_LIMIT: usize = 500;
/// Rows Needs you shows before it says how many more there are.
const WAITING_ROWS: usize = 3;
/// The widest Home's content grows. Past this a big screen gets margins,
/// not stretched panels.
pub(crate) const MAX_WIDTH: f32 = 1200.;
/// Narrower than this, the two columns stack into one.
const COLUMNS_FROM: f32 = 860.;
/// The right column's share of the row: the mock's 1.6 : 1.
const RIGHT_SHARE: f32 = 1. / 2.6;
/// Stacked, narrower than this the four tiles sit two to a row; narrower
/// than `ONE_TILE_BELOW`, one to a row.
const FOUR_TILES_FROM: f32 = 720.;
const ONE_TILE_BELOW: f32 = 380.;

/// How Home arranges itself in a content area this wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    /// Needs you and the projects on the left, the tiles and Today on the
    /// right; else one column, in that order.
    pub(crate) columns: bool,
    pub(crate) tiles_per_row: usize,
}

/// Before the page has been measured (`width` 0) it lays out as wide. In
/// two columns the tiles sit two by two in the right one.
pub(crate) fn layout(width: f32) -> Layout {
    let columns = width <= 0. || width >= COLUMNS_FROM;
    Layout {
        columns,
        tiles_per_row: if columns {
            2
        } else if width >= FOUR_TILES_FROM {
            4
        } else if width >= ONE_TILE_BELOW {
            2
        } else {
            1
        },
    }
}
const TIMELINE_ROWS: usize = 6;

/// The range the header's segmented control scopes the counts to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Range {
    #[default]
    Today,
    Week,
    Month,
}

impl Range {
    pub(crate) const ALL: [Range; 3] = [Range::Today, Range::Week, Range::Month];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Week => "7 days",
            Self::Month => "30 days",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Week => "week",
            Self::Month => "month",
        }
    }
    /// Calendar days the range covers, today included.
    pub(crate) fn days(self) -> usize {
        match self {
            Self::Today => 1,
            Self::Week => 7,
            Self::Month => 30,
        }
    }
    /// The runs tile's label.
    pub(crate) fn runs_label(self) -> &'static str {
        match self {
            Self::Today => "Runs today",
            Self::Week => "Runs, 7 days",
            Self::Month => "Runs, 30 days",
        }
    }
    /// How the summary sentence names the range.
    pub(crate) fn phrase(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Week => "in the last 7 days",
            Self::Month => "in the last 30 days",
        }
    }
}

/// The page a headline tile or a panel link opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    MyTasks,
    Agents,
    Runs,
    Inbox,
}

pub(crate) enum Event {
    /// Answer a task the way My tasks does; the shell routes it there.
    Task(my_tasks::Event),
    /// Open My tasks on this task, to answer it in full.
    OpenTask(String),
    Open(Page),
    /// Open the agent's chat, or its Pilot.
    OpenAgent(i64),
    /// Set up a Pilot for the project at this path, in the Pilot's Setup.
    SetUpPilot(String),
    /// The page is on screen and wants the shell's latest snapshot.
    Refresh,
}

pub(crate) struct Home {
    focus: FocusHandle,
    range: Range,
    data: Data,
    service: Option<Arc<Mutex<Service>>>,
    runs: Vec<AutomationRun>,
    /// What Home knows of each automation, by id: its name for the
    /// timeline, its owner for the project rows.
    automations: HashMap<String, AutomationFacts>,
    generation: u64,
    ticker: Option<Task<()>>,
    /// The content's width at the last paint, for [`layout`].
    width: Rc<Cell<f32>>,
}

impl EventEmitter<Event> for Home {}

impl Focusable for Home {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Home {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            range: Range::default(),
            data: Data::default(),
            service: None,
            runs: Vec::new(),
            automations: HashMap::new(),
            generation: 0,
            ticker: None,
            width: Rc::new(Cell::new(0.)),
        }
    }

    #[cfg(test)]
    pub(crate) fn range(&self) -> Range {
        self.range
    }

    pub(crate) fn set_range(&mut self, range: Range, cx: &mut Context<Self>) {
        if self.range != range {
            self.range = range;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub(crate) fn waiting_for_test(&self) -> &[Waiting] {
        &self.data.waiting
    }

    pub(crate) fn set_data(&mut self, data: Data, cx: &mut Context<Self>) {
        if self.data != data {
            self.data = data;
            cx.notify();
        }
    }

    /// The automation service, once the shell has opened it. The first one
    /// handed over loads the runs.
    pub(crate) fn set_service(&mut self, service: Arc<Mutex<Service>>, cx: &mut Context<Self>) {
        if self.service.is_none() {
            self.service = Some(service);
            self.reload_runs(cx);
        }
    }

    /// The run records, as Runs reads them, and what Home knows of each
    /// automation.
    pub(crate) fn set_runs(
        &mut self,
        runs: Vec<AutomationRun>,
        automations: HashMap<String, AutomationFacts>,
        cx: &mut Context<Self>,
    ) {
        self.runs = runs;
        self.automations = automations;
        cx.notify();
    }

    fn reload_runs(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        let work = cx.background_executor().spawn(async move {
            let mut service = service
                .lock()
                .map_err(|_| "Automations are unavailable".to_string())?;
            let runs = service.recent_runs(RUN_LIMIT)?;
            let automations = service
                .list()?
                .into_iter()
                .map(|automation| (automation.id.clone(), AutomationFacts::of(automation)))
                .collect();
            Ok::<_, String>((runs, automations))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                match result {
                    Ok((runs, automations)) => this.set_runs(runs, automations, cx),
                    Err(error) => tracing::warn!(%error, "Home could not read runs"),
                }
            });
        })
        .detach();
    }

    /// On screen: ask for a snapshot now and every few seconds, and reload
    /// the runs every half minute.
    pub(crate) fn shown(&mut self, cx: &mut Context<Self>) {
        self.reload_runs(cx);
        cx.emit(Event::Refresh);
        if self.ticker.is_none() {
            self.ticker = Some(cx.spawn(async move |this, cx| {
                let mut ticks = 0u32;
                loop {
                    cx.background_executor().timer(TICK).await;
                    ticks += 1;
                    let reload = ticks.is_multiple_of(RUNS_EVERY);
                    let alive = this.update(cx, |this, cx| {
                        if reload {
                            this.reload_runs(cx);
                        }
                        cx.emit(Event::Refresh);
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            }));
        }
    }

    pub(crate) fn hidden(&mut self) {
        self.ticker = None;
    }

    /// The counts the tiles and the summary show for the current range.
    pub(crate) fn run_counts(&self, now: i64) -> RunCounts {
        run_counts(&self.runs, day_start(now, self.range.days() - 1))
    }

    pub(crate) fn summary(&self, now: i64) -> String {
        let working = self.data.working.len();
        summary(
            working,
            self.data.waiting.len(),
            self.run_counts(now),
            self.range,
        )
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = gespan_core::time::now_ms() as i64;
        let Layout { columns, .. } = layout(self.width.get());
        // The mock's 1.6 : 1 split: what needs you and the projects on the
        // left, the tiles and today's events on the right.
        let left = |this: &Self, cx: &mut Context<Self>| {
            [this.waiting_panel(now, cx), this.by_project_panel(now, cx)]
        };
        let right =
            |this: &Self, cx: &mut Context<Self>| [this.tiles(now, cx), this.today_panel(now)];
        let column = || div().min_w_0().flex().flex_col().gap(px(14.));
        let body = if columns {
            div()
                .flex()
                .items_start()
                .gap(px(14.))
                .child(column().flex_1().children(left(self, cx)))
                .child(
                    column()
                        .w(relative(RIGHT_SHARE))
                        .flex_none()
                        .children(right(self, cx)),
                )
        } else {
            column().children(left(self, cx)).children(right(self, cx))
        };
        // Measures the content each paint; a new width lays the page out again.
        let width = self.width.clone();
        let entity = cx.entity_id();
        let measure = canvas(
            move |bounds, _, cx| {
                let now = bounds.size.width.as_f32();
                if (now - width.get()).abs() >= 1. {
                    width.set(now);
                    cx.notify(entity);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .id("home")
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .text_color(content(1.))
            .child(
                div()
                    .w_full()
                    .max_w(px(MAX_WIDTH + 64.))
                    .mx_auto()
                    .px(px(32.))
                    .pt(px(26.))
                    .pb(px(24.))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .child(measure)
                            .child(self.header(now, cx))
                            .child(div().pt(px(18.)).child(body)),
                    ),
            )
    }
}

/// How Home names an Inbox item: `gespan#476` for a pull request or issue,
/// the tracker's own key (`ENG-7`) otherwise, else its title.
pub(crate) fn item_reference(item: &gespan_core::inbox::Item) -> String {
    let repo = item.repo.rsplit('/').next().unwrap_or("");
    if !repo.is_empty() && item.number > 0 {
        format!("{repo}#{}", item.number)
    } else if !item.identifier.trim().is_empty() {
        item.identifier.trim().to_owned()
    } else {
        item.title.trim().to_owned()
    }
}
