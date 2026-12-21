//! The Overview tab beside a chat (V3): where the chat runs (its machine,
//! branch and agent) and how much of each plan is left. The side panel
//! shows it first while a chat fills the content panel.
use super::composer_bar::{Machine, agent_label};
use super::*;
use gespan_core::usage::Snapshot;
use gpui::{App, FontWeight, WeakEntity, relative};

/// One plan's tightest limit: the window most used up.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UsageLine {
    pub kind: Kind,
    /// The window's length in words: "5h", "week", "month".
    pub window: String,
    /// Percent used, clamped to 0..=100.
    pub used: f64,
}

/// What the Overview says about one chat.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Facts {
    pub machine: Machine,
    pub branch: Option<String>,
    /// The branch a new worktree is cut from.
    pub base: Option<String>,
    pub agent: String,
    /// What the chat is doing, as the page head and the Agents panel say it.
    pub state: crate::shell::tab_status::TabStatus,
    pub usage: Vec<UsageLine>,
}

/// A limit window's length as the Overview names it.
pub(crate) fn window_name(minutes: u64) -> String {
    const HOUR: u64 = 60;
    const DAY: u64 = 24 * HOUR;
    match minutes {
        0 => "plan".into(),
        m if m == 7 * DAY => "week".into(),
        m if (28 * DAY..=31 * DAY).contains(&m) => "month".into(),
        m if m == DAY => "day".into(),
        m if m % DAY == 0 => format!("{}d", m / DAY),
        m if m % HOUR == 0 => format!("{}h", m / HOUR),
        m => format!("{m}m"),
    }
}

/// The branch row's words for a worktree its first turn will create.
pub(crate) const NEW_WORKTREE: &str = "New worktree";

/// The plan's tightest window (see [`Snapshot::tightest`]), in words.
pub(crate) fn usage_line(kind: Kind, snapshot: &Snapshot, now: i64) -> Option<UsageLine> {
    snapshot.tightest(now).map(|(window, used)| UsageLine {
        kind,
        window: window_name(window.minutes),
        used,
    })
}

impl Conversation {
    pub(crate) fn overview_facts(
        &self,
        state: crate::shell::tab_status::TabStatus,
        cx: &App,
    ) -> Facts {
        let own = Kind::from_id(&self.summary.provider);
        let chat = crate::accounts::plan::ChatAccount {
            kind: own,
            profile: self.settings.account.clone(),
            model: self.account_model().map(str::to_owned),
            project: self.summary.cwd.clone(),
        };
        let now = gespan_core::usage::now_ms();
        let usage = crate::accounts::get(cx)
            .map(|accounts| {
                let accounts = accounts.read(cx);
                Kind::ALL
                    .into_iter()
                    .filter_map(|kind| usage_line(kind, accounts.chat_snapshot(kind, &chat)?, now))
                    .collect()
            })
            .unwrap_or_default();
        // Before its first turn a new worktree has no branch of its own yet,
        // only the branch it will be cut from.
        let new_worktree = !self.summary.has_messages && self.settings.new_worktree;
        let (branch, base) = if new_worktree {
            (Some(NEW_WORKTREE.to_owned()), self.workspace_branch())
        } else {
            (self.workspace_branch(), None)
        };
        Facts {
            machine: Machine::of(&self.summary.cwd),
            branch,
            base,
            agent: agent_label(own, &self.model_label()),
            state,
            usage,
        }
    }
}

/// The Overview tab's view: it follows whichever chat the shell points it at.
pub(crate) struct ChatOverview {
    chat: Option<WeakEntity<Conversation>>,
    /// The shell decides what the chat is doing, for every surface alike.
    state: crate::shell::tab_status::TabStatus,
    _observe: Option<Subscription>,
    /// Usage arrives on the accounts, not the chat.
    _accounts: Option<Subscription>,
}

