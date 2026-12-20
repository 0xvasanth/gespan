//! The Pipeline tab's steps: a Flow drawn top to bottom as a timeline. One
//! line per step, a parallel step's branches as chips under its name, a
//! conditional branch dashed. With a run shown each step wears its status
//! in that run.
//!
//! Keyboard: Tab or Down walks the cards in reading order, Up or Shift-Tab
//! walks back, Left and Right move within a row, Enter opens the details of
//! the selected card and Escape clears the selection.
use super::timeline;
use super::*;
use crate::glass::Tone;
use gespan_core::flow::graph::{Card, CardStatus, GraphRow, branch_condition};
use gespan_core::flow::{Flow, FlowState};
use gpui::{FocusHandle, Hsla};
use std::time::{Duration, Instant};

/// How long the "changed" mark stays on a step.
const CHANGED_FOR: Duration = Duration::from_secs(10);

#[derive(Clone, Debug)]
pub(crate) enum GraphEvent {
    /// The selected step changed (`None`: cleared).
    Selected(Option<String>),
    /// Enter or a double-click on a step.
    Open(String),
    /// "Answer" on a step waiting for the user: its session.
    Answer(i64),
}

pub(crate) struct PipelineGraph {
    flow: Option<Flow>,
    rows: Vec<GraphRow>,
    cards: HashMap<String, Card>,
    /// The step the run is on now.
    current: Option<String>,
    /// Running steps whose session waits for the user.
    waiting: HashSet<String>,
    /// When each step was marked changed, on the executor's clock.
    changed: HashMap<String, Instant>,
    selected: Option<String>,
    focus: FocusHandle,
}

impl EventEmitter<GraphEvent> for PipelineGraph {}

#[cfg(test)]
#[path = "graph_tests.rs"]
mod graph_tests;

/// What one line of the timeline shows; [`PipelineGraph::draw`] lays it
/// out. A step and a parallel step fill it in their own ways.
struct StepLine {
    key: String,
    title: String,
    tone: Tone,
    /// The short word at the end of the name: how long, waiting, next.
    note: String,
    /// The muted line under the name: what it does, or why it failed.
    brief: Option<String>,
    /// A parallel step's branches.
    chips: Vec<AnyElement>,
    answers: Vec<AnyElement>,
    /// Selected or just changed.
    picked: bool,
}

