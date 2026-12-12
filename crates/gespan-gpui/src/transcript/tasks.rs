//! Native task snapshots and delegated runs, driven only by structured metadata.
use super::{
    TranscriptView,
    live_phase::{LiveScroll, live_phase},
};
use crate::theme::*;
use crate::{
    markdown, markdown_model,
    reveal::{Disclosure, Motion},
};
use gespan_core::tool::{
    ToolCall, ToolState,
    handback::{Handback, parse_handback},
    tasks::{AgentRun, AgentStep, Panel, TaskList, TaskStatus},
};
use gpui::{
    AnyElement, Context, Pixels, Role, SharedString, Transformation, div, percentage, prelude::*,
    px, rgb,
};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

pub(super) fn render(
    view: &mut TranscriptView,
    call: &ToolCall,
    start: usize,
    width: Option<Pixels>,
    cx: &mut Context<TranscriptView>,
) -> Option<AnyElement> {
    Some(match call.panel()? {
        Panel::Tasks(list) => task_list(&list, start),
        Panel::Agent(run) => agent(view, call, &run, start, width, cx),
    })
}
fn task_list(list: &TaskList, start: usize) -> AnyElement {
    div()
        .id(("task-progress", start))
        .role(Role::Group)
        .aria_label(format!("Task progress: {}", list.progress()))
        .w_full()
        .min_w_0()
        .my_1()
        .rounded(px(10.))
        .border_1()
        .border_color(content(0.1))
        .bg(content(0.035))
        .child(
            div()
                .px_2p5()
                .py_2()
                .border_b_1()
                .border_color(content(0.1))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon("list-bullet", 16.).text_color(content(0.45)))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(content(0.85))
                                .child("Tasks"),
                        )
                        .child(
                            div()
                                .rounded_full()
                                .px_2()
                                .py_0p5()
                                .bg(content(0.07))
                                .text_size(px(10.))
                                .text_color(content(0.5))
                                .child(list.progress()),
                        ),
                )
                .when(!list.explanation.is_empty(), |d| {
                    d.child(
                        div()
                            .mt_1()
                            .text_size(px(12.))
                            .text_color(content(0.5))
                            .child(list.explanation.clone()),
                    )
                }),
        )
        .child(
            div()
                .id(("task-items", start))
                .max_h(px(320.))
                .overflow_y_scroll()
                .py_1()
                .when(list.items.is_empty(), |d| {
                    d.child(
                        div()
                            .px_2p5()
                            .py_1()
                            .text_size(px(12.))
                            .text_color(content(0.5))
                            .child("No tasks"),
                    )
                })
                .children(
                    list.items
                        .iter()
                        .take(100)
                        .enumerate()
                        .map(|(index, task)| {
                            let (glyph, color) = match task.status {
                                TaskStatus::Completed => ("check", rgb(0x6ee7b7).into()),
                                TaskStatus::InProgress => ("circle-dashed", rgb(0x7dd3fc).into()),
                                TaskStatus::Cancelled => ("minus", content(0.35)),
                                TaskStatus::Pending => ("context-ring", content(0.35)),
                            };
                            div()
                                .id(("task-item", index))
                                .role(Role::Label)
                                .aria_label(format!("{}: {}", task.status.label(), task.text))
                                .flex()
                                .items_start()
                                .gap_2p5()
                                .px_2p5()
                                .py_1p5()
                                .child(
                                    icon(glyph, 14.)
                                        .mt(px(2.))
                                        .text_color(color)
                                        .flex_shrink_0(),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .text_size(px(13.))
                                        .line_height(px(18.))
                                        .text_color(content(match task.status {
                                            TaskStatus::Completed | TaskStatus::Cancelled => 0.4,
                                            TaskStatus::InProgress => 0.85,
                                            _ => 0.6,
                                        }))
                                        .when(
                                            matches!(
                                                task.status,
                                                TaskStatus::Completed | TaskStatus::Cancelled
                                            ),
                                            |d| d.line_through(),
                                        )
                                        .child(task.text.clone()),
                                )
                        }),
                )
                .when(list.items.len() > 100, |d| {
                    d.child(
                        div()
                            .px_2p5()
                            .py_1()
                            .text_size(px(11.))
                            .text_color(content(0.45))
                            .child(format!("Showing 100 of {} tasks", list.items.len())),
                    )
                }),
        )
        .into_any_element()
}

/// Disclosure overrides belong to the run/step identity, independently of the
/// surrounding work fold. Updating a streamed run never resets the reader's choice.
#[derive(Default)]
pub(super) struct AgentPanels {
    parts: HashMap<String, PanelPart>,
    scrolls: HashMap<String, LiveScroll>,
    groups: HashMap<String, StepGroup>,
    arrivals: HashMap<String, StepArrival>,
    returned_at: Option<Instant>,
}
struct StepGroup {
    seen: HashSet<String>,
    next: Instant,
}
struct StepArrival {
    motion: Motion,
    source: usize,
}
#[derive(Default)]
struct PanelPart {
    open: Option<bool>,
    motion: Option<Motion>,
    source: usize,
}
impl AgentPanels {
    pub(super) fn animating(&self) -> bool {
        !self.arrivals.is_empty() || self.parts.values().any(|part| part.motion.is_some())
    }
    pub(super) fn animate(&mut self) -> Vec<usize> {
        let now = Instant::now();
        let mut changed = Vec::new();
        for part in self.parts.values_mut() {
            if let Some(motion) = &part.motion {
                changed.push(part.source);
                if motion.finished(now) {
                    part.motion = None;
                }
            }
        }
        self.arrivals.retain(|_, arrival| {
            changed.push(arrival.source);
            !arrival.motion.finished(now)
        });
        changed.sort_unstable();
        changed.dedup();
        changed
    }
    pub(super) fn settle(&mut self) {
        self.arrivals.clear();
        for part in self.parts.values_mut() {
            part.motion = None;
        }
        self.returned_at = Some(Instant::now());
        for scroll in self.scrolls.values_mut() {
            scroll.enable(false);
        }
    }
    fn observe_steps(&mut self, key: &str, steps: &[&AgentStep], source: usize, animate: bool) {
        let now = Instant::now();
        let returning = self
            .returned_at
            .is_some_and(|returned| now.duration_since(returned) < Duration::from_millis(400));
        let mounted = self.groups.contains_key(key);
        let group = self
            .groups
            .entry(key.to_owned())
            .or_insert_with(|| StepGroup {
                seen: HashSet::new(),
                next: now,
            });
        for step in steps {
            if !group.seen.insert(step.id.clone()) {
                continue;
            }
            if !mounted || !animate || returning {
                continue;
            }
            let queued = group.next.max(now);
            let wait = queued.duration_since(now).as_secs_f32();
            let pace = (0.48 * ((2. - wait) / (2. - 0.96)).min(1.)).max(0.16);
            let mut motion = Motion::new(true, true, now);
            motion.start = queued;
            motion.duration = Duration::from_secs_f32(pace);
            group.next = queued + motion.duration;
            self.arrivals
                .insert(format!("{key}:{}", step.id), StepArrival { motion, source });
        }
    }
    pub(super) fn part_open(&self, key: &str, default: bool) -> bool {
        self.parts
            .get(key)
            .and_then(|part| part.open)
            .unwrap_or(default)
    }
    fn open(&self, key: &str, default: bool) -> bool {
        self.part_open(key, default)
    }
    fn override_open(&self, key: &str) -> bool {
        self.parts.get(key).and_then(|part| part.open) == Some(true)
    }
    fn visible(&self, key: &str, open: bool) -> bool {
        open || self
            .parts
            .get(key)
            .is_some_and(|part| part.motion.is_some())
    }
    fn progress(&self, key: &str, open: bool) -> (f32, f32, f32) {
        self.parts
            .get(key)
            .and_then(|part| part.motion.as_ref())
            .map_or(if open { (1., 1., 1.) } else { (0., 0., 0.) }, |motion| {
                let now = Instant::now();
                let (height, opacity) = motion.value(now);
                (height, opacity, motion.rotation(now))
            })
    }
}

