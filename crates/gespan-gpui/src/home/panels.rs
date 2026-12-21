//! Home's header, tiles, Needs you and Today panels, and the small shapes
//! they share.
use super::*;

/// The headline tiles, in the order they sit (two by two beside the lists).
/// The next tile is a variant here plus its arms in the matches below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TileKind {
    NeedsYou,
    Working,
    Runs,
    PullRequests,
}

impl TileKind {
    pub(crate) const ALL: [TileKind; 4] = [
        TileKind::NeedsYou,
        TileKind::Working,
        TileKind::Runs,
        TileKind::PullRequests,
    ];

    /// The page a click opens and the tile's element id.
    pub(super) fn facts(self) -> (Page, &'static str) {
        match self {
            Self::NeedsYou => (Page::MyTasks, "home-tile-needs-you"),
            Self::Working => (Page::Agents, "home-tile-working"),
            Self::Runs => (Page::Runs, "home-tile-runs"),
            Self::PullRequests => (Page::Inbox, "home-tile-inbox"),
        }
    }
}

/// What one headline tile shows.
pub(crate) struct Tile {
    kind: TileKind,
    label: &'static str,
    value: String,
    ink: Hsla,
    line: String,
}

/// The 12px panel heading with an optional note and a link on the right.
pub(super) fn panel_head(title: &'static str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .pt(px(14.))
        .pb(px(10.))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(content(1.))
                .child(title),
        )
}

pub(super) fn note(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(content(0.55))
        .child(text.into())
}

pub(super) fn row() -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(11.))
        .px(px(16.))
        .py(px(9.))
        .border_t_1()
        .border_color(glass::hairline())
}

