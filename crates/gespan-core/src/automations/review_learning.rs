//! What a repo's reviewer Pilot learned, and how: the signals it has seen
//! but not yet made rules (Waiting), how many signals hold up each rule
//! (its strength), and a History log of every change to what it learned.
//!
//! The rules themselves stay in the Pilot's `review` memory topic, which
//! reviews read. This keeps what the topic can't: per repo, one row per
//! rule or signal (`review_signals`) and one per History line
//! (`review_learning_events`). A learning run still writes the topic;
//! [`settle_learning`] then reads what it changed and settles it
//! ([`settle::settle`]).
use super::{now_millis, Service};
use crate::pilot::{code_review::REVIEW_TOPIC, memory};
use std::path::Path;

mod rules;
pub mod settle;
#[cfg(test)]
mod tests;

pub use rules::{rules, LearnedRule};
pub use settle::{Learned, Settlement, RULE_AT};

/// A rule or signal a reviewer learned, keyed by its repo and its rule text.
#[derive(Debug, toasty::Model)]
#[table = "review_signals"]
#[index(name = "review_signals_repo_idx", repo)]
pub(crate) struct ReviewSignalRow {
    #[key]
    id: String,
    repo: String,
    /// The rule as the learner wrote it, led by its kind, without where it
    /// came from.
    text: String,
    /// The pull requests it was seen on, as a JSON array of numbers.
    sources_json: String,
    /// A [`SignalState`] word.
    state: String,
    created_at: i64,
    updated_at: i64,
}

/// One line of a reviewer's History.
#[derive(Debug, toasty::Model)]
#[table = "review_learning_events"]
#[index(name = "review_learning_events_repo_idx", repo, at)]
pub(crate) struct ReviewLearningEventRow {
    #[key]
    #[auto]
    id: i64,
    repo: String,
    at: i64,
    /// A [`LearningEvent`] word.
    kind: String,
    what: String,
    source: String,
}

/// Where a rule or signal stands. The words are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalState {
    /// Seen, not yet a rule.
    Waiting,
    /// The user ignored it: kept out of learning for this repo.
    Ignored,
    /// A rule in the reviewer's topic.
    Rule,
    /// Was a rule; forgotten or replaced.
    Forgotten,
}

impl SignalState {
    pub const ALL: [Self; 4] = [Self::Waiting, Self::Ignored, Self::Rule, Self::Forgotten];

    pub fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Ignored => "ignored",
            Self::Rule => "rule",
            Self::Forgotten => "forgotten",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }
}

/// What a History line records. The words are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningEvent {
    /// The reviewer was made, when reviews were turned on.
    Created,
    /// A new rule.
    Added,
    /// A rule replaced by one of the same kind, with one more signal.
    Stronger,
    /// A rule replaced by one of another kind.
    Changed,
    /// The user forgot a rule.
    Forgotten,
    /// The user ignored a waiting signal.
    Ignored,
    /// Learning turned off.
    Paused,
    /// Learning turned back on.
    Resumed,
    /// A lesson that could not be settled, after every try.
    Dropped,
}

impl LearningEvent {
    pub const ALL: [Self; 9] = [
        Self::Created,
        Self::Added,
        Self::Stronger,
        Self::Changed,
        Self::Forgotten,
        Self::Ignored,
        Self::Paused,
        Self::Resumed,
        Self::Dropped,
    ];

    /// The stored word.
    pub fn word(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Added => "added",
            Self::Stronger => "stronger",
            Self::Changed => "changed",
            Self::Forgotten => "forgotten",
            Self::Ignored => "ignored",
            Self::Paused => "paused",
            Self::Resumed => "resumed",
            Self::Dropped => "dropped",
        }
    }

    /// How History names it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Created => "Created",
            Self::Added => "Added",
            Self::Stronger => "Stronger",
            Self::Changed => "Changed",
            Self::Forgotten => "Forgotten",
            Self::Ignored => "Ignored",
            Self::Paused => "Paused",
            Self::Resumed => "Resumed",
            Self::Dropped => "Dropped",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|event| event.word() == word)
    }
}

/// A rule or signal as the reviewer's tabs read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signal {
    pub id: String,
    pub text: String,
    pub sources: Vec<i64>,
    pub state: SignalState,
}

/// A History line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: i64,
    pub kind: LearningEvent,
    pub what: String,
    pub source: String,
}