impl ChatOverview {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            chat: None,
            state: crate::shell::tab_status::TabStatus::Idle,
            _observe: None,
            _accounts: crate::accounts::get(cx)
                .map(|accounts| cx.observe(&accounts, |_, _, cx| cx.notify())),
        }
    }
    pub(crate) fn has_chat(&self) -> bool {
        self.chat.is_some()
    }
    pub(crate) fn set_chat(
        &mut self,
        chat: Option<(Entity<Conversation>, crate::shell::tab_status::TabStatus)>,
        cx: &mut Context<Self>,
    ) {
        let (chat, state) = match chat {
            Some((chat, state)) => (Some(chat), state),
            None => (None, crate::shell::tab_status::TabStatus::Idle),
        };
        if self.state != state {
            self.state = state;
            cx.notify();
        }
        let same = match (&self.chat, &chat) {
            (Some(old), Some(new)) => old.entity_id() == new.entity_id(),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if same {
            return;
        }
        self._observe = chat
            .as_ref()
            .map(|chat| cx.observe(chat, |_, _, cx| cx.notify()));
        self.chat = chat.map(|chat| chat.downgrade());
        cx.notify();
    }
}

/// One line of the Overview: a fact with a glyph and a quiet note, or a
/// plan's usage bar. Every section is made of these, so the next fact (a
/// pull request, the project's Pilot) is one more row, not new layout.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Row {
    Fact {
        /// Names the row for tests and screen readers.
        id: &'static str,
        glyph: &'static str,
        name: SharedString,
        /// Branches read in mono.
        mono: bool,
        note: String,
        /// Drawn at full ink, for a state that wants you.
        strong: bool,
    },
    Usage(UsageLine),
}

/// A titled group of rows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

impl Facts {
    /// The Overview top to bottom. A section with no rows is left out.
    pub(crate) fn sections(&self) -> Vec<Section> {
        use crate::shell::tab_status::TabStatus;
        let machine = Row::Fact {
            id: "overview-machine",
            glyph: self.machine.icon(),
            name: self.machine.name(),
            mono: false,
            note: self.machine.reach().into(),
            strong: false,
        };
        let branch = self.branch.clone().map(|branch| Row::Fact {
            id: "overview-branch",
            glyph: "git-branch",
            name: branch.into(),
            mono: true,
            note: self
                .base
                .as_ref()
                .map(|base| format!("from {base}"))
                .unwrap_or_default(),
            strong: false,
        });
        let agent = Row::Fact {
            id: "overview-agent",
            glyph: "bot",
            name: self.agent.clone().into(),
            mono: false,
            note: self.state.label().into(),
            strong: match self.state {
                TabStatus::NeedsYou => true,
                TabStatus::Working | TabStatus::Idle => false,
            },
        };
        [
            Section {
                title: "Where it runs",
                rows: std::iter::once(machine)
                    .chain(branch)
                    .chain([agent])
                    .collect(),
            },
            Section {
                title: "Usage left",
                rows: self.usage.iter().cloned().map(Row::Usage).collect(),
            },
        ]
        .into_iter()
        .filter(|section| !section.rows.is_empty())
        .collect()
    }
}

fn section_title(title: &'static str) -> gpui::Div {
    div()
        .mt(px(14.))
        .mb(px(4.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(content(0.48))
        .child(title)
}

/// The shared row: content on the left, a quiet trailing part on the right.
fn line(id: impl Into<SharedString>, lead: AnyElement, trail: impl IntoElement) -> gpui::Div {
    let id: SharedString = id.into();
    div()
        .debug_selector(move || id.to_string())
        .min_h(px(28.))
        .flex()
        .items_center()
        .gap(px(9.))
        .text_color(content(0.84))
        .child(lead)
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(11.5))
                .text_color(content(0.54))
                .child(trail),
        )
}