impl TranscriptView {
    pub(super) fn toggle_agent_part(
        &mut self,
        key: String,
        open: bool,
        start: usize,
        cx: &mut Context<Self>,
    ) {
        let part = self.agent_panels.parts.entry(key).or_default();
        part.open = Some(open);
        part.source = start;
        if self.visible && !cx.reduce_motion() {
            let now = Instant::now();
            part.motion = Some(part.motion.as_ref().map_or_else(
                || Motion::phase(start, open, now),
                |motion| motion.redirect(open, now),
            ));
        } else {
            part.motion = None;
        }
        self.list.pause_following_tail();
        let phase = self
            .rows
            .iter()
            .find(|row| row.key.0 == start && row.in_phase())
            .and_then(|row| row.phase_group());
        for (ix, row) in self.rows.iter().enumerate() {
            if row.key.0 == start
                || matches!(row.body, super::Body::Phase { group, .. } if Some(group) == phase && self.windowed_phase(group))
            {
                self.list.remeasure_items(ix..ix + 1);
            }
        }
        cx.notify();
    }
}

fn panel_width(view: &TranscriptView, start: usize) -> Pixels {
    let inset = view
        .rows
        .iter()
        .find(|row| row.key == (start, 2))
        .map_or(0., |row| {
            (if row.work { 20. } else { 0. }) + if row.in_phase() { 20. } else { 0. }
        });
    px(
        (f32::from(view.viewport.size.width).min(COLUMN) - 2. * crate::theme::COLUMN_PAD - inset)
            .max(1.),
    )
}

fn disclosure(
    view: &TranscriptView,
    key: &str,
    open: bool,
    width: Pixels,
    body: AnyElement,
) -> AnyElement {
    let (height, opacity, _) = view.agent_panels.progress(key, open);
    if height >= 1. {
        return body;
    }
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .opacity(opacity)
        .child(Disclosure::new(body, width, height))
        .into_any_element()
}