/// How firmly a rule holds, from the signals behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    New,
    Medium,
    Strong,
}

impl Strength {
    /// Lit bars out of [`Strength::BARS`] for `signals`.
    pub const BARS: usize = 4;

    pub fn of(signals: usize) -> Self {
        match signals {
            0 | 1 => Self::New,
            2 | 3 => Self::Medium,
            _ => Self::Strong,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Medium => "Medium",
            Self::Strong => "Strong",
        }
    }
}

/// Everything a reviewer's tabs show about its learning.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Learning {
    /// Every rule and signal the repo has, any state.
    pub signals: Vec<Signal>,
    /// History, newest first.
    pub events: Vec<Event>,
}

/// How many History lines a reviewer shows.
pub const HISTORY_LIMIT: usize = 100;

impl Learning {
    /// Signals waiting to become rules, the most seen first.
    pub fn waiting(&self) -> Vec<&Signal> {
        let mut waiting: Vec<_> = self
            .signals
            .iter()
            .filter(|s| s.state == SignalState::Waiting)
            .collect();
        waiting.sort_by_key(|s| std::cmp::Reverse(s.sources.len()));
        waiting
    }

    /// The signals behind the rule `text`: one for a rule Gespan has no
    /// record of (learned before it kept them).
    pub fn signals_behind(&self, text: &str) -> usize {
        let key = rule_key(&without_source(text));
        self.signals
            .iter()
            .find(|s| s.state == SignalState::Rule && rule_key(&s.text) == key)
            .map_or(1, |s| s.sources.len().max(1))
    }
}

/// A rule's text without the `(#N)` or `(#N, @author)` its learner ends it
/// with. Only exactly that is a source: any other parenthesis is the rule's
/// own words, so rewording one makes another rule.
pub fn without_source(text: &str) -> String {
    let text = text.trim();
    let source = text
        .rfind('(')
        .filter(|&open| is_source(&text[open..]))
        .map(|open| text[..open].trim_end());
    source.unwrap_or(text).to_string()
}

/// Whether `part` is exactly a source: `(#123)` or `(#123, @login)`, where
/// a login is letters, digits, `_` and `-`.
fn is_source(part: &str) -> bool {
    let Some(inner) = part.strip_prefix("(#").and_then(|p| p.strip_suffix(')')) else {
        return false;
    };
    let (number, author) = match inner.split_once(", @") {
        Some((number, author)) => (number, Some(author)),
        None => (inner, None),
    };
    let login = |a: &str| {
        !a.is_empty()
            && a.chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    };
    !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) && author.is_none_or(login)
}

/// What makes two rules the same rule: their words, whatever the case,
/// spacing or closing stop.
pub fn rule_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(['.', '!', ';'])
        .to_lowercase()
}

/// The row id of `repo`'s rule `key`: readable, with a hash so keys that
/// clean up alike still differ.
fn signal_id(repo: &str, key: &str) -> String {
    let hash = format!("{repo}\n{key}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{}:{hash:016x}", repo.trim().to_lowercase())
}

fn read_signal(row: ReviewSignalRow) -> Option<Signal> {
    Some(Signal {
        id: row.id,
        text: row.text,
        sources: serde_json::from_str(&row.sources_json).ok()?,
        state: SignalState::parse(&row.state)?,
    })
}

impl Service {
    /// What `repo`'s reviewer has learned. Rows that no longer read are
    /// left out rather than hiding the rest.
    pub fn review_learning(&mut self, repo: &str) -> Result<Learning, String> {
        let repo = repo.trim().to_lowercase();
        let (signals, events) = self.db.run(|mut db| async move {
            let signal = ReviewSignalRow::fields();
            let signals = ReviewSignalRow::filter(signal.repo().eq(&repo))
                .exec(&mut db)
                .await?;
            let event = ReviewLearningEventRow::fields();
            let events = ReviewLearningEventRow::filter(event.repo().eq(&repo))
                .order_by((event.at().desc(), event.id().desc()))
                .limit(HISTORY_LIMIT)
                .exec(&mut db)
                .await?;
            Ok((signals, events))
        })?;
        let mut signals: Vec<Signal> = signals.into_iter().filter_map(read_signal).collect();
        signals.sort_by(|a, b| a.text.cmp(&b.text));
        let events = events
            .into_iter()
            .filter_map(|row| {
                Some(Event {
                    at: row.at,
                    kind: LearningEvent::parse(&row.kind)?,
                    what: row.what,
                    source: row.source,
                })
            })
            .collect();
        Ok(Learning { signals, events })
    }