/// A tile's big number, in the mock's 30px display weight.
pub(super) fn big(value: String, ink: Hsla) -> gpui::Div {
    div()
        .text_size(px(30.))
        .line_height(px(36.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(value)
}

pub(super) fn small_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    kind: Button,
) -> gpui::Stateful<gpui::Div> {
    glass::button(id, label, kind)
        .h(px(28.))
        .px(px(12.))
        .text_size(px(12.))
}

/// The wait yellow a tile's number takes while something waits.
pub(super) fn wait_number() -> Hsla {
    gpui::rgb(if is_light() { 0xa86b00 } else { 0xf5dc84 }).into()
}

pub(super) fn running_number() -> Hsla {
    if is_light() {
        accent_color()
    } else {
        gpui::rgb(0x8cc3ff).into()
    }
}

/// A provider's swatch: its brand fill, else plain ink. A near-black brand
/// tile (Cursor, Grok, OpenCode…) takes ink too, or it would vanish on the
/// dark bar track.
pub(crate) fn provider_color(provider: &str) -> Hsla {
    provider_tile(provider)
        .map(|(top, _)| top)
        .filter(|top| top.l > 0.3)
        .unwrap_or_else(|| content(0.9))
}

impl Home {
    pub(super) fn header(&self, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let hour = Local
            .timestamp_millis_opt(now)
            .single()
            .map_or(12, |time| time.hour());
        div()
            .flex()
            .items_end()
            .gap(px(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        glass::eyebrow(date_line(now))
                            .line_height(px(14.))
                            .mb(px(6.)),
                    )
                    .child(
                        div()
                            .debug_selector(|| "home-greeting".into())
                            .text_size(px(26.))
                            .line_height(px(30.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(content(1.))
                            .child(greeting(hour)),
                    )
                    .child(
                        div()
                            .debug_selector(|| "home-summary".into())
                            .mt(px(4.))
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(content(0.62))
                            .child(self.summary(now)),
                    ),
            )
            .child(
                glass::segmented()
                    .id("home-range")
                    .role(Role::TabList)
                    .aria_label("Time range")
                    .children(Range::ALL.map(|range| {
                        let selected = self.range == range;
                        glass::segment(
                            SharedString::from(format!("home-range-{}", range.id())),
                            range.label(),
                            selected,
                        )
                        .debug_selector(move || format!("home-range-{}", range.id()))
                        .role(Role::Tab)
                        .aria_selected(selected)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_range(range, cx)))
                    })),
            )
            .into_any_element()
    }

    pub(super) fn tile(&self, tile: Tile, cx: &mut Context<Self>) -> AnyElement {
        let Tile {
            kind,
            label,
            value,
            ink,
            line,
        } = tile;
        let (page, id) = kind.facts();
        glass::card()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Button)
            .aria_label(label)
            .cursor_pointer()
            .flex_1()
            .min_w_0()
            .px(px(16.))
            .py(px(14.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .hover(|s| s.bg(glass::fill_strong()))
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(content(0.62))
                    .child(label),
            )
            .child(big(value, ink))
            .child(note(line).truncate())
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Open(page))))
            .into_any_element()
    }

    /// What `kind` shows now.
    pub(crate) fn tile_facts(&self, kind: TileKind, now: i64) -> Tile {
        let data = &self.data;
        match kind {
            TileKind::NeedsYou => {
                let waiting = data.waiting.len();
                Tile {
                    kind,
                    label: "Needs you",
                    value: waiting.to_string(),
                    ink: if waiting == 0 {
                        content(1.)
                    } else {
                        wait_number()
                    },
                    line: kinds_line(&data.waiting),
                }
            }
            TileKind::Working => {
                let working = data.working.len();
                Tile {
                    kind,
                    label: "Working now",
                    value: working.to_string(),
                    ink: if working > 0 {
                        running_number()
                    } else {
                        content(1.)
                    },
                    line: super::by_project::projects_line(data),
                }
            }
            TileKind::Runs => {
                let runs = self.run_counts(now);
                Tile {
                    kind,
                    label: self.range.runs_label(),
                    value: runs.total.to_string(),
                    ink: content(1.),
                    line: format!("{} passed · {} failed", runs.succeeded, runs.failed),
                }
            }
            TileKind::PullRequests => {
                let inbox = data.inbox.as_ref();
                Tile {
                    kind,
                    label: "Pull requests",
                    value: inbox.map_or_else(|| "—".into(), |inbox| inbox.total.to_string()),
                    ink: content(1.),
                    line: inbox_line(inbox),
                }
            }
        }
    }

    pub(super) fn tiles(&self, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let per_row = layout(self.width.get()).tiles_per_row;
        let mut tiles = TileKind::ALL
            .map(|kind| self.tile(self.tile_facts(kind, now), cx))
            .into_iter();
        let mut rows = Vec::new();
        loop {
            let row: Vec<AnyElement> = tiles.by_ref().take(per_row).collect();
            if row.is_empty() {
                break;
            }
            rows.push(div().flex().gap(px(12.)).children(row));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(rows)
            .into_any_element()
    }

    pub(super) fn link(
        id: &'static str,
        label: &'static str,
        page: Page,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Link)
            .aria_label(label)
            .cursor_pointer()
            .ml_auto()
            .text_size(px(12.))
            .text_color(content(0.62))
            .hover(|s| s.text_color(content(1.)))
            .child(label)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Open(page))))
    }

    pub(super) fn waiting_panel(&self, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let waiting = &self.data.waiting;
        let mut sorted: Vec<&Waiting> = waiting.iter().collect();
        sorted.sort_by_key(|w| w.since_ms);
        let more = sorted.len().saturating_sub(WAITING_ROWS);
        let status = sorted.first().map(|oldest| {
            format!(
                "{} · oldest {}",
                sorted.len(),
                age((now as u64).saturating_sub(oldest.since_ms))
            )
        });
        glass::card()
            .debug_selector(|| "home-waiting".into())
            .overflow_hidden()
            .flex_none()
            .child(
                panel_head("Needs you")
                    .when_some(status, |d, status| {
                        d.child(
                            glass::status(status, Tone::Waiting)
                                .h(px(20.))
                                .debug_selector(|| "home-waiting-status".into()),
                        )
                    })
                    .child(Self::link(
                        "home-open-my-tasks",
                        "Open Tasks",
                        Page::MyTasks,
                        cx,
                    )),
            )
            .when(waiting.is_empty(), |d| {
                d.child(empty_box("home-waiting-empty").child(glass::empty_state(
                    "check-bold",
                    "Nothing is waiting on you",
                    "Approvals and questions from your agents show here.",
                )))
            })
            .children(
                sorted
                    .into_iter()
                    .take(WAITING_ROWS)
                    .map(|task| self.waiting_row(task, now, cx)),
            )
            .when(more > 0, |d| {
                d.child(
                    row()
                        .text_size(px(12.))
                        .text_color(content(0.62))
                        .child(format!("+ {more} more")),
                )
            })
            .into_any_element()
    }

    /// One task in Needs you: what it asks, its project in bold, and the
    /// answer Home can give in place (or Open / Answer).
    fn waiting_row(&self, task: &Waiting, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let approval = task.kind == Kind::Approval;
        // The project leads, in bold: "gespan · Claude Code · 2h".
        let project = super::by_project::project_label(&self.data, &task.project);
        let rest = [
            task.source_label.clone(),
            age((now as u64).saturating_sub(task.since_ms)),
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        let key = task.key.clone();
        let selector = format!("home-waiting-{key}");
        row()
            .debug_selector(move || selector.clone())
            .child(
                div()
                    .size(px(28.))
                    .flex_none()
                    .rounded(px(9.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(content(0.07))
                    .border_1()
                    .border_color(glass::edge())
                    .child(
                        icon(
                            if approval {
                                "task-terminal"
                            } else {
                                "task-question"
                            },
                            13.,
                        )
                        .text_color(if approval {
                            Tone::Waiting.ink()
                        } else {
                            violet()
                        }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(content(1.))
                            .child(task.headline.clone()),
                    )
                    .when_some(task.allow.as_ref(), |d, allow| {
                        // The whole command, never cut: it's what Allow once allows.
                        d.child(
                            div()
                                .debug_selector({
                                    let key = key.clone();
                                    move || format!("home-command-{key}")
                                })
                                .mt(px(2.))
                                .font_family(crate::fonts::monospace())
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(content(0.9))
                                .child(allow.command.clone()),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(content(0.55))
                            .truncate()
                            .child(bold_lead(&project, &meta_tail(&project, &rest))),
                    ),
            )
            .map(|d| match (&task.allow, &task.source) {
                (Some(allow), source) => {
                    let (session, request, source) =
                        (allow.session, allow.request.clone(), source.clone());
                    d.child(
                        small_button(
                            SharedString::from(format!("home-allow-{key}")),
                            "Allow once",
                            Button::Primary,
                        )
                        .debug_selector({
                            let key = key.clone();
                            move || format!("home-allow-{key}")
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(Event::Task(my_tasks::Event::Decide {
                                session,
                                request: request.clone(),
                                decision: Decision::Allow,
                            }))
                        })),
                    )
                    .child(
                        small_button(
                            SharedString::from(format!("home-open-{key}")),
                            "Open",
                            Button::Glass,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(Event::Task(my_tasks::Event::Open(source.clone())))
                        })),
                    )
                }
                (None, _) => {
                    // Anything Home can't show in full opens in My tasks.
                    let label = if approval { "Open" } else { "Answer" };
                    d.child(
                        small_button(
                            SharedString::from(format!("home-answer-{key}")),
                            label,
                            Button::Glass,
                        )
                        .debug_selector({
                            let key = key.clone();
                            move || format!("home-answer-{key}")
                        })
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(Event::OpenTask(key.clone()))),
                        ),
                    )
                }
            })
            .into_any_element()
    }

    pub(super) fn today_panel(&self, now: i64) -> AnyElement {
        let moments = timeline(&self.runs, &self.names, &self.data, day_start(now, 0));
        glass::card()
            .debug_selector(|| "home-today".into())
            .overflow_hidden()
            .child(panel_head("Today").child(note("every project")))
            .when(moments.is_empty(), |d| {
                d.child(empty_box("home-today-empty").child(glass::empty_state(
                    "clock",
                    "Nothing has happened yet today",
                    "Finished runs, new tasks and review requests show here.",
                )))
            })
            .children(
                moments
                    .into_iter()
                    .take(TIMELINE_ROWS)
                    .enumerate()
                    .map(|(ix, moment)| {
                        div()
                            .debug_selector(move || format!("home-moment-{ix}"))
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .px(px(16.))
                            .py(px(7.))
                            .child(
                                note(clock(moment.at))
                                    .w(px(44.))
                                    .flex_none()
                                    .font_family(crate::fonts::monospace()),
                            )
                            .child(
                                div()
                                    .w(px(14.))
                                    .flex_none()
                                    .pt(px(5.))
                                    .child(div().size(px(8.)).rounded_full().bg(moment.tone.ink())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .line_height(px(17.))
                                    .text_color(content(0.62))
                                    .child(bold_lead(&moment.name, &format!(" {}", moment.text))),
                            )
                    }),
            )
            .into_any_element()
    }
}

/// What follows a bold lead: " · rest", or the rest alone with no lead.
pub(super) fn meta_tail(lead: &str, rest: &str) -> String {
    match (lead.is_empty(), rest.is_empty()) {
        (_, true) => String::new(),
        (true, false) => rest.to_owned(),
        (false, false) => format!(" · {rest}"),
    }
}

/// A line whose lead (a project, an automation, a Pilot) is in bold and
/// the rest quiet, as Needs you and Today write them.
pub(super) fn bold_lead(lead: &str, rest: &str) -> gpui::StyledText {
    gpui::StyledText::new(format!("{lead}{rest}")).with_highlights([(
        0..lead.len(),
        gpui::HighlightStyle {
            color: Some(content(1.)),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        },
    )])
}

/// The padded box an empty panel's [`glass::empty_state`] sits in.
pub(super) fn empty_box(id: &'static str) -> gpui::Div {
    div()
        .debug_selector(move || id.into())
        .px(px(16.))
        .pb(px(16.))
}

pub(super) fn violet() -> Hsla {
    gpui::rgb(if is_light() { 0x6d4fd6 } else { 0xc0affc }).into()
}
