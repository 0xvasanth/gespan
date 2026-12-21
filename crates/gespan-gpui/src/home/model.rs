//! What Home draws from: the shell's snapshot and the pure functions that
//! turn it into counts, lines and the timeline.
use super::*;

/// One task waiting on you, as Home lists it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Waiting {
    pub key: String,
    pub kind: Kind,
    pub headline: String,
    /// The chat, Pilot, Flow or review it comes from.
    pub source_label: String,
    pub project: String,
    pub since_ms: u64,
    pub source: Source,
    /// A tool approval Home may allow in one click; see [`one_click`].
    pub allow: Option<OneClick>,
    /// The Pilot it waits for, by id: its own choice, or a request from a
    /// chat it runs or launched.
    pub pilot: Option<String>,
}

/// A tool approval simple enough to allow from Home: its session, request
/// and the whole command, which the row shows before you can allow it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OneClick {
    pub session: i64,
    pub request: String,
    pub command: String,
}

/// Commands longer than this open in My tasks instead, so the row never
/// has to cut the command it asks you to allow.
pub(super) const ONE_CLICK_MAX: usize = 120;

/// The command Home may offer "Allow once" for: the approval card's lone
/// command (a shell command with no alert, MCP server or other argument,
/// its hidden characters marked) on one line and short enough to show in
/// full. Anything else opens in My tasks, which shows the whole card.
pub(crate) fn one_click(lone_command: Option<&str>) -> Option<String> {
    let command = lone_command?.trim();
    (!command.is_empty() && !command.contains('\n') && command.chars().count() <= ONE_CLICK_MAX)
        .then(|| command.to_owned())
}

/// One agent working now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Working {
    pub id: i64,
    pub title: String,
    /// "Claude Code", or the Pilot's name.
    pub origin: String,
    pub project: String,
    pub started_at: Option<u64>,
    /// The Pilot that started this chat, by id.
    pub pilot: Option<String>,
}

/// A project Home groups the agents under, in the sidebar's order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Project {
    pub path: String,
    pub label: String,
    /// Its appearance colour, as on its tabs and sidebar card.
    pub color: Option<u32>,
    /// The Pilots that work on it: each one's id and name.
    pub pilots: Vec<(String, String)>,
}

impl Project {
    /// A folder no listed project holds, named by its last part.
    pub(crate) fn bare(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            label: crate::workspace::project_name(path),
            color: None,
            pilots: Vec::new(),
        }
    }
}

/// The Inbox's counts, from the items it last loaded.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct InboxCounts {
    pub total: usize,
    pub unread: usize,
    pub review: usize,
    /// Your own pull requests waiting on you: changes requested or checks failing.
    pub blocked: usize,
    /// Review requests with their last update, in milliseconds.
    pub reviews: Vec<(String, i64)>,
    /// Each followed project's pull requests, by `files::path_key`.
    pub projects: std::collections::BTreeMap<String, PrTally>,
}

/// A project's listed pull requests and how many fail their checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PrTally {
    pub open: usize,
    pub failing: usize,
}

/// What the shell knows, handed over on every refresh.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Data {
    pub waiting: Vec<Waiting>,
    pub working: Vec<Working>,
    /// `None` until the Inbox has loaded.
    pub inbox: Option<InboxCounts>,
    pub projects: Vec<Project>,
    /// Pilots are on, so a project without one offers "Set one up".
    pub pilots_on: bool,
}

/// Runs in a range: every run started in it, and the finished ones by result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunCounts {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
}

/// A timeline entry: when, its colour, the name in bold and the rest.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moment {
    pub at: i64,
    pub tone: Tone,
    pub name: String,
    pub text: String,
}

/// The greeting for a local hour: morning until noon, afternoon until six,
/// evening after (and before five, when it is still the night before).
pub(crate) fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning.",
        12..=17 => "Good afternoon.",
        _ => "Good evening.",
    }
}

/// Local midnight of the day `days_ago` days before the one holding `now`.
pub(crate) fn day_start(now: i64, days_ago: usize) -> i64 {
    let Some(time) = Local.timestamp_millis_opt(now).single() else {
        return now - now.rem_euclid(DAY_MS) - days_ago as i64 * DAY_MS;
    };
    let date = time.date_naive() - chrono::Days::new(days_ago as u64);
    date.and_hms_opt(0, 0, 0)
        .and_then(|midnight| midnight.and_local_timezone(Local).earliest())
        .map_or(
            now - now.rem_euclid(DAY_MS) - days_ago as i64 * DAY_MS,
            |m| m.timestamp_millis(),
        )
}

/// The runs started in `[since, ∞)`, counted by result.
pub(crate) fn run_counts(runs: &[AutomationRun], since: i64) -> RunCounts {
    let mut counts = RunCounts::default();
    for run in runs.iter().filter(|run| run.created_at >= since) {
        counts.add(run);
    }
    counts
}

impl RunCounts {
    /// Counts one more run: always in the total, and by its result once it
    /// has one.
    pub(crate) fn add(&mut self, run: &AutomationRun) {
        self.total += 1;
        match run.status.as_str() {
            "succeeded" => self.succeeded += 1,
            "failed" => self.failed += 1,
            _ => {}
        }
    }
}

pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The header's sentence, from the live counts and the range's runs.
pub(crate) fn summary(working: usize, waiting: usize, runs: RunCounts, range: Range) -> String {
    let agents = match working {
        0 => "No agents are working".to_owned(),
        1 => "1 agent is working".to_owned(),
        n => format!("{n} agents are working"),
    };
    let tasks = match waiting {
        0 => "nothing is waiting on you".to_owned(),
        1 => "1 thing is waiting on you".to_owned(),
        n => format!("{n} things are waiting on you"),
    };
    let when = range.phrase();
    let finished = runs.succeeded + runs.failed;
    let automations = match (finished, runs.failed) {
        (0, _) if runs.total > 0 => format!("automations are still running {when}"),
        (0, _) => format!("no automations ran {when}"),
        (_, 0) => format!("every automation passed {when}"),
        (n, f) if f == n => format!(
            "{} failed {when}",
            if n == 1 {
                "the one automation run".to_owned()
            } else {
                format!("all {n} automation runs")
            }
        ),
        (_, 1) => format!("every automation passed {when} except one"),
        (n, f) => format!("{f} of {n} automation runs failed {when}"),
    };
    format!("{agents}, {tasks}, and {automations}.")
}

/// A wait or age, coarse: `1m`, `45m`, `2h`, `3d`.
pub(crate) fn age(ms: u64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0..60 => format!("{}m", minutes.max(1)),
        60..1_440 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1_440),
    }
}

pub(super) fn kind_noun(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Approval => ("approval", "approvals"),
        Kind::Question => ("question", "questions"),
        Kind::FlowApproval => ("Flow approval", "Flow approvals"),
        Kind::PilotChoice => ("choice", "choices"),
        Kind::DraftReview => ("draft review", "draft reviews"),
        Kind::Decision => ("decision to review", "decisions to review"),
    }
}

/// "1 approval · 1 question": the waiting tasks by kind, tool approvals
/// first as in the mock.
pub(crate) fn kinds_line(waiting: &[Waiting]) -> String {
    const ORDER: [Kind; 6] = [
        Kind::Approval,
        Kind::Question,
        Kind::FlowApproval,
        Kind::PilotChoice,
        Kind::DraftReview,
        Kind::Decision,
    ];
    let parts: Vec<String> = ORDER
        .iter()
        .filter_map(|kind| {
            let n = waiting.iter().filter(|w| w.kind == *kind).count();
            let (one, many) = kind_noun(*kind);
            (n > 0).then(|| plural(n, one, many))
        })
        .collect();
    if parts.is_empty() {
        "Nothing waiting".into()
    } else {
        parts.join(" · ")
    }
}

/// "3 reviews requested · 2 of yours blocked", leaving out what is zero.
pub(crate) fn inbox_line(inbox: Option<&InboxCounts>) -> String {
    let Some(inbox) = inbox else {
        return "Loading pull requests".into();
    };
    let mut parts = Vec::new();
    if inbox.review > 0 {
        parts.push(plural(
            inbox.review,
            "review requested",
            "reviews requested",
        ));
    }
    if inbox.blocked > 0 {
        parts.push(format!("{} of yours blocked", inbox.blocked));
    }
    if parts.is_empty() {
        if inbox.total == 0 {
            "No open pull requests".into()
        } else {
            "Nothing needs you".into()
        }
    } else {
        parts.join(" · ")
    }
}

/// Today's events, newest first: runs that finished or failed, tasks raised
/// and review requests that came in, all since `today_start`.
pub(crate) fn timeline(
    runs: &[AutomationRun],
    automations: &HashMap<String, AutomationFacts>,
    data: &Data,
    today_start: i64,
) -> Vec<Moment> {
    let mut moments: Vec<Moment> = Vec::new();
    for run in runs {
        let Some(at) = run.completed_at.filter(|at| *at >= today_start) else {
            continue;
        };
        let name = automations
            .get(&run.automation_id)
            .map_or_else(|| "An automation".into(), |facts| facts.name.clone());
        let item = crate::runs::item_label(run.event_title.as_deref(), run.event_key.as_deref());
        let (tone, text) = match run.status.as_str() {
            "succeeded" => (
                Tone::Ok,
                match item {
                    Some(item) => format!("finished {item}"),
                    None => "finished".into(),
                },
            ),
            "failed" => (
                Tone::Bad,
                match run
                    .error
                    .as_deref()
                    .map(str::trim)
                    .filter(|e| !e.is_empty())
                {
                    Some(error) => format!("failed: {}", error.lines().next().unwrap_or(error)),
                    None => "failed".into(),
                },
            ),
            _ => continue,
        };
        moments.push(Moment {
            at,
            tone,
            name,
            text,
        });
    }
    for task in &data.waiting {
        let at = task.since_ms as i64;
        if at < today_start {
            continue;
        }
        let verb = if task.kind == Kind::Approval {
            "wants approval"
        } else {
            "asked"
        };
        moments.push(Moment {
            at,
            tone: Tone::Waiting,
            name: task.source_label.clone(),
            text: format!("{verb}: {}", task.headline),
        });
    }
    if let Some(inbox) = &data.inbox {
        for (label, at) in &inbox.reviews {
            if *at >= today_start {
                moments.push(Moment {
                    at: *at,
                    tone: Tone::Running,
                    name: label.clone(),
                    text: "is waiting for your review".into(),
                });
            }
        }
    }
    moments.sort_by_key(|m| std::cmp::Reverse(m.at));
    moments
}

pub(super) fn clock(at: i64) -> String {
    Local
        .timestamp_millis_opt(at)
        .single()
        .map(|time| time.format("%H:%M").to_string())
        .unwrap_or_else(|| "—".into())
}

/// The eyebrow's date: "Thursday, 12 November".
pub(super) fn date_line(now: i64) -> String {
    Local
        .timestamp_millis_opt(now)
        .single()
        .map(|time| time.format("%A, %-d %B").to_string())
        .unwrap_or_default()
}