#[expect(clippy::too_many_lines, reason = "older than the limit")]
fn agent(
    view: &mut TranscriptView,
    call: &ToolCall,
    run: &AgentRun,
    start: usize,
    available_width: Option<Pixels>,
    cx: &mut Context<TranscriptView>,
) -> AnyElement {
    let name = run_title(run);
    let failed = matches!(call.state, ToolState::Failed | ToolState::Cancelled);
    let active = view.streaming
        && call.state == ToolState::Running
        && view
            .source
            .iter()
            .rposition(gespan_core::transcript::Row::is_prompt)
            .is_none_or(|prompt| start > prompt);
    // The harness frames a sub-agent's hand-back; show the report itself and
    // keep the trailer as a muted metadata line.
    let (report, meta) = split_report(call.agent_report());
    let activity = (call.state == ToolState::Running)
        .then(|| run.activity.as_deref().map(str::trim))
        .flatten()
        .filter(|activity| !activity.is_empty())
        .map(str::to_owned);
    let omitted = call
        .display
        .as_ref()
        .is_some_and(|meta| meta["detailOmitted"] == true);
    let has_detail = !run.steps.is_empty() || report.is_some() || meta.is_some() || omitted;
    let key = format!("agent:{start}:{}", call.id);
    let open = view.agent_panels.open(&key, failed);
    if !open {
        // Work arriving behind the row is history when it opens again.
        for phase in agent_phases(run) {
            let phase_key = format!("agent-phase:{start}:{}:{}", call.id, phase.id);
            view.agent_panels
                .observe_steps(&phase_key, &phase.steps, start, false);
        }
    }
    let rotation = view.agent_panels.progress(&key, open).2;
    let toggle_key = key.clone();
    let status = [
        run.status_line(&call.state),
        call.elapsed_label().unwrap_or_default(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let model = run.model_name(gespan_core::provider::Kind::from_id(&view.provider));
    let header = div()
        .id(SharedString::from(key.clone()))
        .debug_selector(move || format!("subagent-{start}"))
        .role(if has_detail {
            Role::Button
        } else {
            Role::Label
        })
        .aria_label(if has_detail {
            format!("{} {name}'s work", if open { "Hide" } else { "Show" })
        } else {
            format!("Subagent: {name}")
        })
        .when(has_detail, |d| d.aria_expanded(open))
        .tooltip({
            let brief = run.display_brief();
            move |_, cx| cx.new(|_| AgentBrief(brief.clone())).into()
        })
        .group("subagent-row")
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_w_0()
        .mx(px(-6.))
        .px_1p5()
        .py_1()
        .rounded(px(6.))
        .text_size(px(14.))
        .line_height(px(20.))
        .when(has_detail, |d| {
            d.cursor_pointer().hover(|s| s.bg(content(0.08)))
        })
        .when(has_detail && open, |d| d.bg(content(0.08)))
        .child(super::mascot::subagent_mascot(
            &name,
            &call.state,
            active && view.visible,
        ))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap_2()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(if failed {
                            rgb(0xf87171).into()
                        } else {
                            content(0.75)
                        })
                        .group_hover("subagent-row", |s| {
                            s.text_color(if failed {
                                rgb(0xf87171).into()
                            } else {
                                content(1.)
                            })
                        })
                        .child(if active && view.visible && !cx.reduce_motion() {
                            crate::activity::shimmer(
                                name.clone(),
                                view.started_at.elapsed().as_secs_f32(),
                            )
                        } else {
                            div().child(name).into_any_element()
                        }),
                )
                .when(model.is_some() || !status.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .min_w_0()
                            .max_w(gpui::relative(0.55))
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .text_color(content(0.4))
                            .when_some(model, |d, model| {
                                d.child(div().min_w_0().truncate().child(model))
                            })
                            .when(!status.is_empty(), |d| {
                                d.child(div().flex_shrink_0().child(status))
                            }),
                    )
                }),
        )
        .child(if has_detail {
            icon("chevron-right", 14.)
                .flex_shrink_0()
                .text_color(content(0.35))
                .with_transformation(Transformation::rotate(percentage(rotation * 0.25)))
                .into_any_element()
        } else {
            div().size(px(14.)).flex_shrink_0().into_any_element()
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            if has_detail {
                this.toggle_agent_part(toggle_key.clone(), !open, start, cx);
            }
        }));
    let mut panel = div().w_full().min_w_0().flex().flex_col().child(header);
    if let Some(activity) = activity {
        panel = panel.child(
            div()
                .id(("subagent-activity", start))
                .debug_selector(move || format!("subagent-activity-{start}"))
                .pl(px(34.))
                .pr_1p5()
                .truncate()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(content(0.4))
                .child(activity),
        );
    }
    if has_detail && view.agent_panels.visible(&key, open) {
        let width = available_width.unwrap_or_else(|| panel_width(view, start));
        let trail = agent_trail(view, call, run, start, active, width, cx);
        let mut body = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .pb_1()
            .child(trail);
        if let Some(report) = report {
            let report = if failed {
                div()
                    .font_family(crate::fonts::monospace())
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .text_color({
                        let mut color: gpui::Hsla = rgb(0xf87171).into();
                        color.a = 0.8;
                        color
                    })
                    .child(report.clone())
                    .into_any_element()
            } else {
                markdown_text(
                    view,
                    &report,
                    &format!("{}:report", call.id),
                    markdown::Tone::Normal,
                    cx,
                )
            };
            body = body.child(
                div()
                    .relative()
                    .pl(px(20.))
                    .py_1()
                    .child(crate::activity::rail(true))
                    .child(report),
            );
        }
        if let Some(meta) = meta {
            body = body.child(
                div()
                    .id(("subagent-meta", start))
                    .debug_selector(move || format!("subagent-meta-{start}"))
                    .pl(px(20.))
                    .pb_1()
                    .text_size(px(11.))
                    .text_color(content(0.4))
                    .child(meta),
            );
        }
        panel = panel.child(disclosure(view, &key, open, width, body.into_any_element()));
    }
    panel.into_any_element()
}

const RESUMED: &str = "Resumed · ";
const CONTINUED: &str = "Continued · ";

/// The run's title. A continuation block collects a finished agent's later
/// work and also carries `resume_of`, so it is checked first. The core stores
/// the prefix in the name already; strip it so it is never doubled.
pub(super) fn run_title(run: &AgentRun) -> String {
    let name = run.display_name();
    let bare = name
        .strip_prefix(RESUMED)
        .or_else(|| name.strip_prefix(CONTINUED))
        .unwrap_or(&name);
    if run.continuation {
        format!("{CONTINUED}{bare}")
    } else if run.resume_of.is_some() {
        format!("{RESUMED}{bare}")
    } else {
        name
    }
}

/// The report with the harness framing removed, and its metadata line.
fn split_report(raw: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(parsed) = raw.map(parse_handback) else {
        return (None, None);
    };
    let report = parsed.report.trim();
    (
        (!report.is_empty()).then(|| report.to_owned()),
        meta_line(&parsed),
    )
}