    /// Saves what a learning run settled.
    pub fn save_settlement(&mut self, repo: &str, settled: &Settlement) -> Result<(), String> {
        let now = now_millis();
        let repo = repo.trim().to_lowercase();
        let signals = settled
            .signals
            .iter()
            .map(|s| {
                let json = serde_json::to_string(&s.sources).map_err(|e| e.to_string())?;
                let id = signal_id(&repo, &rule_key(&s.text));
                Ok((id, s.text.clone(), json, s.state.word()))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let events: Vec<_> = settled
            .events
            .iter()
            .map(|e| (e.kind.word(), e.what.clone(), e.source.clone()))
            .collect();
        // One transaction: all of a settlement's rows, or none.
        self.db.transaction(|tx| {
            Box::pin(async move {
                for (id, text, json, state) in signals {
                    ReviewSignalRow::upsert_by_id(id)
                        .repo(repo.clone())
                        .text(text)
                        .sources_json(json)
                        .state(state)
                        .updated_at(now)
                        .on_create(|row| row.created_at(now))
                        .exec(&mut *tx)
                        .await?;
                }
                for (kind, what, source) in events {
                    ReviewLearningEventRow::create()
                        .repo(repo.clone())
                        .at(now)
                        .kind(kind)
                        .what(what)
                        .source(source)
                        .exec(&mut *tx)
                        .await?;
                }
                Ok(())
            })
        })
    }

    /// Logs a History line for `repo`'s reviewer.
    pub fn log_learning(
        &mut self,
        repo: &str,
        kind: LearningEvent,
        what: &str,
        source: &str,
        at: i64,
    ) -> Result<(), String> {
        let (repo, what, source) = (
            repo.trim().to_lowercase(),
            what.to_owned(),
            source.to_owned(),
        );
        self.db.run(|mut db| async move {
            ReviewLearningEventRow::create()
                .repo(repo)
                .at(at)
                .kind(kind.word())
                .what(what)
                .source(source)
                .exec(&mut db)
                .await
                .map(drop)
        })
    }

    fn write_signal(
        &mut self,
        repo: &str,
        text: &str,
        sources: &[i64],
        state: SignalState,
        now: i64,
    ) -> Result<(), String> {
        let repo = repo.trim().to_lowercase();
        let id = signal_id(&repo, &rule_key(text));
        let json = serde_json::to_string(sources).map_err(|e| e.to_string())?;
        let text = text.to_owned();
        self.db.run(|mut db| async move {
            ReviewSignalRow::upsert_by_id(id)
                .repo(repo)
                .text(text)
                .sources_json(json)
                .state(state.word())
                .updated_at(now)
                .on_create(|row| row.created_at(now))
                .exec(&mut db)
                .await
                .map(drop)
        })
    }

    /// Sets the state of the signal `id` of `repo`, logging `event` with
    /// its text. False when there is no such signal.
    fn set_signal_state(
        &mut self,
        repo: &str,
        id: &str,
        state: SignalState,
        event: LearningEvent,
        source: &str,
    ) -> Result<bool, String> {
        let from = match state {
            // Only a waiting signal can be ignored: one that became a rule
            // since the Waiting tab was drawn is left alone.
            SignalState::Ignored => Some(SignalState::Waiting),
            SignalState::Waiting | SignalState::Rule | SignalState::Forgotten => None,
        };
        let Some(signal) = self
            .review_learning(repo)?
            .signals
            .into_iter()
            .find(|s| s.id == id && from.is_none_or(|from| s.state == from))
        else {
            return Ok(false);
        };
        let now = now_millis();
        self.write_signal(repo, &signal.text, &signal.sources, state, now)?;
        self.log_learning(repo, event, &signal.text, source, now)?;
        Ok(true)
    }

    /// Keeps the waiting signal `id` out of `repo`'s learning for good.
    pub fn ignore_review_signal(&mut self, repo: &str, id: &str) -> Result<bool, String> {
        self.set_signal_state(
            repo,
            id,
            SignalState::Ignored,
            LearningEvent::Ignored,
            "you, from Waiting",
        )
    }
}

/// A reviewer Pilot's files: where they live and its id.
#[derive(Clone, Copy, Debug)]
pub struct ReviewerFiles<'a> {
    pub root: &'a Path,
    pub pilot: &'a str,
}

impl ReviewerFiles<'_> {
    /// The text of its `review` topic.
    pub fn topic(&self) -> Result<String, String> {
        Ok(memory::read(self.root, self.pilot, Some(REVIEW_TOPIC))?
            .text
            .unwrap_or_default())
    }

