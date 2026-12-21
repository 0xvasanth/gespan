//! The queue column: the page header, the Waiting / Answered / Decisions
//! control, search and filter, the tasks as glass rows (on Waiting, what
//! waits on you and then what you answered today), and the keys hint.
//!
//! This column is the page's side list. When the shared `SideCard` lands
//! (`ui/side_card.rs`), `list_column` is what moves behind its `SideList`:
//! the sections, rows and selection already live here alone.
use super::*;
use crate::glass::{self, Tone};
use gpui::{AnyElement, BoxShadow, Div, FontWeight, Hsla, Role, SharedString, Stateful, list, px};

/// The queue column's width, as in the approved design.
pub(super) const LIST_WIDTH: f32 = 360.;
/// The narrowest the queue gets on a small window: rows still show a
/// title, its source and the status pills, and the compact tabs fit.
pub(super) const LIST_MIN_WIDTH: f32 = 300.;
/// The narrowest queue the tabs fit in with all three counts.
pub(super) const FULL_TABS_WIDTH: f32 = 348.;
/// The share of the page the queue takes between those two widths.
pub(super) const LIST_SHARE: f32 = 0.36;

/// The queue's width on a page `page_width` wide: the design's 360pt from
/// a 1000pt page up, narrowing with the page below that, never under 300pt.
/// The column lays itself out with the same rule in flex terms.
pub(super) fn queue_width(page_width: f32) -> f32 {
    (page_width * LIST_SHARE).clamp(LIST_MIN_WIDTH, LIST_WIDTH)
}

/// Whether a page `page_width` wide narrows the queue past where the tabs
/// fit with every count: then only Waiting's count, the one that asks for
/// you, stays.
pub(super) fn compact_tabs(page_width: f32) -> bool {
    queue_width(page_width) < FULL_TABS_WIDTH
}
/// An Answered row's height with its gap: 12pt padding and a 1pt edge
/// each side around a title, a line and the pills.
const ROW_HEIGHT_HINT: f32 = 97.;
/// A Waiting or decision row has no pills: a title and a line.
const SHORT_ROW_HEIGHT_HINT: f32 = 68.;

/// A kind's mark in the list and on the card.
pub(super) fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Approval => "task-terminal",
        Kind::Question | Kind::PilotChoice => "task-question",
        Kind::FlowApproval => "task-flow",
        Kind::DraftReview => "git-pull-request-draft",
        Kind::Decision => "note",
    }
}

/// The word on a row's status pill, and its tone: approvals wait in yellow,
/// the rest in the quiet tone.
pub(super) fn kind_status(kind: Kind) -> (&'static str, Tone) {
    match kind {
        Kind::Approval => ("Approval", Tone::Waiting),
        Kind::Question => ("Question", Tone::Muted),
        Kind::FlowApproval => ("Flow", Tone::Muted),
        Kind::PilotChoice => ("Choice", Tone::Muted),
        Kind::DraftReview => ("Review", Tone::Muted),
        Kind::Decision => ("Decision", Tone::Muted),
    }
}

/// The colour of a kind's mark on its tile.
fn kind_ink(kind: Kind) -> Hsla {
    let (dark, light) = match kind {
        Kind::Approval => (0xe8c547, 0xa86b00),
        Kind::Question | Kind::PilotChoice => (0xc0affc, 0x6d4fd6),
        Kind::FlowApproval => (0x6ee7b7, 0x15874f),
        // A draft review waits quietly, like the muted status beside it.
        Kind::DraftReview => (0xa3a3a3, 0x666666),
        // A decision to review: the questions' violet, since it comes from
        // one.
        Kind::Decision => (0xc0affc, 0x6d4fd6),
    };
    gpui::rgb(if is_light() { light } else { dark }).into()
}

/// The faint ink of times and hints (the design's third text tone).
pub(super) fn faint() -> Hsla {
    content(if is_light() { 0.5 } else { 0.56 })
}

/// The design's `.pill` top line: a faint inset highlight that lifts the
/// pill off the glass.
pub(super) fn pill_highlight() -> BoxShadow {
    BoxShadow::new(px(0.), px(1.), white(if is_light() { 0.9 } else { 0.06 })).inset()
}

/// The square a kind's mark sits on, at the start of a row or the card.
pub(super) fn tile(kind: Kind, side: f32) -> Div {
    div()
        .size(px(side))
        .flex_shrink_0()
        .rounded(px(side * 0.28))
        .bg(if is_light() {
            glass::fill_strong()
        } else {
            white(0.07)
        })
        .border_1()
        .border_color(glass::edge())
        .flex()
        .items_center()
        .justify_center()
        .child(icon(kind_icon(kind), side * 0.5).text_color(kind_ink(kind)))
}