/// "5 tool uses · 12,345 tokens · 4.2s", from whatever the trailer carried.
fn meta_line(handback: &Handback) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(uses) = handback.tool_uses {
        parts.push(format!(
            "{uses} tool {}",
            if uses == 1 { "use" } else { "uses" }
        ));
    }
    if let Some(tokens) = handback.subagent_tokens {
        parts.push(format!("{} tokens", thousands(tokens)));
    }
    if let Some(ms) = handback.duration_ms {
        parts.push(seconds(ms));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (ix, ch) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Whole seconds from ten up, one decimal below.
fn seconds(ms: u64) -> String {
    let tenths = (ms + 50) / 100;
    if tenths >= 100 {
        format!("{}s", (ms + 500) / 1000)
    } else {
        format!("{}.{}s", tenths / 10, tenths % 10)
    }
}

/// Direct port of buildActivityPhases: prose titles the work that follows it;
/// private reasoning remains a step, and mixed tool kinds stay in one phase.
struct AgentPhase<'a> {
    id: &'a str,
    headline: Option<&'a AgentStep>,
    steps: Vec<&'a AgentStep>,
    kind: &'static str,
    counts: [usize; 5],
}
fn agent_phases(run: &AgentRun) -> Vec<AgentPhase<'_>> {
    let mut phases: Vec<AgentPhase<'_>> = Vec::new();
    for step in &run.steps {
        if step.kind != "tool" && step.text.trim().is_empty() {
            continue;
        }
        let prose = step.kind != "tool" && step.kind != "reasoning";
        let narrating = phases
            .last()
            .is_some_and(|phase| matches!(phase.kind, "think" | "note"));
        if phases.is_empty() || (prose && !narrating) {
            phases.push(AgentPhase {
                id: &step.id,
                headline: None,
                steps: Vec::new(),
                kind: if prose { "note" } else { "think" },
                counts: [0; 5],
            });
        }
        let current = phases.last_mut().unwrap();
        if prose && current.headline.is_none() {
            current.headline = Some(step);
            current.kind = "note";
            continue;
        }
        current.steps.push(step);
        if step.kind == "tool" {
            let call = step.to_tool_call();
            let kind = match call.summary().0.as_str() {
                "Edit" | "Write" => 0,
                "Run" => 1,
                "Agent" => 2,
                "Read" | "List" | "Search" | "Find" => 3,
                _ => 4,
            };
            current.counts[kind] += 1;
            let dominant = (0..5)
                .max_by_key(|&kind| (current.counts[kind], 5 - kind))
                .unwrap();
            current.kind = ["edit", "run", "agent", "research", "other"][dominant];
        }
    }
    phases
}
fn phase_icon(kind: &str) -> &'static str {
    match kind {
        "edit" => "pencil-line",
        "run" => "terminal",
        "agent" => "bot",
        "research" => "search",
        "other" => "wrench",
        _ => "minus",
    }
}
pub(crate) fn prose_summary(text: &str) -> String {
    markdown_model::parse_full(text)
        .blocks
        .iter()
        .flat_map(|block| markdown::rows(&block.block))
        .map(|row| markdown::row_text(&row))
        .find(|text| !text.trim().is_empty())
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[expect(clippy::too_many_lines, reason = "older than the limit")]
fn agent_trail(
    view: &mut TranscriptView,
    parent: &ToolCall,
    run: &AgentRun,
    start: usize,
    active: bool,
    width: Pixels,
    cx: &mut Context<TranscriptView>,
) -> AnyElement {
    let phases = agent_phases(run);
    let count = phases.len();
    let mut trail = div().w_full().min_w_0().flex().flex_col().gap_1();
    for (index, phase) in phases.into_iter().enumerate() {
        let live = active && index + 1 == count;
        let key = format!("agent-phase:{start}:{}:{}", parent.id, phase.id);
        let open = view.agent_panels.open(&key, live);
        if let Some(scroll) = view.agent_panels.scrolls.get_mut(&key) {
            scroll.enable(live && open && view.visible);
        }
        view.agent_panels.observe_steps(
            &key,
            &phase.steps,
            start,
            live && open && view.visible && !cx.reduce_motion(),
        );
        let calls: Vec<_> = phase
            .steps
            .iter()
            .filter(|step| step.kind == "tool")
            .map(|step| step.to_tool_call())
            .collect();
        let failed_agents = calls
            .iter()
            .filter(|call| {
                matches!(call.state, ToolState::Failed | ToolState::Cancelled)
                    && matches!(call.panel(), Some(Panel::Agent(_)))
            })
            .count();
        let title = if failed_agents > 0 {
            if failed_agents == 1 {
                "Subagent failed".to_owned()
            } else {
                format!("{failed_agents} subagents failed")
            }
        } else {
            phase
                .headline
                .map(|step| prose_summary(&step.text))
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| {
                    if calls.is_empty() {
                        if live { "Thinking" } else { "Thought" }.to_owned()
                    } else {
                        crate::activity::summary(&calls, live).0
                    }
                })
        };
        let glyph = phase_icon(phase.kind);
        if phase.headline.is_none() && phase.steps.len() == 1 {
            let inset = if phase.kind == "think" { 0. } else { 20. };
            let row = agent_step(
                view,
                parent,
                phase.steps[0],
                start,
                true,
                (width - px(inset)).max(px(1.)),
                cx,
            );
            trail = trail.child(
                div()
                    .flex()
                    .items_start()
                    .gap_1p5()
                    .when(phase.kind != "think", |d| {
                        d.child(icon(glyph, 14.).mt(px(7.)).text_color(content(0.45)))
                    })
                    .child(div().flex_1().min_w_0().child(row)),
            );
            continue;
        }
        let has_headline_detail = phase
            .headline
            .is_some_and(|step| step.text.trim().lines().any(|line| line.trim().is_empty()));
        let inert = phase.steps.is_empty() && !has_headline_detail;
        let toggle_key = key.clone();
        let rotation = view.agent_panels.progress(&key, open).2;
        let mut group = div()
            .id(SharedString::from(key.clone()))
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("header")
                    .role(if inert { Role::Label } else { Role::Button })
                    .aria_label(format!(
                        "{} the steps for {title}",
                        if open { "Hide" } else { "Show" }
                    ))
                    .when(!inert, |d| d.aria_expanded(open).cursor_pointer())
                    .group("agent-phase")
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .py_1()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(content(0.5))
                    .child(
                        div()
                            .relative()
                            .size(px(14.))
                            .flex_shrink_0()
                            .when(phase.kind != "think", |d| {
                                d.child(
                                    icon(glyph, 14.).group_hover("agent-phase", |s| s.opacity(0.)),
                                )
                            })
                            .when(!inert, |d| {
                                d.child(
                                    icon("chevron-right", 14.)
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .opacity(0.)
                                        .with_transformation(Transformation::rotate(percentage(
                                            rotation * 0.25,
                                        )))
                                        .group_hover("agent-phase", |s| s.opacity(1.)),
                                )
                            }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(
                        if live && view.visible && !cx.reduce_motion() {
                            crate::activity::shimmer(title, view.started_at.elapsed().as_secs_f32())
                        } else {
                            div().child(title).into_any_element()
                        },
                    ))
                    .hover(|s| s.text_color(content(0.8)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !inert {
                            this.toggle_agent_part(toggle_key.clone(), !open, start, cx);
                        }
                    })),
            );
        if !inert && view.agent_panels.visible(&key, open) {
            let show_headline = has_headline_detail && view.agent_panels.override_open(&key);
            let mut steps = div().w_full().min_w_0().flex().flex_col();
            if show_headline {
                let headline = phase.headline.unwrap();
                let body = markdown_text(
                    view,
                    &headline.text,
                    &format!("{}:{}:headline", parent.id, phase.id),
                    markdown::Tone::Normal,
                    cx,
                );
                steps = steps.child(
                    div()
                        .relative()
                        .pl(px(20.))
                        .py_1()
                        .child(crate::activity::rail(phase.steps.is_empty()))
                        .child(body),
                );
            }
            for (index, step) in phase.steps.iter().enumerate() {
                let row = agent_step(
                    view,
                    parent,
                    step,
                    start,
                    true,
                    (width - px(20.)).max(px(1.)),
                    cx,
                );
                let arrival = view
                    .agent_panels
                    .arrivals
                    .get(&format!("{key}:{}", step.id))
                    .map(|arrival| {
                        let now = Instant::now();
                        if now < arrival.motion.start {
                            (0., 0.)
                        } else {
                            arrival.motion.value(now)
                        }
                    });
                let step_body = div()
                    .relative()
                    .pl(px(20.))
                    .child(crate::activity::rail(index + 1 == phase.steps.len()))
                    .child(
                        div()
                            .opacity(arrival.map_or(1., |(_, opacity)| opacity))
                            .child(row),
                    );
                let step_body = if let Some((height, _)) = arrival {
                    div()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .child(Disclosure::new(step_body, width, height))
                        .into_any_element()
                } else {
                    step_body.into_any_element()
                };
                steps = steps.child(step_body);
            }
            let body = if live || !open {
                live_phase(
                    steps.into_any_element(),
                    view.agent_panels.scrolls.entry(key.clone()).or_default(),
                    view.phase_max_height,
                    live && open && view.visible,
                    cx,
                )
            } else {
                if let Some(scroll) = view.agent_panels.scrolls.get_mut(&key) {
                    scroll.enable(false);
                }
                steps.into_any_element()
            };
            group = group.child(disclosure(view, &key, open, width, body));
        }
        trail = trail.child(group);
    }
    trail.into_any_element()
}