    /// The live rules of its `review` topic.
    pub fn rules(&self) -> Result<Vec<LearnedRule>, String> {
        Ok(rules(&self.topic()?))
    }
}

/// Settles a learning run of `repo`'s reviewer that started when its topic
/// read `before`: logs what it learned, and takes back out of the topic
/// what is only a waiting (or ignored) signal.
pub fn settle_learning(
    service: &mut Service,
    files: ReviewerFiles<'_>,
    repo: &str,
    before: &str,
    learned: &Learned,
) -> Result<Settlement, String> {
    revert_on_error(files, before, || {
        let after = files.topic()?;
        let known = service.review_learning(repo)?.signals;
        let settled = settle::settle(before, &after, &known, learned);
        apply_settlement(service, files, repo, &settled)?;
        Ok(settled)
    })
}

/// Runs `apply`; if any of it fails, what the run wrote is taken back out
/// of the topic, so its lines never stand unvetted (fail closed).
fn revert_on_error<T>(
    files: ReviewerFiles<'_>,
    before: &str,
    apply: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    apply().inspect_err(|_| {
        if let Err(error) = take_back_run(files, before) {
            tracing::error!(%error, "a reviewer's unsettled rules could not be taken back");
        }
    })
}

/// Takes a learning run's lines back out of `files`' topic, for a run that
/// can't be settled: the Shell calls it on every path that fails, so the
/// lines never stand unvetted.
pub fn take_back_run(files: ReviewerFiles<'_>, before: &str) -> Result<(), String> {
    memory::edit(files.root, files.pilot, Some(REVIEW_TOPIC), |text| {
        Ok(undo_run(before, text))
    })
    .map(drop)
}

/// `now` without what a run added since `before`: its new lines go, and the
/// rules it struck come back. What else changed meanwhile (a rule the user
/// forgot) stays as it is.
pub fn undo_run(before: &str, now: &str) -> String {
    let had: Vec<&str> = before.lines().collect();
    now.lines()
        .filter_map(|line| {
            if had.contains(&line) {
                return Some(line);
            }
            rules::struck_from(line, &had)
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

/// Edits the topic as settling decided, then saves its signals and History
/// in one transaction. A failed edit saves nothing; a failed save has the
/// run taken back ([`revert_on_error`]), so no signal is ever a rule the
/// topic doesn't have.
fn apply_settlement(
    service: &mut Service,
    files: ReviewerFiles<'_>,
    repo: &str,
    settled: &Settlement,
) -> Result<(), String> {
    if !settled.drop.is_empty() || !settled.restore.is_empty() {
        memory::edit(files.root, files.pilot, Some(REVIEW_TOPIC), |text| {
            Ok(text
                .lines()
                .filter(|line| !settled.drop.iter().any(|d| d == line))
                .map(|line| {
                    let line = settled
                        .restore
                        .iter()
                        .find(|(struck, _)| struck == line)
                        .map_or(line, |(_, was)| was.as_str());
                    format!("{line}\n")
                })
                .collect())
        })?;
    }
    service.save_settlement(repo, settled)
}

/// Forgets the rule on topic line `line` of `repo`'s reviewer: it leaves the
/// topic, and History says so. A line no longer in the topic is an error, so
/// a stale click forgets nothing else.
pub fn forget_rule(
    service: &mut Service,
    files: ReviewerFiles<'_>,
    repo: &str,
    line: &str,
) -> Result<(), String> {
    memory::edit(files.root, files.pilot, Some(REVIEW_TOPIC), |text| {
        memory::edit_line(text, line, None)
    })?;
    let text = without_source(&memory::fact(line));
    let sources = service
        .review_learning(repo)?
        .signals
        .into_iter()
        .find(|s| rule_key(&s.text) == rule_key(&text))
        .map(|s| s.sources)
        .unwrap_or_default();
    let now = now_millis();
    service.write_signal(repo, &text, &sources, SignalState::Forgotten, now)?;
    service.log_learning(
        repo,
        LearningEvent::Forgotten,
        &text,
        "you, from Learned",
        now,
    )
}