/// "3m", "2h", "1d": how long a task has waited.
pub(super) fn waited(ms: u64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0 => "now".into(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

/// "2h 14m", "1d 3h", "12m": the wait to the minute, for the pane's status.
pub(super) fn waited_long(ms: u64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0 => "just now".into(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => match minutes % 60 {
            0 => format!("{}h", minutes / 60),
            m => format!("{}h {m}m", minutes / 60),
        },
        _ => match (minutes % 1440) / 60 {
            0 => format!("{}d", minutes / 1440),
            h => format!("{}d {h}h", minutes / 1440),
        },
    }
}

/// A small uppercase label over a run of rows.
pub(super) fn group_label(
    selector: String,
    label: impl Into<SharedString>,
    first: bool,
) -> AnyElement {
    glass::eyebrow(label)
        .debug_selector(move || selector.clone())
        .px(px(8.))
        .pt(px(if first { 4. } else { 12. }))
        .pb(px(4.))
        .into_any_element()
}

/// A row in any of the three lists: transparent until hovered; the selected
/// one is a raised glass plate.
pub(super) fn task_row(id: String, on: bool) -> Stateful<Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .role(Role::ListBoxOption)
        .aria_selected(on)
        .cursor_pointer()
        .flex_shrink_0()
        .p(px(12.))
        .rounded(px(12.))
        .flex()
        .gap(px(12.))
        .border_1()
        .border_color(gpui::transparent_black())
        .when(on, |d| {
            d.bg(if is_light() {
                glass::fill_strong()
            } else {
                white(0.07)
            })
            .border_color(if is_light() {
                glass::edge()
            } else {
                white(0.12)
            })
            .shadow(vec![
                BoxShadow::new(px(0.), px(1.), white(if is_light() { 0.9 } else { 0.08 })).inset(),
            ])
        })
        // The design's row hover is a touch lighter than the shared wash.
        .when(!on, |d| d.hover(|s| s.bg(content(0.05))))
}

/// A faint bar standing in for a line of text `width` wide, centred in a
/// line box as tall as the text it replaces.
fn ghost_line(line: f32, bar: f32, width: gpui::DefiniteLength) -> Div {
    div().h(px(line)).flex().items_center().child(
        div()
            .h(px(bar))
            .w(width)
            .rounded_full()
            .bg(content(if is_light() { 0.07 } else { 0.06 })),
    )
}

/// What an empty queue shows: three placeholder rows in the real rows'
/// shape and height, fading down the column, so the column keeps its
/// structure while the pane beside it says why it is empty. The sentence
/// stays on the list for screen readers. `pills` draws the status line the
/// Waiting and Answered rows have and decision rows do not.
pub(super) fn ghost_rows(label: &'static str, pills: bool) -> AnyElement {
    let row = |ix: usize, fade: f32, title: f32, line: f32| {
        div()
            .debug_selector(move || format!("my-tasks-ghost-{ix}"))
            .flex_shrink_0()
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_dashed()
            .border_color(content(if is_light() { 0.12 } else { 0.1 }))
            .flex()
            .gap(px(12.))
            .opacity(fade)
            .when(pills, |d| {
                d.child(
                    div()
                        .size(px(32.))
                        .flex_shrink_0()
                        .rounded(px(9.))
                        .bg(glass::fill())
                        .border_1()
                        .border_color(glass::edge()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(ghost_line(18., 9., gpui::relative(title)))
                    .child(ghost_line(17., 8., gpui::relative(line)))
                    .when(pills, |d| {
                        d.child(
                            div()
                                .mt(px(4.))
                                .h(px(22.))
                                .w(px(68.))
                                .rounded_full()
                                .border_1()
                                .border_color(glass::edge()),
                        )
                    }),
            )
    };
    div()
        .id("my-tasks-list-empty")
        .debug_selector(|| "my-tasks-list-empty".into())
        .role(Role::Note)
        .aria_label(label)
        .pt(px(4.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(row(0, 1., 0.62, 0.44))
        .child(row(1, 0.6, 0.5, 0.56))
        .child(row(2, 0.3, 0.7, 0.38))
        .into_any_element()
}

/// A row's first line: the bold title, and a time at the far end.
pub(super) fn row_title(title: String, time: Option<(String, Hsla)>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .when_some(time, |d, (time, ink)| {
            d.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(ink)
                    .child(time),
            )
        })
}

/// A row's second line, muted.
pub(super) fn row_line(text: String) -> Div {
    div()
        .truncate()
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(content(0.62))
        .child(text)
}

/// The Waiting tab's sections, in order (V3 Tasks, variant A): what waits
/// on you, then what you answered today, so the list shows both at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    WaitingOnYou,
    AnsweredToday,
}

impl Section {
    pub(super) const ALL: [Section; 2] = [Section::WaitingOnYou, Section::AnsweredToday];

    /// Its label's selector suffix and its words.
    pub(super) fn facts(self) -> (&'static str, &'static str) {
        match self {
            Section::WaitingOnYou => ("waiting", "Waiting on you"),
            Section::AnsweredToday => ("answered-today", "Answered today"),
        }
    }
}

/// Answers from today the Waiting tab lists under its own; the rest are a
/// click away on Answered.
pub(super) const ANSWERED_TODAY_ROWS: usize = 5;

/// A coloured project mark's letter: near-black, legible on every project colour.
const MARK_INK: u32 = 0x06121f;

/// The letter tile that leads a row: the project's first letter, on the
/// project's colour as the sidebar paints it; on plain glass when the task
/// belongs to no open project.
pub(super) fn project_mark(project: &str, color: Option<u32>) -> Div {
    let name = super::project_display(project);
    let letter: String = name
        .chars()
        .next()
        .map(|c| c.to_lowercase().collect())
        .unwrap_or_default();
    div()
        .size(px(28.))
        .flex_shrink_0()
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|d| match color {
            // The mock's dark ink on the project colour.
            Some(color) => d.bg(gpui::rgb(color)).text_color(gpui::rgb(MARK_INK)),
            None => d
                .bg(glass::fill())
                .border_1()
                .border_color(glass::edge())
                .text_color(content(0.75)),
        })
        .child(letter)
}

/// A row's second line: the project, the agent that asked, then where it
/// was asked ("gespan · Claude Code · Build the glass Home").
pub(super) fn origin_line(project: &str, agent: Option<&str>, source: &str) -> String {
    [
        Some(super::project_display(project).as_str()),
        agent,
        Some(source),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// The records answered (not withdrawn) at or after `since`, in order.
pub(super) fn answered_since(records: Vec<&TaskRecord>, since: u64) -> Vec<&TaskRecord> {
    records
        .into_iter()
        .filter(|record| record.status == gespan_core::tasks::Status::Answered)
        .filter(|record| record.closed_at.is_some_and(|at| at >= since))
        .collect()
}

/// The hint along the bottom of the list.
pub(super) const LIST_FOOTER: &str = "J / K to move \u{b7} answering opens the next one";

/// One entry in the queue: a group label, or a row by the key of what it
/// shows. The list keeps only these; a row's element is built when the row
/// scrolls into view, so a long Answered list costs only what is on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum QueueRow {
    Group {
        selector: String,
        label: String,
        first: bool,
    },
    Waiting(String),
    Past(String),
    Decision(i64),
}

impl MyTasks {
    /// The Waiting tab's queue, one run of rows per [`Section`], and the
    /// row selected.
    fn waiting_queue(&self, cx: &gpui::App) -> (Vec<QueueRow>, Option<QueueRow>) {
        let shown = self.visible(cx);
        let selected = self
            .selected_in(&shown)
            .map(|t| QueueRow::Waiting(t.key.clone()));
        let mut rows = Vec::new();
        for section in Section::ALL {
            let entries: Vec<QueueRow> = match section {
                // `visible` is longest wait first.
                Section::WaitingOnYou => shown
                    .iter()
                    .map(|task| QueueRow::Waiting(task.key.clone()))
                    .collect(),
                Section::AnsweredToday => self
                    .answered_today(cx)
                    .into_iter()
                    .take(ANSWERED_TODAY_ROWS)
                    .map(|record| QueueRow::Past(record.key.clone()))
                    .collect(),
            };
            if entries.is_empty() {
                continue;
            }
            let (id, label) = section.facts();
            rows.push(QueueRow::Group {
                selector: format!("my-tasks-group-{id}"),
                label: label.into(),
                first: rows.is_empty(),
            });
            rows.extend(entries);
        }
        (rows, selected)
    }

    /// Requests answered since midnight that search and filters leave,
    /// newest first.
    fn answered_today(&self, cx: &gpui::App) -> Vec<&TaskRecord> {
        let midnight = crate::home::day_start(self.now_ms as i64, 0).max(0) as u64;
        answered_since(self.visible_past(cx), midnight)
    }

    fn waiting_row(&self, task: &TaskItem, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let key = task.key.clone();
        let wait = self.now_ms.saturating_sub(task.since_ms);
        task_row(format!("my-tasks-row-{}", task.key), on)
            .aria_label(SharedString::from(task.headline.clone()))
            .child(project_mark(
                &task.project,
                self.project_color(&task.project),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(row_title(
                        task.headline.clone(),
                        Some((waited(wait), faint())),
                    ))
                    .child(row_line(origin_line(
                        &task.project,
                        task.agent.as_deref(),
                        &task.source_label,
                    ))),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.select(&key, cx)))
            .into_any_element()
    }

    /// The queue entry at `ix`, built for the list as it comes into view.
    /// Each entry carries the 4pt gap that separates rows.
    fn queue_row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.queue.get(ix).cloned() else {
            return div().into_any_element();
        };
        let on = self.queue_selected.as_ref() == Some(&row);
        let element = match &row {
            QueueRow::Group {
                selector,
                label,
                first,
            } => Some(group_label(selector.clone(), label.clone(), *first)),
            QueueRow::Waiting(key) => self
                .tasks
                .iter()
                .find(|t| &t.key == key)
                .map(|task| self.waiting_row(task, on, cx)),
            QueueRow::Past(key) => self
                .past
                .iter()
                .find(|t| &t.key == key)
                .map(|record| self.past_row(record, on, cx)),
            QueueRow::Decision(id) => self
                .decisions
                .iter()
                .find(|d| d.id == *id)
                .map(|decision| self.decision_row(decision, on, cx)),
        };
        div().pb(px(4.)).children(element).into_any_element()
    }

    /// Brings the list up to date with the tab shown: a changed queue is
    /// measured again (keeping the scroll position on the same tab), and a
    /// newly selected row is scrolled into view.
    fn sync_queue(&mut self, cx: &gpui::App) {
        let (rows, selected) = match self.tab {
            Tab::Waiting => self.waiting_queue(cx),
            Tab::Answered => self.past_queue(cx),
            Tab::Decisions => self.decision_queue(cx),
        };
        // Rows not yet measured count at a typical row's height, so
        // revealing one far down lands on it rather than short of it.
        let hint = px(match self.tab {
            Tab::Answered => ROW_HEIGHT_HINT,
            Tab::Waiting | Tab::Decisions => SHORT_ROW_HEIGHT_HINT,
        });
        // A tab switch lands on a list already laid out, so its selection can
        // be revealed straight away.
        let switched = self.queue_tab != self.tab;
        if rows != self.queue || switched {
            let top = self.queue_state.logical_scroll_top();
            self.queue_state.reset_with_uniform_height(rows.len(), hint);
            if self.queue_tab == self.tab {
                self.queue_state.scroll_to(top);
            }
            self.queue = rows;
            self.queue_tab = self.tab;
        }
        if selected != self.queue_selected {
            // Not on the first render: the list has no height to reveal in.
            if (self.queue_selected.is_some() || switched)
                && let Some(ix) = selected
                    .as_ref()
                    .and_then(|row| self.queue.iter().position(|r| r == row))
            {
                // The list forgets its hints when it first lays out; give
                // them back so the rows below the fold have a height.
                let _ = self.queue_state.clone().with_uniform_item_height(hint);
                self.queue_state.scroll_to_reveal_item(ix);
            }
            self.queue_selected = selected;
        }
    }

    /// The queue's entries, for tests: what the list would draw, in order.
    #[cfg(test)]
    pub(super) fn queue(&self) -> &[QueueRow] {
        &self.queue
    }

    /// Waiting, Answered and Decisions as one segmented control; what is
    /// waiting counts in the hot style.
    fn tab_control(&self, cx: &mut Context<Self>) -> AnyElement {
        let compact = self
            .page_bounds
            .get()
            .is_some_and(|b| compact_tabs(f32::from(b.size.width)));
        let segment = |tab: Tab, id: &'static str, label: &'static str, count: Option<Div>| {
            let on = self.tab == tab;
            glass::segment(id, label, on)
                // A narrow queue tightens the segments to fit all three.
                .when(compact, |d| d.px(px(7.)))
                .debug_selector(move || id.into())
                .role(Role::Tab)
                .aria_selected(on)
                .children(count)
                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
        };
        let waiting = self.tasks.len();
        glass::segmented()
            .id("my-tasks-tabs")
            .debug_selector(|| "my-tasks-tabs".into())
            .role(Role::TabList)
            .aria_label("Task view")
            .child(segment(
                Tab::Waiting,
                "my-tasks-tab-waiting",
                "Waiting",
                Some(
                    glass::count(waiting, waiting > 0)
                        .debug_selector(move || format!("my-tasks-count-waiting-{waiting}")),
                ),
            ))
            .child(segment(
                Tab::Answered,
                "my-tasks-tab-answered",
                "Answered",
                (!compact).then(|| {
                    let answered = self.past.len();
                    glass::count(answered, false)
                        .debug_selector(move || format!("my-tasks-count-answered-{answered}"))
                }),
            ))
            .child(segment(
                Tab::Decisions,
                "my-tasks-tab-decisions",
                "Decisions",
                (!compact).then(|| glass::count(self.decisions.len(), false)),
            ))
            .into_any_element()
    }

    /// The list's empty text for the tab shown: a first-run line when the
    /// tab has nothing at all, another when search or filters hide it all.
    pub(super) fn list_empty_text(&self) -> &'static str {
        match self.tab {
            Tab::Waiting if self.tasks.is_empty() => "Nothing is waiting on you.",
            Tab::Waiting => "No tasks match the search or filters.",
            Tab::Answered if self.past.is_empty() => "Nothing answered yet.",
            Tab::Answered => "No answers match the search or filters.",
            Tab::Decisions if self.decisions.is_empty() => "No decisions yet.",
            Tab::Decisions => "No decisions match the search or filters.",
        }
    }

    pub(super) fn list_column(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.filter.is_active();
        let tools = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                glass::field()
                    .debug_selector(|| "my-tasks-search".into())
                    .flex_1()
                    .min_w_0()
                    .child(icon("search", 14.).text_color(content(0.45)))
                    .child(div().flex_1().min_w_0().child(self.search.clone())),
            )
            .child(
                icon_button("my-tasks-filter", "Filter tasks", "filter")
                    .debug_selector(|| "my-tasks-filter".into())
                    .relative()
                    .size(px(32.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(glass::edge())
                    .bg(glass::fill())
                    .child(self.filter_anchor.probe())
                    .when(self.filters_open || active, |d| {
                        d.bg(glass::selected_fill())
                    })
                    .when(active, |d| {
                        d.child(
                            div()
                                .debug_selector(|| "my-tasks-filter-on".into())
                                .absolute()
                                .top(px(4.))
                                .right(px(4.))
                                .size(px(6.))
                                .rounded_full()
                                .bg(Tone::Waiting.ink()),
                        )
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filters_open = !this.filters_open;
                        cx.notify();
                    })),
            );
        self.sync_queue(cx);
        let empty = self.queue.is_empty().then(|| self.list_empty_text());
        div()
            .debug_selector(|| "my-tasks-queue".into())
            .w(gpui::relative(LIST_SHARE))
            .min_w(px(LIST_MIN_WIDTH))
            .max_w(px(LIST_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(glass::hairline())
            .bg(if is_light() {
                content(0.025)
            } else {
                black(0.12)
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_shrink_0()
                    .pt(px(22.))
                    .px(px(18.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Tasks"),
                    )
                    .child(div().flex().child(self.tab_control(cx)))
                    .child(tools),
            )
            .child(
                div()
                    .id("my-tasks-list")
                    .role(Role::ListBox)
                    .aria_label(match self.tab {
                        Tab::Waiting => "Waiting on you",
                        Tab::Answered => "Answered",
                        Tab::Decisions => "Decisions",
                    })
                    .min_h_0()
                    .flex_1()
                    .px(px(10.))
                    .pb(px(6.))
                    .flex()
                    .flex_col()
                    .when_some(empty, |d, text| {
                        // Only Answered rows carry the status pills.
                        d.child(ghost_rows(text, self.tab == Tab::Answered))
                    })
                    .when(empty.is_none(), |d| {
                        d.child(
                            list(
                                self.queue_state.clone(),
                                cx.processor(|this, ix: usize, _, cx| this.queue_row(ix, cx)),
                            )
                            .flex_1()
                            .min_h_0(),
                        )
                    }),
            )
            // J and K move through what waits; the other tabs have no keys.
            .when(self.tab == Tab::Waiting, |d| {
                d.child(
                    div()
                        .debug_selector(|| "my-tasks-footer".into())
                        .flex_shrink_0()
                        .px(px(18.))
                        .py(px(10.))
                        .border_t_1()
                        .border_color(glass::hairline())
                        .text_size(px(11.5))
                        .text_color(faint())
                        .child(LIST_FOOTER),
                )
            })
            .into_any_element()
    }
}