fn agent_step(
    view: &mut TranscriptView,
    parent: &ToolCall,
    step: &AgentStep,
    start: usize,
    bare: bool,
    width: Pixels,
    cx: &mut Context<TranscriptView>,
) -> AnyElement {
    let identity = format!("{}:{}", parent.id, step.id);
    if step.kind == "tool" {
        let mut call = step.to_tool_call();
        call.id = identity.clone();
        return view.tool_in(call, start, Some(&identity), Some(width), None, cx);
    }
    let reasoning = step.kind == "reasoning";
    let key = format!("agent-note:{start}:{identity}");
    let open = view.agent_panels.open(&key, false);
    let toggle_key = key.clone();
    let summary = prose_summary(&step.text);
    let mut row = div()
        .id(SharedString::from(key))
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .id("toggle")
                .role(Role::Button)
                .aria_expanded(open)
                .aria_label(format!(
                    "{} {}: {summary}",
                    if open { "Hide" } else { "Show" },
                    if reasoning { "thinking" } else { "note" }
                ))
                .flex()
                .items_center()
                .gap_1p5()
                .py_1()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(content(if reasoning { 0.5 } else { 0.7 }))
                .cursor_pointer()
                .hover(|s| s.text_color(content(0.8)))
                .when(!bare, |d| d.child(icon("minus", 14.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(if open && reasoning {
                            "Thinking".to_owned()
                        } else {
                            summary
                        }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_agent_part(toggle_key.clone(), !open, start, cx)
                })),
        );
    if open {
        row = row.child(div().min_w_0().pb_2().when(!bare, |d| d.pl(px(20.))).child(
            markdown_text(
                view,
                &step.text,
                &identity,
                if reasoning {
                    markdown::Tone::Reasoning
                } else {
                    markdown::Tone::Normal
                },
                cx,
            ),
        ));
    }
    row.into_any_element()
}

fn markdown_text(
    view: &mut TranscriptView,
    text: &str,
    identity: &str,
    tone: markdown::Tone,
    cx: &mut Context<TranscriptView>,
) -> AnyElement {
    let tree = markdown_model::parse_full(text);
    let mut body = div().w_full().min_w_0().flex().flex_col();
    for (index, mut row) in tree
        .blocks
        .iter()
        .flat_map(|block| markdown::rows(&block.block))
        .enumerate()
    {
        if let Some(base) = &view.file_link_base {
            markdown::resolve_file_links(&mut row, base);
        }
        let rendered = if let markdown::Part::Code { fence, lines } = &row.part {
            view.code(fence.clone(), lines.clone(), fence.key as usize, None, cx)
        } else {
            markdown::in_thread(view.thread, || {
                markdown::body(
                    &row,
                    format!("agent-md:{identity}:{index}").into(),
                    tone,
                    None,
                    Instant::now(),
                )
            })
        };
        body = body.child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .pt(px(if index == 0 { 0. } else { row.gap }))
                .pl(px(row.indent.saturating_sub(1) as f32 * 24.))
                .when(row.quote > 0, |d| {
                    d.ml_1().pl_4().border_l_4().border_color(content(0.2))
                })
                .when(row.indent > 0, |d| {
                    d.child(
                        div()
                            .w(px(24.))
                            .flex_shrink_0()
                            .text_color(content(0.78))
                            .child(row.marker.clone().unwrap_or_default()),
                    )
                })
                .child(rendered),
        );
    }
    body.into_any_element()
}