fn row(row: Row) -> AnyElement {
    match row {
        Row::Fact {
            id,
            glyph,
            name,
            mono,
            note,
            strong,
        } => line(
            id,
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(icon(glyph, 14.).text_color(content(0.54)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .when(mono, |d| {
                            d.font_family(crate::fonts::monospace()).text_size(px(12.))
                        })
                        .child(name),
                )
                .into_any_element(),
            note,
        )
        .when(strong, |d| d.text_color(content(1.)))
        .into_any_element(),
        Row::Usage(usage) => {
            let left = 100. - usage.used;
            line(
                format!("overview-usage-{}", usage.kind.id()),
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(usage.kind.label())
                    .into_any_element(),
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(usage.window)
                    .child(
                        div()
                            .w(px(64.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(content(0.09))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(left as f32 / 100.))
                                    .bg(crate::theme::provider_color(usage.kind.id())),
                            ),
                    )
                    .child(format!("{left:.0}% left")),
            )
            .into_any_element()
        }
    }
}

impl Render for ChatOverview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sections = self
            .chat
            .as_ref()
            .and_then(|chat| chat.upgrade())
            .map(|chat| chat.read(cx).overview_facts(self.state, cx).sections())
            .unwrap_or_default();
        div()
            .id("chat-overview")
            .debug_selector(|| "chat-overview".into())
            .role(Role::TabPanel)
            .aria_label("Overview")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .px(px(16.))
            .pt(px(4.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .text_size(px(12.5))
            .children(sections.into_iter().enumerate().map(|(ix, section)| {
                div()
                    .child(section_title(section.title).when(ix == 0, |d| d.mt(px(10.))))
                    .children(section.rows.into_iter().map(row))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::usage::Window as Limit;

    fn limit(minutes: u64, used: f64, scope: Option<&str>) -> Limit {
        Limit {
            used_percent: used,
            minutes,
            resets_at: Some(NOW + 1),
            scope: scope.map(Into::into),
            amount: None,
        }
    }

    const NOW: i64 = 1_700_000_000_000;

    #[test]
    fn windows_are_named_by_their_length() {
        assert_eq!(window_name(300), "5h");
        assert_eq!(window_name(24 * 60), "day");
        assert_eq!(window_name(7 * 24 * 60), "week");
        assert_eq!(window_name(30 * 24 * 60), "month");
        assert_eq!(window_name(3 * 24 * 60), "3d");
        assert_eq!(window_name(45), "45m");
        assert_eq!(window_name(0), "plan");
    }

    #[test]
    fn sections_list_where_it_runs_then_usage_and_drop_what_is_empty() {
        use crate::shell::tab_status::TabStatus;
        let mut facts = Facts {
            machine: Machine::Local,
            branch: None,
            base: None,
            agent: "Codex".into(),
            state: TabStatus::NeedsYou,
            usage: Vec::new(),
        };
        let ids = |facts: &Facts| -> Vec<(&'static str, Vec<String>)> {
            facts
                .sections()
                .into_iter()
                .map(|s| {
                    let rows = s.rows.iter().map(|r| match r {
                        Row::Fact { id, strong, .. } => {
                            format!("{id}{}", if *strong { "!" } else { "" })
                        }
                        Row::Usage(u) => format!("usage-{}", u.kind.id()),
                    });
                    (s.title, rows.collect())
                })
                .collect()
        };
        // No branch, no usage: one section, and a chat that needs you stands out.
        assert_eq!(
            ids(&facts),
            [(
                "Where it runs",
                vec!["overview-machine".into(), "overview-agent!".into()]
            )]
        );
        facts.branch = Some(NEW_WORKTREE.into());
        facts.base = Some("main".into());
        facts.state = TabStatus::Working;
        facts.usage = vec![UsageLine {
            kind: Kind::Claude,
            window: "5h".into(),
            used: 40.,
        }];
        let sections = facts.sections();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[1].title, "Usage left");
        assert!(matches!(
            &sections[0].rows[1],
            Row::Fact { id: "overview-branch", note, mono: true, .. } if note == "from main"
        ));
        assert_eq!(ids(&facts)[0].1[2], "overview-agent");
    }

    #[test]
    fn usage_lines_name_the_tightest_window() {
        let snapshot = Snapshot {
            windows: vec![limit(300, 62., None), limit(7 * 24 * 60, 80., Some("Opus"))],
            ..Snapshot::default()
        };
        let line = usage_line(Kind::Claude, &snapshot, NOW).unwrap();
        assert_eq!((line.window.as_str(), line.used), ("5h", 62.));
        assert!(usage_line(Kind::Codex, &Snapshot::default(), NOW).is_none());
    }
}