impl Focusable for PipelineGraph {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The board's ink for faint and muted text, and its title ink.
fn ink(alpha_light: f32, dark: u32) -> Hsla {
    if crate::theme::is_light() {
        content(alpha_light)
    } else {
        rgb(dark).into()
    }
}
pub(super) fn faint_ink() -> Hsla {
    ink(0.55, 0x8a8a8a)
}

impl PipelineGraph {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            flow: None,
            rows: Vec::new(),
            cards: HashMap::new(),
            current: None,
            waiting: HashSet::new(),
            changed: HashMap::new(),
            selected: None,
            // A tracked handle is a Tab stop only when the handle says so.
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// Shows `flow` laid out as `rows`, each step's status in `cards`.
    /// `changed` names steps newly changed by this update; they are marked
    /// for 10 s. The scroll position stays.
    pub fn set(
        &mut self,
        flow: Flow,
        rows: Vec<GraphRow>,
        cards: HashMap<String, Card>,
        current: Option<String>,
        changed: HashSet<String>,
        cx: &mut Context<Self>,
    ) {
        if !changed.is_empty() {
            let now = cx.background_executor().now();
            for id in changed {
                self.changed.insert(id, now);
            }
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(CHANGED_FOR).await;
                let _ = this.update(cx, |this, cx| this.prune_changed(cx));
            })
            .detach();
        }
        self.flow = Some(flow);
        self.rows = rows;
        self.cards = cards;
        self.current = current;
        if self
            .selected
            .as_deref()
            .is_some_and(|id| !self.order().iter().any(|s| s == id))
        {
            self.select(None, cx);
        }
        cx.notify();
    }

    /// Running steps whose session now waits for the user.
    pub fn set_waiting(&mut self, waiting: HashSet<String>, cx: &mut Context<Self>) {
        if self.waiting != waiting {
            self.waiting = waiting;
            cx.notify();
        }
    }

    /// Each row's mark, top to bottom, for the run bar.
    pub(super) fn row_tones(&self) -> Vec<Tone> {
        self.rows
            .iter()
            .map(|row| match row {
                GraphRow::Step(id) => timeline::tone(self.status(id), self.waits(id)),
                GraphRow::Branches { branches, .. } => {
                    let statuses: Vec<_> = branches.iter().map(|b| self.status(b)).collect();
                    let waits = branches.iter().any(|b| self.waits(b));
                    timeline::tone(timeline::row_status(&statuses), waits)
                }
            })
            .collect()
    }

    /// The steps drawn, in reading order.
    pub fn order(&self) -> Vec<String> {
        self.rows
            .iter()
            .flat_map(|row| row.cards().into_iter().map(str::to_owned))
            .collect()
    }

    #[cfg(test)]
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The run's current step.
    #[cfg(test)]
    pub fn current(&self) -> Option<String> {
        self.current.clone()
    }

    /// Steps wearing the "changed" mark now, sorted.
    #[cfg(test)]
    pub fn badges(&self, cx: &App) -> Vec<String> {
        self.marked(cx)
    }

    /// Drops every mark, so a test can see whether an update adds any.
    #[cfg(test)]
    pub fn clear_badges_for_test(&mut self, cx: &mut Context<Self>) {
        self.changed.clear();
        cx.notify();
    }

    fn prune_changed(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let before = self.changed.len();
        self.changed
            .retain(|_, at| now.saturating_duration_since(*at) < CHANGED_FOR);
        if self.changed.len() != before {
            cx.notify();
        }
    }

    fn marked(&self, cx: &App) -> Vec<String> {
        let now = cx.background_executor().now();
        let mut ids: Vec<String> = self
            .changed
            .iter()
            .filter(|(_, at)| now.saturating_duration_since(**at) < CHANGED_FOR)
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        ids
    }

    fn select(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if id != self.selected {
            self.selected = id.clone();
            cx.emit(GraphEvent::Selected(id));
            cx.notify();
        }
    }

    /// Moves the selection; false when there is nowhere to go.
    fn step(&mut self, by: Move, cx: &mut Context<Self>) -> bool {
        let order = self.order();
        let at = self
            .selected
            .as_deref()
            .and_then(|id| order.iter().position(|s| s == id));
        let row_of = |id: &str| self.rows.iter().position(|r| r.cards().contains(&id));
        let next = match (by, at) {
            (Move::Next, None) => order.first().cloned(),
            (Move::Next, Some(i)) => order.get(i + 1).cloned(),
            (Move::Previous, Some(i)) if i > 0 => order.get(i - 1).cloned(),
            (Move::Left | Move::Right, Some(i)) => {
                let id = &order[i];
                let row = row_of(id).map(|r| self.rows[r].cards());
                row.and_then(|cards| {
                    let j = cards.iter().position(|c| c == id)?;
                    let k = if by == Move::Left {
                        j.checked_sub(1)?
                    } else {
                        j + 1
                    };
                    cards.get(k).map(|c| c.to_string())
                })
            }
            _ => None,
        };
        match next {
            Some(id) => {
                self.select(Some(id), cx);
                true
            }
            None => false,
        }
    }

    fn key(&mut self, event: &gpui::KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.platform || keys.modifiers.control || keys.modifiers.alt {
            return;
        }
        let handled = match keys.key.as_str() {
            "tab" if keys.modifiers.shift => self.step(Move::Previous, cx),
            "tab" | "down" => self.step(Move::Next, cx),
            "up" => self.step(Move::Previous, cx),
            "left" => self.step(Move::Left, cx),
            "right" => self.step(Move::Right, cx),
            "enter" => match self.selected.clone() {
                Some(id) => {
                    cx.emit(GraphEvent::Open(id));
                    true
                }
                None => false,
            },
            "escape" if self.selected.is_some() => {
                self.select(None, cx);
                true
            }
            _ => false,
        };
        // Arrow keys at a dead end are still ours; Tab at one moves on.
        if handled || matches!(keys.key.as_str(), "up" | "down" | "left" | "right") {
            cx.stop_propagation();
        }
    }

    /// The accessible name: the selected step as "<title>, <status>".
    fn aria_label(&self) -> String {
        let Some(flow) = &self.flow else {
            return "Pipeline".into();
        };
        match self.selected.as_deref().and_then(|id| flow.state(id)) {
            Some(state) => format!("{}, {}", state.title(), self.spoken(flow, state.id())),
            None => {
                let steps = self.order().len();
                let noun = if steps == 1 { "step" } else { "steps" };
                format!("Pipeline, {steps} {noun}")
            }
        }
    }

    fn status(&self, id: &str) -> CardStatus {
        self.cards.get(id).map_or(CardStatus::Idle, |c| c.status)
    }

    fn waits(&self, id: &str) -> bool {
        self.status(id) == CardStatus::Running && self.waiting.contains(id)
    }

    /// What a screen reader says for step `id`: the note and the line
    /// under its name, from the same helpers the timeline draws with.
    fn spoken(&self, flow: &Flow, id: &str) -> String {
        let status = self.status(id);
        let condition = branch_condition(flow, id);
        let note = timeline::note(status, self.waits(id), &self.took(id), condition.as_deref());
        [Some(note), self.brief_line(flow, id)]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// How long step `id` ran, or has been running.
    fn took(&self, id: &str) -> String {
        let visit = self.cards.get(id).and_then(|c| c.visit.as_ref());
        let now = gespan_core::time::now_ms() as i64;
        let end = visit.and_then(|v| v.finished_at).unwrap_or(now);
        let start = visit.map_or(end, |v| v.started_at);
        crate::shell::running_elapsed((end - start).max(0) as u64)
    }

    /// From the first branch's start to the last one's end.
    fn span(&self, branches: &[String]) -> String {
        let visits: Vec<_> = branches
            .iter()
            .filter_map(|b| self.cards.get(b).and_then(|c| c.visit.as_ref()))
            .collect();
        let now = gespan_core::time::now_ms() as i64;
        let start = visits.iter().map(|v| v.started_at).min().unwrap_or(now);
        let end = visits
            .iter()
            .map(|v| v.finished_at.unwrap_or(now))
            .max()
            .unwrap_or(start);
        crate::shell::running_elapsed((end - start).max(0) as u64)
    }

    /// The line under a step's name: what went wrong, or what it does.
    fn brief_line(&self, flow: &Flow, id: &str) -> Option<String> {
        let text = self.failure(id).unwrap_or_else(|| match flow.state(id) {
            Some(FlowState::Agent(a)) => first_line(&a.brief),
            Some(FlowState::Approval(a)) => first_line(&a.message),
            _ => String::new(),
        });
        (!text.is_empty()).then_some(text)
    }

    /// The first line of a failed step's error.
    fn failure(&self, id: &str) -> Option<String> {
        self.cards
            .get(id)
            .filter(|c| c.status == CardStatus::Failed)
            .and_then(|c| c.visit.as_ref())
            .and_then(|v| v.error.as_deref())
            .map(first_line)
            .filter(|line| !line.is_empty())
    }

    /// Why a parallel step's branches failed: "macOS build: <error>" for
    /// each, on one line.
    fn failed_branches(&self, flow: &Flow, branches: &[String]) -> Option<String> {
        let failed: Vec<String> = branches
            .iter()
            .filter(|b| self.status(b) == CardStatus::Failed)
            .map(|b| {
                let title = flow.state(b).map_or(b.as_str(), FlowState::title);
                match self.failure(b) {
                    Some(why) => format!("{title}: {why}"),
                    None => title.to_owned(),
                }
            })
            .collect();
        (!failed.is_empty()).then(|| failed.join(" · "))
    }

    fn session_of(&self, id: &str) -> Option<i64> {
        self.cards
            .get(id)
            .and_then(|c| c.visit.as_ref())
            .and_then(|v| v.session_id.as_deref())
            .and_then(|s| s.parse::<i64>().ok())
    }

    /// "Answer" on a waiting step; a branch's names which branch it is.
    fn answer(
        &self,
        id: &str,
        branch: Option<&str>,
        session: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selector = format!("pipeline-answer-{id}");
        let label = branch.map_or_else(|| "Answer".to_owned(), |b| format!("Answer · {b}"));
        crate::glass::button(
            SharedString::from(selector.clone()),
            label.clone(),
            crate::glass::Button::Primary,
        )
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label)
        .h(px(24.))
        .text_size(px(11.5))
        .self_start()
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.stop_propagation();
            cx.emit(GraphEvent::Answer(session));
        }))
        .into_any_element()
    }

    /// Selects step `id` on a click; a double-click opens it.
    fn on_pick(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let key = id.to_owned();
        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
            cx.stop_propagation();
            window.focus(&this.focus, cx);
            this.select(Some(key.clone()), cx);
            if event.click_count() >= 2 {
                cx.emit(GraphEvent::Open(key.clone()));
            }
        })
    }

    /// A branch of a parallel step, as a chip under its name.
    fn chip(&self, id: &str, marked: &[String], cx: &mut Context<Self>) -> AnyElement {
        let Some(flow) = &self.flow else {
            return div().into_any_element();
        };
        let tone = timeline::tone(self.status(id), self.waits(id));
        let glyph = timeline::glyph(tone);
        let ink = match tone {
            Tone::Muted => content(0.55),
            Tone::Ok | Tone::Waiting | Tone::Running | Tone::Bad => tone.ink(),
        };
        let title = flow.state(id).map_or(id, FlowState::title);
        let picked = self.selected.as_deref() == Some(id) || marked.iter().any(|m| m == id);
        let condition = branch_condition(flow, id);
        let conditional = condition.is_some();
        let selector = format!("pipeline-step-{id}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .cursor_pointer()
            .h(px(22.))
            .px(px(8.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(11.))
            .text_color(ink)
            .bg(match tone {
                Tone::Muted => content(0.05),
                Tone::Ok | Tone::Waiting | Tone::Running | Tone::Bad => ink.opacity(0.09),
            })
            .border_1()
            .border_color(if picked {
                Tone::Running.ink().opacity(0.85)
            } else {
                gpui::transparent_black()
            })
            .when(conditional && tone == Tone::Muted && !picked, |d| {
                d.border_dashed().border_color(content(0.22))
            })
            // One line however narrow the panel: long words clip.
            .min_w_0()
            .max_w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .when(!glyph.is_empty(), |d| {
                d.child(div().flex_none().child(glyph))
            })
            .child(div().min_w_0().truncate().child(title.to_owned()))
            // When a branch that hasn't run would run.
            .when_some(condition.filter(|_| tone == Tone::Muted), |d, when| {
                d.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(faint_ink())
                        .child(when),
                )
            })
            .on_click(self.on_pick(id, cx))
            .into_any_element()
    }

    /// A step on its own line.
    fn step_line(
        &self,
        flow: &Flow,
        id: &str,
        marked: &[String],
        cx: &mut Context<Self>,
    ) -> StepLine {
        let status = self.status(id);
        let waits = self.waits(id);
        let condition = branch_condition(flow, id);
        StepLine {
            key: id.to_owned(),
            title: flow.state(id).map_or(id, FlowState::title).to_owned(),
            tone: timeline::tone(status, waits),
            note: timeline::note(status, waits, &self.took(id), condition.as_deref()),
            brief: self.brief_line(flow, id),
            chips: Vec::new(),
            answers: self
                .session_of(id)
                .filter(|_| waits)
                .map(|s| self.answer(id, None, s, cx))
                .into_iter()
                .collect(),
            picked: self.selected.as_deref() == Some(id) || marked.iter().any(|m| m == id),
        }
    }

    /// A parallel step: its branches as chips, each waiting one with its
    /// own Answer, and why any failed.
    fn branches_line(
        &self,
        flow: &Flow,
        parallel: &str,
        branches: &[String],
        marked: &[String],
        cx: &mut Context<Self>,
    ) -> StepLine {
        let statuses: Vec<_> = branches.iter().map(|b| self.status(b)).collect();
        let status = timeline::row_status(&statuses);
        let waits = branches.iter().any(|b| self.waits(b));
        StepLine {
            key: parallel.to_owned(),
            title: flow
                .state(parallel)
                .map_or(parallel, FlowState::title)
                .to_owned(),
            tone: timeline::tone(status, waits),
            note: timeline::note(status, waits, &self.span(branches), None),
            brief: self.failed_branches(flow, branches),
            chips: branches.iter().map(|b| self.chip(b, marked, cx)).collect(),
            answers: branches
                .iter()
                .filter(|b| self.waits(b))
                .filter_map(|b| self.session_of(b).map(|s| (b, s)))
                .map(|(b, s)| {
                    let name = flow.state(b).map_or(b.as_str(), FlowState::title);
                    self.answer(b, Some(name), s, cx)
                })
                .collect(),
            // The chips carry the selection, one branch at a time.
            picked: false,
        }
    }

    /// One line of the timeline, drawn from its facts.
    fn draw(&self, line: StepLine, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let StepLine {
            key,
            title,
            tone,
            note,
            brief,
            chips,
            answers,
            picked,
        } = line;
        let selector = format!("pipeline-step-{key}");
        let has_chips = !chips.is_empty();
        div()
            .id(SharedString::from(format!("pipeline-row-{key}")))
            .relative()
            .flex()
            .gap(px(10.))
            .when(!last, |d| d.pb(px(12.)).child(timeline::spine()))
            .child(timeline::dot(tone))
            .child(
                div()
                    .id(SharedString::from(selector.clone()))
                    .when(!has_chips, |d| {
                        d.debug_selector(move || selector.clone())
                            .cursor_pointer()
                            .on_click(self.on_pick(&key, cx))
                    })
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    // Selected or just changed: a blue ring, as the cards had.
                    // Always bordered, so picking doesn't shift the line.
                    .ml(px(-7.))
                    .px(px(6.))
                    .rounded(px(8.))
                    .border_1()
                    .map(|d| {
                        if picked {
                            d.border_color(Tone::Running.ink().opacity(0.85))
                                .bg(Tone::Running.ink().opacity(0.06))
                        } else {
                            d.border_color(gpui::transparent_black())
                        }
                    })
                    .child(timeline::name(title, note, tone))
                    .children(brief.map(timeline::brief))
                    .when(has_chips, |d| {
                        d.child(
                            div()
                                .mt(px(6.))
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(chips),
                        )
                    })
                    .when(!answers.is_empty(), |d| {
                        d.child(div().flex().flex_wrap().gap(px(6.)).children(answers))
                    }),
            )
            .into_any_element()
    }

    /// The timeline, then how often a failed branch is retried.
    fn rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rows = self.rows.clone();
        let marked = self.marked(cx);
        let mut out: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let flow = self.flow.as_ref()?;
                let line = match row {
                    GraphRow::Step(id) => self.step_line(flow, id, &marked, cx),
                    GraphRow::Branches {
                        parallel, branches, ..
                    } => self.branches_line(flow, parallel, branches, &marked, cx),
                };
                Some(self.draw(line, i + 1 == rows.len(), cx))
            })
            .collect();
        let retries = rows
            .iter()
            .filter_map(|row| match row {
                GraphRow::Branches { retries, .. } => Some(*retries),
                GraphRow::Step(_) => None,
            })
            .max()
            .unwrap_or(0);
        if retries > 0 {
            out.push(
                div()
                    .debug_selector(|| "pipeline-retries".into())
                    .mt(px(4.))
                    .text_size(px(11.5))
                    .line_height(px(17.))
                    .text_color(faint_ink())
                    .child(format!(
                        "A failed branch is fixed and retried, up to {retries}×."
                    ))
                    .into_any_element(),
            );
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Move {
    Next,
    Previous,
    Left,
    Right,
}

fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .to_owned()
}

impl Render for PipelineGraph {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows(cx);
        div()
            .id("pilot-roadmap-graph")
            .debug_selector(|| "pilot-roadmap-graph".into())
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label(SharedString::from(self.aria_label()))
            .on_key_down(cx.listener(Self::key))
            // Tab walks the steps before moving on.
            .on_action(cx.listener(|this, _: &crate::shell::FocusNext, _, cx| {
                if !this.step(Move::Next, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::shell::FocusPrevious, _, cx| {
                if !this.step(Move::Previous, cx) {
                    cx.propagate();
                }
            }))
            .px(px(4.))
            .flex()
            .flex_col()
            .children(rows)
    }
}