struct AgentBrief(String);
impl gpui::Render for AgentBrief {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(480.))
            .px_2()
            .py_1p5()
            .rounded(px(6.))
            .bg(rgb(0x292929))
            .border_1()
            .border_color(content(0.12))
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(content(0.85))
            .child(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::{Body, finished_marker};
    use gespan_core::transcript::{Interjection, Row};
    use gpui::{ListOffset, TestAppContext, size};

    const FRAMED: &str = "[Subagent hand-back] The agent below finished. The report follows:\n\n    Found 3 issues.\n\nagentId: a1b2 (use SendMessage with to: 'a1b2')\n<usage>subagent_tokens: 12345\ntool_uses: 5\nduration_ms: 4200</usage>";

    fn row(role: &str, text: &str) -> Row {
        Row {
            role: role.into(),
            text: text.into(),
            first: true,
            sent_at: None,
        }
    }
    fn agent_row(id: &str, run: AgentRun, state: ToolState, output: &str) -> Row {
        let mut call = ToolCall::new(id, "Agent");
        call.panel = Some(Panel::Agent(run));
        call.state = state;
        call.output = output.into();
        row("tool", &serde_json::to_string(&call).unwrap())
    }
    fn named(name: &str) -> AgentRun {
        AgentRun {
            name: Some(name.into()),
            ..AgentRun::default()
        }
    }

    #[test]
    fn titles_follow_the_run_fields_not_the_block_id() {
        assert_eq!(run_title(&named("Review auth")), "Review auth");
        let resumed = AgentRun {
            resume_of: Some("toolu_a".into()),
            ..named("Resumed · Review auth")
        };
        assert_eq!(run_title(&resumed), "Resumed · Review auth");
        // A bare name gets the prefix once.
        let bare = AgentRun {
            resume_of: Some("toolu_a".into()),
            ..named("Review auth")
        };
        assert_eq!(run_title(&bare), "Resumed · Review auth");
        // Continuations also carry resume_of; they must not read as resumed.
        let continued = AgentRun {
            resume_of: Some("toolu_a".into()),
            continuation: true,
            ..named("Continued · Review auth")
        };
        assert_eq!(run_title(&continued), "Continued · Review auth");
        assert_eq!(run_title(&named("Background agent")), "Background agent");
    }

    #[test]
    fn the_report_loses_its_framing_and_the_trailer_becomes_a_metadata_line() {
        let (report, meta) = split_report(Some(FRAMED));
        let report = report.unwrap();
        assert_eq!(report, "Found 3 issues.");
        assert!(!report.contains("Subagent hand-back") && !report.contains("agentId:"));
        assert_eq!(meta.as_deref(), Some("5 tool uses · 12,345 tokens · 4.2s"));
        let (plain, none) = split_report(Some("Just text."));
        assert_eq!((plain.as_deref(), none), (Some("Just text."), None));
        assert_eq!(split_report(None), (None, None));
    }

    #[test]
    fn durations_and_counts_read_naturally() {
        assert_eq!(seconds(4_200), "4.2s");
        assert_eq!(seconds(9_949), "9.9s");
        assert_eq!(seconds(9_960), "10s");
        assert_eq!(seconds(10_000), "10s");
        assert_eq!(seconds(61_400), "61s");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(1_234_567), "1,234,567");
        let one = Handback {
            tool_uses: Some(1),
            ..Handback::default()
        };
        assert_eq!(meta_line(&one).as_deref(), Some("1 tool use"));
        assert_eq!(meta_line(&Handback::default()), None);
    }

    fn open_view(cx: &mut TestAppContext, source: Vec<Row>) -> gpui::WindowHandle<TranscriptView> {
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|_| TranscriptView::new())
            })
            .unwrap()
        });
        cx.simulate_window_resize(window.into(), size(px(900.), px(1400.)));
        window
            .update(cx, |view, _, cx| {
                view.visible = false;
                view.patch(0, source, cx);
            })
            .unwrap();
        window
    }

    #[gpui::test]
    fn a_running_run_shows_its_activity_and_a_settled_one_does_not(cx: &mut TestAppContext) {
        let busy = AgentRun {
            activity: Some("Reading src/auth.rs".into()),
            ..named("Review auth")
        };
        let window = open_view(
            cx,
            vec![
                row("user", "Review"),
                agent_row("run", busy.clone(), ToolState::Running, ""),
            ],
        );
        window
            .update(cx, |view, _, cx| {
                view.streaming = true;
                view.rebuild(0, cx);
            })
            .unwrap();
        cx.refresh().unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("subagent-activity-1").is_some());

        let window = open_view(
            visual,
            vec![
                row("user", "Review"),
                agent_row("run", busy, ToolState::Completed, ""),
            ],
        );
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), visual);
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("subagent-activity-1").is_none());
    }

    #[gpui::test]
    fn an_opened_report_shows_the_metadata_line(cx: &mut TestAppContext) {
        let window = open_view(
            cx,
            vec![
                row("user", "Review"),
                agent_row("run", named("Review auth"), ToolState::Completed, FRAMED),
            ],
        );
        cx.refresh().unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("subagent-meta-1").is_none());
        window
            .update(visual, |view, _, cx| {
                view.toggle_agent_part("agent:1:run".into(), true, 1, cx)
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("subagent-meta-1").is_some());
    }

    // A fence key is a content hash, not a row index; using it as one
    // aborted the app when a report with a code block was opened.
    #[gpui::test]
    fn an_opened_report_with_a_code_block_renders_without_indexing_rows(cx: &mut TestAppContext) {
        let report = "Fixed it:\n\n```rust\nfn main() {}\n```\n\nDone.";
        let window = open_view(
            cx,
            vec![
                row("user", "Fix"),
                agent_row("run", named("Fix build"), ToolState::Completed, report),
            ],
        );
        window
            .update(cx, |view, _, cx| {
                view.toggle_agent_part("agent:1:run".into(), true, 1, cx);
                // An active transcript search must not reach for a row either.
                view.search_match = Some((0, "main".into()));
            })
            .unwrap();
        cx.refresh().unwrap();
    }

    #[gpui::test]
    fn revealing_a_block_unfolds_it_opens_it_and_scrolls_to_it(cx: &mut TestAppContext) {
        let source = vec![
            row("user", "Do it"),
            agent_row("early", named("Early"), ToolState::Completed, "done"),
            row("assistant", "Working."),
            agent_row("target", named("Target"), ToolState::Completed, "done"),
            row("assistant", "All done."),
        ];
        let window = open_view(cx, source);
        cx.refresh().unwrap();
        window
            .update(cx, |view, _, cx| {
                view.list.scroll_to(ListOffset {
                    item_ix: 0,
                    offset_in_item: px(0.),
                });
                assert!(!view.agent_panels.part_open("agent:3:target", false));
                assert!(
                    !view.reveal_tool("missing", cx),
                    "unknown blocks do nothing"
                );
                assert!(view.reveal_tool("target", cx));
                assert!(view.agent_panels.part_open("agent:3:target", false));
                assert!(!view.agent_panels.part_open("agent:1:early", false));
                let ix = view
                    .rows
                    .iter()
                    .position(|r| matches!(&r.body, Body::Tool { call, .. } if call.id == "target"))
                    .expect("the block is built");
                assert_eq!(view.list.logical_scroll_top().item_ix, ix);
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_block_older_than_the_loaded_window_is_paged_in_then_revealed(cx: &mut TestAppContext) {
        use crate::transcript::history::PreparedHistory;
        let mut source: Vec<Row> = (0..35)
            .flat_map(|turn| {
                [
                    row("user", &format!("Question {turn}")),
                    row("assistant", &format!("Answer {turn}")),
                ]
            })
            .collect();
        source.insert(
            3,
            agent_row("old", named("Old"), ToolState::Completed, "done"),
        );
        let view = cx.new(|_| TranscriptView::new());
        view.update(cx, |view, cx| {
            // Only a Pilot pages its history.
            view.pilot_mode("pilot", 0xffffff, "Pilot");
            view.install_prepared_history(PreparedHistory::new(source, true), cx);
            assert!(
                view.history_start > 3,
                "the block starts outside the window"
            );
            assert!(
                view.rows
                    .iter()
                    .all(|r| !matches!(&r.body, Body::Tool { call, .. } if call.id == "old"))
            );
            assert!(view.reveal_tool("old", cx), "the request is accepted");
            assert!(view.history_tool.is_some(), "and remembered while paging");
        });
        cx.run_until_parked();
        view.update(cx, |view, _| {
            assert!(view.history_tool.is_none());
            assert!(view.history_start <= 3);
            assert!(view.agent_panels.part_open("agent:3:old", false));
            let top = view.list.logical_scroll_top().item_ix;
            assert!(
                view.rows[top].key.0 >= 3 && view.rows[top].key.0 < view.history_start + 6,
                "scrolled to the paged-in rows, not left at the tail"
            );
        });
    }

    #[gpui::test]
    fn the_wake_marker_is_muted_text_with_the_summary_and_other_notes_keep_their_style(
        cx: &mut TestAppContext,
    ) {
        let note = |kind: &str, text: &str| {
            row(
                "interjection",
                &serde_json::to_string(&Interjection {
                    text: text.into(),
                    custom_type: kind.into(),
                    severity: None,
                })
                .unwrap(),
            )
        };
        let window = open_view(
            cx,
            vec![
                row("user", "Start"),
                row("assistant", "Started."),
                note("task-notification", "Review finished"),
                row("assistant", "The review found nothing."),
                note("advisor", "Check the tests"),
            ],
        );
        cx.refresh().unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("background-finished-2").is_some());
        assert!(
            visual.debug_bounds("background-finished-4").is_none(),
            "an advisor note is not a wake marker"
        );
        let wake = |text: &str| Interjection {
            text: text.into(),
            custom_type: "task-notification".into(),
            severity: None,
        };
        assert_eq!(
            finished_marker(&wake("Review finished")).as_deref(),
            Some("Background agent finished · Review finished")
        );
        assert_eq!(
            finished_marker(&wake("  ")).as_deref(),
            Some("Background agent finished")
        );
        let other = Interjection {
            custom_type: "advisor".into(),
            ..wake("x")
        };
        assert_eq!(finished_marker(&other), None);
    }

    // Builds saved by earlier versions stored Claude's keep-alive heartbeats as
    // never-ending steps. They are hidden when shown, never edited in the store.
    fn step(id: &str, text: &str, state: ToolState) -> AgentStep {
        AgentStep {
            id: id.into(),
            kind: "tool".into(),
            text: text.into(),
            state: Some(state),
            tool_kind: Some(text.into()),
            ..AgentStep::default()
        }
    }
    fn legacy_block(id: &str, steps: Vec<AgentStep>) -> Row {
        agent_row(
            id,
            AgentRun {
                name: Some("Background agent".into()),
                steps,
                ..AgentRun::default()
            },
            ToolState::Completed,
            "",
        )
    }
    fn bash(id: &str, command: &str) -> Row {
        let mut call = ToolCall::new(id, "Bash");
        call.input = serde_json::json!({ "command": command }).to_string();
        call.state = ToolState::Completed;
        row("tool", &serde_json::to_string(&call).unwrap())
    }
    /// Open work fold, then every tool call and phase title the view builds.
    fn shown(cx: &mut TestAppContext, rows: Vec<Row>) -> (Vec<ToolCall>, Vec<String>) {
        let window = open_view(cx, rows);
        window
            .update(cx, |view, _, cx| {
                view.work_folds.insert(1, true);
                view.phases.insert(2, true);
                view.rebuild(0, cx);
                let calls = view
                    .rows
                    .iter()
                    .filter_map(|row| match &row.body {
                        Body::Tool { call, .. } => Some((**call).clone()),
                        _ => None,
                    })
                    .collect();
                let titles = view
                    .rows
                    .iter()
                    .filter_map(|row| match &row.body {
                        Body::Phase { title, .. } => Some(title.clone()),
                        _ => None,
                    })
                    .collect();
                (calls, titles)
            })
            .unwrap()
    }
    fn real_ids(call: &ToolCall) -> Vec<String> {
        match call.panel() {
            Some(Panel::Agent(run)) => run.steps.iter().map(|s| s.id.clone()).collect(),
            _ => Vec::new(),
        }
    }

    #[gpui::test]
    fn legacy_heartbeat_steps_leave_a_saved_run_and_its_step_count(cx: &mut TestAppContext) {
        let run = legacy_block(
            "toolu_agent",
            vec![
                step("toolu_a", "Bash", ToolState::Completed),
                step("toolu_agent-heartbeat-0", "Agent", ToolState::Running),
                step("toolu_b", "Read", ToolState::Completed),
                step("toolu_agent-heartbeat-1", "Agent", ToolState::Running),
            ],
        );
        let (calls, _) = shown(
            cx,
            vec![
                row("user", "Go"),
                row("assistant", "Delegating."),
                run,
                row("assistant", "Done"),
            ],
        );
        let call = calls
            .iter()
            .find(|c| c.id == "toolu_agent")
            .expect("the run still shows");
        assert_eq!(real_ids(call), ["toolu_a", "toolu_b"]);
        let Some(Panel::Agent(run)) = call.panel() else {
            panic!("agent run")
        };
        assert_eq!(run.status_line(&ToolState::Completed), "2 steps");
        assert_eq!(run.tool_step_count(), 2);
    }

    #[gpui::test]
    fn a_saved_background_block_of_only_heartbeats_is_not_shown(cx: &mut TestAppContext) {
        let ghost = legacy_block(
            "background:toolu_bash:1-1",
            vec![
                step("toolu_bash-heartbeat-0", "Bash", ToolState::Running),
                step("toolu_bash-heartbeat-1", "Bash", ToolState::Running),
            ],
        );
        let (calls, titles) = shown(
            cx,
            vec![
                row("user", "Go"),
                row("assistant", "Running it."),
                bash("toolu_bash", "sleep 70"),
                ghost,
                row("assistant", "Done"),
            ],
        );
        assert_eq!(
            calls.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["toolu_bash"]
        );
        assert!(
            titles.iter().all(|t| !t.to_lowercase().contains("agent")),
            "{titles:?}"
        );
    }

    #[gpui::test]
    fn a_mixed_background_block_keeps_only_its_real_steps(cx: &mut TestAppContext) {
        let mixed = legacy_block(
            "background:toolu_x:1-1",
            vec![
                step("toolu_real", "Bash", ToolState::Completed),
                step("toolu_x-heartbeat-0", "Bash", ToolState::Running),
            ],
        );
        let (calls, _) = shown(
            cx,
            vec![
                row("user", "Go"),
                row("assistant", "Working."),
                mixed,
                row("assistant", "Done"),
            ],
        );
        let call = calls
            .iter()
            .find(|c| c.id == "background:toolu_x:1-1")
            .expect("a block with a real step stays");
        assert_eq!(real_ids(call), ["toolu_real"]);
    }

    #[gpui::test]
    fn ran_n_commands_counts_only_real_commands(cx: &mut TestAppContext) {
        let ghost = legacy_block(
            "background:toolu_b:1-1",
            vec![step("toolu_b-heartbeat-0", "Bash", ToolState::Running)],
        );
        let (_, with_ghost) = shown(
            cx,
            vec![
                row("user", "Go"),
                row("assistant", "Checking."),
                bash("run1", "pwd"),
                ghost,
                bash("run2", "cargo test"),
                row("assistant", "Done"),
            ],
        );
        let (_, clean) = shown(
            cx,
            vec![
                row("user", "Go"),
                row("assistant", "Checking."),
                bash("run1", "pwd"),
                bash("run2", "cargo test"),
                row("assistant", "Done"),
            ],
        );
        assert_eq!(clean, ["Ran 2 commands"]);
        assert_eq!(with_ghost, clean);
    }

    #[gpui::test]
    fn legacy_hiding_leaves_the_saved_rows_untouched(cx: &mut TestAppContext) {
        let ghost = legacy_block(
            "background:toolu_b:1-1",
            vec![step("toolu_b-heartbeat-0", "Bash", ToolState::Running)],
        );
        let saved = ghost.text.clone();
        let window = open_view(
            cx,
            vec![
                row("user", "Go"),
                row("assistant", "Running it."),
                ghost,
                row("assistant", "Done"),
            ],
        );
        window
            .update(cx, |view, _, cx| {
                view.work_folds.insert(1, true);
                view.phases.insert(2, true);
                view.rebuild(0, cx);
                assert_eq!(view.source[2].text, saved);
            })
            .unwrap();
    }

    #[test]
    fn a_running_call_with_live_elapsed_reads_as_minutes_and_seconds() {
        let mut call = ToolCall::new("toolu_1", "Bash");
        assert_eq!(call.elapsed_label(), None);
        call.live_elapsed_secs = Some(150);
        assert_eq!(call.elapsed_label().as_deref(), Some("running · 2m 30s"));
        call.live_elapsed_secs = Some(45);
        assert_eq!(call.elapsed_label().as_deref(), Some("running · 45s"));
        // Once the call settles, the leftover value is not shown.
        call.state = ToolState::Completed;
        assert_eq!(call.elapsed_label(), None);
    }

    #[gpui::test]
    fn stopping_a_turn_forgets_live_elapsed_of_its_running_calls(cx: &mut TestAppContext) {
        let call = |id: &str, state: ToolState| {
            let mut call = ToolCall::new(id, "Bash");
            call.state = state;
            serde_json::to_string(&call).unwrap()
        };
        let window = open_view(
            cx,
            vec![
                row("tool", &call("toolu_stop_old", ToolState::Running)),
                row("user", "Go"),
                row("tool", &call("toolu_stop_running", ToolState::Running)),
                row("tool", &call("toolu_stop_done", ToolState::Completed)),
            ],
        );
        for id in ["toolu_stop_old", "toolu_stop_running", "toolu_stop_done"] {
            gespan_core::tool::live::set_elapsed(id, 60);
        }
        window
            .update(cx, |view, _, cx| view.stop_streaming(cx))
            .unwrap();
        assert_eq!(gespan_core::tool::live::elapsed("toolu_stop_running"), None);
        // Only the current turn's running calls are settled here.
        assert_eq!(gespan_core::tool::live::elapsed("toolu_stop_old"), Some(60));
        assert_eq!(
            gespan_core::tool::live::elapsed("toolu_stop_done"),
            Some(60)
        );
        for id in ["toolu_stop_old", "toolu_stop_done"] {
            gespan_core::tool::live::remove(id);
        }
    }

    #[gpui::test]
    fn a_running_bash_row_with_live_elapsed_shows_2m_30s(cx: &mut TestAppContext) {
        let window = open_view(cx, vec![row("user", "Go")]);
        window
            .update(cx, |view, _, cx| {
                let mut call = ToolCall::new("toolu_long", "Bash");
                call.input = serde_json::json!({ "command": "sleep 170" }).to_string();
                view.patch(
                    1,
                    vec![row("tool", &serde_json::to_string(&call).unwrap())],
                    cx,
                );
                // The runtime records it as heartbeats arrive; rows hold saved JSON.
                gespan_core::tool::live::set_elapsed("toolu_long", 150);
                view.rebuild(0, cx);
                let shown = view
                    .rows
                    .iter()
                    .find_map(|row| match &row.body {
                        Body::Tool { call, .. } => Some(call.elapsed_label()),
                        _ => None,
                    })
                    .expect("tool row");
                assert_eq!(shown.as_deref(), Some("running · 2m 30s"));
            })
            .unwrap();
        cx.refresh().unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("tool-elapsed-1").is_some());
        // The map is global; leave nothing behind for other tests.
        gespan_core::tool::live::remove("toolu_long");
    }
}
