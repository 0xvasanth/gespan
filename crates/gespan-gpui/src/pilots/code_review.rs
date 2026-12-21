//! A repo's reviewer Pilot on the Pilots side: made when reviews are turned
//! on, read (never written) by review runs, and taught by hidden learning
//! runs that see only the user's and pushers' comments.
//!
//! The review itself runs as the automation's own session, so it keeps the
//! reviewer the user picked, the review policy and the run bookkeeping. It
//! is given the rules this Pilot learned in its prompt and holds no Pilot
//! capability: any app call from it is refused here.
use super::*;
use gespan_core::automations::review_learning::{Learned, Learning};
use gespan_core::pilot::bridge::Call;
use gespan_core::pilot::code_review::{Lesson, REVIEW_TOPIC, learning_prompt};
use gespan_core::time::now_ms;

/// The only app actions a learning run may call. No `memory.remove`: a rule
/// a comment contradicts is replaced (kept, struck through), so a comment
/// can't wipe what the reviewer learned.
pub(super) const LEARNING_ACTIONS: [&str; 4] = [
    "memory.read",
    "memory.search",
    "memory.add",
    "memory.replace",
];
/// The actions above that change memory: only ever in the review topic.
const LEARNING_WRITES: [&str; 2] = ["memory.add", "memory.replace"];
pub(super) const LEARNING_ONLY: &str = "A learning run can only read this reviewer's memory and add or replace rules in its \"review\" topic";
/// How long a learning run whose settle failed waits to be settled again.
const SETTLE_RETRY_MS: u64 = 60_000;
/// A retry that waits for automations to open, not for a time.
const WHEN_OPEN: u64 = u64::MAX;
/// How many times a lesson is learned before one that can't be settled is
/// dropped, so a broken topic can't loop forever.
const SETTLE_TRIES: u32 = 3;
pub(super) const LEARNING_ENDED: &str =
    "This learning run has ended: it can read the reviewer's memory, nothing more";
pub(crate) const REVIEW_CANT_WRITE: &str = "A code review can't use the reviewer's app actions or change its memory; say what should become a rule in your review instead";

/// One hidden run teaching a reviewer from a pull request's comments.
pub(crate) struct LearningRun {
    pub(super) pilot: String,
    /// The repo it learns for, its topic when it started, and what taught
    /// it: Gespan settles what it learned when it ends.
    pub(super) repo: String,
    pub(super) before: String,
    pub(super) learned: Learned,
    /// The comments it learns from: learned again if it can't be settled.
    pub(super) lesson: Lesson,
    pub(super) view: Entity<Conversation>,
    pub(super) started: u64,
    dispatched: bool,
    _changes: Subscription,
}

impl Pilots {
    /// The id of `repo`'s reviewer Pilot, made the first time, working in
    /// `project`.
    pub(crate) fn ensure_reviewer(
        &mut self,
        repo: &str,
        project: &str,
        cx: &mut Context<Self>,
    ) -> String {
        let before = self.roster.reviewer(repo).map(|p| p.projects.clone());
        let id = self.roster.ensure_reviewer(repo, project);
        if before.as_ref() != self.roster.get(&id).map(|p| &p.projects) {
            self.save(cx);
            self.changed(cx);
        }
        id
    }
    /// Where `repo`'s reviewer keeps its files, and its id.
    pub(crate) fn reviewer_files(&self, repo: &str) -> Option<(PathBuf, String)> {
        self.roster
            .reviewer(repo)
            .map(|pilot| (self.root.clone(), pilot.id.clone()))
    }
    /// The id of `repo`'s reviewer Pilot, if one was made.
    pub(crate) fn reviewer_id(&self, repo: &str) -> Option<String> {
        self.roster.reviewer(repo).map(|pilot| pilot.id.clone())
    }
    /// A system review's session: it may never act as its reviewer. Kept for
    /// as long as the app runs, not just the run: a finished review session
    /// can be picked up and continued, and it must stay refused then too.
    /// One id per review is all it costs.
    pub(crate) fn register_code_review(&mut self, session: i64) {
        self.code_reviews.insert(session);
    }
    /// Why `call` is refused for a review or learning run, if it is.
    pub(super) fn code_review_refusal(&self, call: &Call) -> Option<&'static str> {
        if self.code_reviews.contains(&call.session) {
            return Some(REVIEW_CANT_WRITE);
        }
        let action = call.action.as_str();
        // A learning run that ended may only read: a late call, or its
        // session continued, would write after the topic it settles
        // against was read.
        if self.learn_queue.ended.contains(&call.session) {
            let reads = LEARNING_ACTIONS.contains(&action) && !LEARNING_WRITES.contains(&action);
            return (!reads).then_some(LEARNING_ENDED);
        }
        if !self.learning.contains_key(&call.session) {
            return None;
        }
        let topic = call.input.get("topic").and_then(|topic| topic.as_str());
        let allowed = LEARNING_ACTIONS.contains(&action)
            && (!LEARNING_WRITES.contains(&action)
                || topic == Some(gespan_core::pilot::code_review::REVIEW_TOPIC));
        (!allowed).then_some(LEARNING_ONLY)
    }
    /// Starts a hidden learning run for `lesson`'s comments the reviewer has
    /// not learned from yet. Each comment is learned from once.
    pub(crate) fn learn(&mut self, lesson: Lesson, cx: &mut Context<Self>) {
        let Some(pilot) = self.roster.reviewer(&lesson.repo) else {
            return;
        };
        let pilot_id = pilot.id.clone();
        let label = pilot.label();
        let Some(pilot) = self.roster.get(&pilot_id) else {
            return;
        };
        // One learning run per reviewer at a time, settled before the next
        // starts: each settles against the topic as it started, so two at
        // once would take each other's lines. A lesson that comes meanwhile
        // is held, and starts when the reviewer is free.
        if self.reviewer_busy(&lesson.repo) {
            self.learn_queue
                .held
                .entry(lesson.repo.clone())
                .or_default()
                .push(lesson);
            return;
        }
        // Settling diffs against this: without it, every rule would look
        // new. Unreadable, the lesson waits for the next free moment.
        let before =
            match gespan_core::pilot::memory::read(&self.root, &pilot_id, Some(REVIEW_TOPIC)) {
                Ok(file) => file.text.unwrap_or_default(),
                Err(error) => {
                    tracing::warn!(%error, "a reviewer's rules could not be read to learn");
                    self.learn_queue
                        .held
                        .entry(lesson.repo.clone())
                        .or_default()
                        .push(lesson);
                    return;
                }
            };
        let mut fresh: Vec<_> = lesson
            .comments
            .iter()
            .filter(|comment| {
                let key = lesson.key(comment);
                !pilot.has_learned(&key) && !self.learn_queue.pending.contains(&key)
            })
            .cloned()
            .collect();
        // The user's comments and pushers' are learned in separate runs, so
        // the user's word never carries a pusher's lesson: pushers' wait.
        if fresh.iter().any(|c| c.mine()) && fresh.iter().any(|c| !c.mine()) {
            let theirs = Lesson {
                comments: fresh.iter().filter(|c| !c.mine()).cloned().collect(),
                ..lesson.clone()
            };
            self.learn_queue
                .held
                .entry(lesson.repo.clone())
                .or_default()
                .push(theirs);
            fresh.retain(|c| c.mine());
        }
        if fresh.is_empty() {
            return;
        }
        let keys: Vec<String> = fresh.iter().map(|comment| lesson.key(comment)).collect();
        self.learn_queue.pending.extend(keys.iter().cloned());
        let signals = self
            .reviewers
            .get(&lesson.repo)
            .map(|r| r.learning.signals.clone())
            .unwrap_or_default();
        let prompt = learning_prompt(&lesson.repo, lesson.number, &fresh, &signals);
        let (repo, learned) = (lesson.repo.clone(), Learned::of(lesson.number, &fresh));
        let taught = Lesson {
            comments: fresh.clone(),
            ..lesson.clone()
        };
        let title = format!("{label} · learn · #{}", lesson.number);
        let pilot = pilot_id.clone();
        let spawned = self.spawn_hidden_run(
            &pilot_id,
            title,
            prompt,
            AccessMode::ReadOnly,
            move |this, session, view, cx| {
                let changes = cx.subscribe(view, move |this, _, _: &SessionChanged, cx| {
                    this.learning_changed(session, cx)
                });
                this.learning.insert(
                    session,
                    LearningRun {
                        pilot,
                        repo,
                        before,
                        learned,
                        lesson: taught,
                        view: view.clone(),
                        started: now_ms(),
                        dispatched: false,
                        _changes: changes,
                    },
                );
            },
            cx,
        );
        let (learner, release) = (pilot_id.clone(), lesson.repo.clone());
        cx.spawn(async move |this, cx| {
            let result = spawned.await;
            let _ = this.update(cx, |this, cx| {
                for key in &keys {
                    this.learn_queue.pending.remove(key);
                }
                match result {
                    Err(error) => {
                        // Not marked learned: the next read of the comment tries again.
                        tracing::warn!(%error, "a reviewer could not start learning");
                    }
                    Ok((session, _, true)) => {
                        if let Some(pilot) = this.roster.get_mut(&learner) {
                            for key in &keys {
                                pilot.learn_comment(key);
                            }
                        }
                        this.save(cx);
                        if let Some(run) = this.learning.get_mut(&session) {
                            run.dispatched = true;
                        }
                        this.learning_changed(session, cx);
                    }
                    Ok((session, _, false)) => {
                        this.learning.remove(&session);
                    }
                }
                // Free unless its run is going or settling (it may have
                // timed out before it dispatched): what was held starts.
                this.start_held(&release, cx);
            });
        })
        .detach();
    }
    /// A learning run's turn ended: its capability goes with it.
    fn learning_changed(&mut self, session: i64, cx: &mut Context<Self>) {
        let Some(run) = self.learning.get(&session).filter(|r| r.dispatched) else {
            return;
        };
        if run.view.read(cx).busy {
            return;
        }
        if let Some(run) = self.learning.remove(&session) {
            self.end_learning(session, run, cx);
        }
    }
    /// A learning run is over: the Shell settles what it wrote, and the
    /// reviewer stays busy until it says so ([`Self::learning_settled`]).
    fn end_learning(&mut self, session: i64, run: LearningRun, cx: &mut Context<Self>) {
        self.learn_queue.ended.insert(session);
        self.learn_queue.settles.insert(
            run.repo.clone(),
            PendingSettle {
                before: run.before.clone(),
                learned: run.learned.clone(),
                lesson: run.lesson.clone(),
                retry_at: None,
            },
        );
        cx.emit(super::ReviewerChange::Learned {
            repo: run.repo,
            before: run.before,
            learned: run.learned,
        });
        self.reload_files(&run.pilot, cx);
    }
    /// The Shell couldn't settle `repo`'s last run, and took its lines
    /// back: the reviewer stays busy, and [`Self::resettle_parked`] learns
    /// it again once automations open (`until_open`), or after
    /// [`SETTLE_RETRY_MS`] when a settle failed.
    pub(crate) fn park_learning(
        &mut self,
        repo: &str,
        before: String,
        learned: Learned,
        until_open: bool,
    ) {
        let retry_at = Some(match until_open {
            true => WHEN_OPEN,
            false => now_ms().saturating_add(SETTLE_RETRY_MS),
        });
        if let Some(pending) = self.learn_queue.settles.get_mut(repo) {
            pending.retry_at = retry_at;
            return;
        }
        let lesson = Lesson {
            repo: repo.to_owned(),
            number: learned.number,
            comments: Vec::new(),
        };
        let pending = PendingSettle {
            before,
            learned,
            lesson,
            retry_at,
        };
        self.learn_queue.settles.insert(repo.to_owned(), pending);
    }
    /// Learns again each run the Shell couldn't settle whose wait is up,
    /// once its lines are out of the topic: settling it again would find
    /// nothing. Learning again snapshots the topic after that take-back,
    /// which is the run's `before` with only the user's changes since. `opened`: automations just opened, so runs that
    /// waited for them are due too. After [`SETTLE_TRIES`] the lesson is
    /// dropped, with a History line.
    pub(crate) fn resettle_parked(&mut self, opened: bool, cx: &mut Context<Self>) {
        let now = now_ms();
        let due: Vec<String> = self
            .learn_queue
            .settles
            .iter()
            .filter(|(_, p)| {
                p.retry_at
                    .is_some_and(|at| at <= now || (opened && at == WHEN_OPEN))
            })
            .map(|(repo, _)| repo.clone())
            .collect();
        for repo in due {
            // Its lines come out first, whatever happens next: a take-back
            // that fails keeps the run pending, with its own `before`, and
            // its reviewer busy, so unvetted lines never become a snapshot.
            let before = self
                .learn_queue
                .settles
                .get(&repo)
                .map(|p| p.before.clone());
            if let Err(error) = before.map_or(Ok(()), |before| self.take_back(&repo, &before)) {
                tracing::error!(%error, %repo, "a learning run's lines could not be taken back");
                if let Some(pending) = self.learn_queue.settles.get_mut(&repo) {
                    pending.retry_at = Some(now.saturating_add(SETTLE_RETRY_MS));
                }
                continue;
            }
            let Some(pending) = self.learn_queue.settles.remove(&repo) else {
                continue;
            };
            let key = format!("{repo}#{}", pending.learned.number);
            let tries = self.learn_queue.tries.entry(key.clone()).or_insert(0);
            *tries += 1;
            if *tries >= SETTLE_TRIES {
                self.learn_queue.tries.remove(&key);
                tracing::error!(%repo, number = pending.learned.number, "a lesson could not be settled; dropped");
                let number = pending.learned.number;
                cx.emit(super::ReviewerChange::Dropped {
                    repo: repo.clone(),
                    what: format!("What #{number} taught, after {SETTLE_TRIES} tries to save it"),
                });
                self.start_held(&repo, cx);
                continue;
            }
            self.relearn(pending.lesson, cx);
            self.start_held(&repo, cx);
        }
    }
    /// Takes a pending run's lines back out of `repo`'s review topic. With
    /// no reviewer Pilot there is no topic to clean.
    fn take_back(&self, repo: &str, before: &str) -> Result<(), String> {
        use gespan_core::automations::review_learning::{ReviewerFiles, take_back_run};
        let Some((root, pilot)) = self.reviewer_files(repo) else {
            return Ok(());
        };
        take_back_run(
            ReviewerFiles {
                root: &root,
                pilot: &pilot,
            },
            before,
        )
    }
    /// Whether the user turned `repo`'s Learning switch off.
    fn learning_off(&self, repo: &str) -> bool {
        self.reviewers.get(repo).is_some_and(|r| !r.learns)
    }
    /// Learns `lesson`'s comments again: they were marked learned when its
    /// run started, but what it learned was taken back. Not once Learning
    /// is off.
    fn relearn(&mut self, lesson: Lesson, cx: &mut Context<Self>) {
        if self.learning_off(&lesson.repo) {
            return;
        }
        if let Some(pilot) = self.roster.reviewer(&lesson.repo).map(|p| p.id.clone()) {
            if let Some(pilot) = self.roster.get_mut(&pilot) {
                for comment in &lesson.comments {
                    pilot.unlearn_comment(&lesson.key(comment));
                }
            }
            self.save(cx);
        }
        self.learn(lesson, cx);
    }
    /// The Shell settled (or failed to settle) `repo`'s last learning run:
    /// the lessons held meanwhile start.
    pub(crate) fn learning_settled(&mut self, repo: &str, cx: &mut Context<Self>) {
        if let Some(pending) = self.learn_queue.settles.remove(repo) {
            let key = format!("{repo}#{}", pending.learned.number);
            self.learn_queue.tries.remove(&key);
        }
        self.start_held(repo, cx);
    }
    /// Starts what was held for `repo`, if its reviewer is free: the first
    /// lesson starts a run, and the rest are held again behind it.
    fn start_held(&mut self, repo: &str, cx: &mut Context<Self>) {
        if self.reviewer_busy(repo) {
            return;
        }
        // Learning turned off since they were held: they go with it.
        if self.learning_off(repo) {
            self.learn_queue.held.remove(repo);
            return;
        }
        for lesson in self.learn_queue.held.remove(repo).unwrap_or_default() {
            self.learn(lesson, cx);
        }
    }
    /// What a review of `repo` should read while a learning run is going
    /// or unsettled: the topic now without that run's lines, so the user's
    /// own forgets still hold. Unreadable, the snapshot from before the run
    /// without the rules the user forgot since. `None`: no run, read the
    /// topic as it is.
    pub(crate) fn vetted_rules(&self, repo: &str) -> Option<String> {
        use gespan_core::automations::review_learning::{
            SignalState, rule_key, undo_run, without_source,
        };
        let pending = self.learn_queue.settles.get(repo).map(|p| &p.before);
        let running = self.learning.values().find(|run| run.repo == repo);
        let before = pending.or(running.map(|run| &run.before))?;
        let topic = self.reviewer_files(repo).map(|(root, pilot)| {
            gespan_core::pilot::memory::read(&root, &pilot, Some(REVIEW_TOPIC))
        });
        if let Some(Ok(file)) = topic {
            return Some(undo_run(before, &file.text.unwrap_or_default()));
        }
        // Not knowing what the user forgot either: no rules, not stale ones.
        let Some(reviewer) = self.reviewers.get(repo) else {
            return Some(String::new());
        };
        let forgotten: Vec<String> = reviewer
            .learning
            .signals
            .iter()
            .filter(|s| matches!(s.state, SignalState::Forgotten | SignalState::Ignored))
            .map(|s| rule_key(&s.text))
            .collect();
        let kept = before.lines().filter(|line| {
            let key = rule_key(&without_source(&gespan_core::pilot::memory::fact(line)));
            !forgotten.contains(&key)
        });
        Some(kept.map(|line| format!("{line}\n")).collect())
    }
    /// Whether `repo`'s reviewer is learning: a run starting, going, or
    /// waiting to be settled.
    pub(crate) fn reviewer_busy(&self, repo: &str) -> bool {
        let keys = format!("{repo}#");
        self.learning.values().any(|run| run.repo == repo)
            || self.learn_queue.settles.contains_key(repo)
            || self
                .learn_queue
                .pending
                .iter()
                .any(|key| key.starts_with(&keys))
    }
    /// Learning runs still going after a habit's time box are stopped.
    pub(super) fn check_learning_timeouts(&mut self, cx: &mut Context<Self>) {
        // Runs whose settle failed are tried again on the same clock, and
        // lessons held behind a topic that couldn't be read start again.
        self.resettle_parked(false, cx);
        let held: Vec<String> = self.learn_queue.held.keys().cloned().collect();
        for repo in held {
            self.start_held(&repo, cx);
        }
        let now = now_ms();
        let late: Vec<i64> = self
            .learning
            .iter()
            .filter(|(_, r)| now.saturating_sub(r.started) > habits::TIMEOUT_MS)
            .map(|(&id, _)| id)
            .collect();
        for id in late {
            if let Some(run) = self.learning.remove(&id) {
                run.view.update(cx, |v, cx| v.pilot_stop(cx));
                // What it wrote before it was stopped is settled like any
                // other run's, so nothing skips the wait or History.
                if run.dispatched {
                    self.end_learning(id, run, cx);
                } else {
                    self.learn_queue.ended.insert(id);
                }
            }
        }
    }
}

/// Who may learn next. Kept for as long as the app runs.
#[derive(Default)]
pub(super) struct LearnQueue {
    /// Comments a learning run is starting for: marked learned only once it
    /// dispatches, so a run that fails to start is tried again.
    pub(super) pending: HashSet<String>,
    /// Lessons that came while their reviewer was learning, by repo. The
    /// inbox reads a comment once, so a lesson dropped here would be lost.
    pub(super) held: HashMap<String, Vec<Lesson>>,
    /// Each repo whose last learning run the Shell has yet to settle.
    pub(super) settles: HashMap<String, PendingSettle>,
    /// How many times each lesson (`repo#number`) failed to settle.
    pub(super) tries: HashMap<String, u32>,
    /// Sessions of learning runs that ended: still refused anything else.
    pub(super) ended: HashSet<i64>,
}

/// A learning run waiting to be settled.
pub(super) struct PendingSettle {
    /// The review topic as the run started.
    pub(super) before: String,
    /// Whose lesson it was, and its comments, to learn again on failure.
    pub(super) learned: Learned,
    pub(super) lesson: Lesson,
    /// When to ask the Shell again, once it couldn't settle the run; `None`
    /// while a settle is asked for.
    pub(super) retry_at: Option<u64>,
}

/// One run of a repo's code review, for its reviewer's Reviews tab.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReviewRunRow {
    /// The pull request it reviewed, as the run named it.
    pub title: String,
    /// `queued`, `running`, `succeeded`, `failed` and so on.
    pub status: String,
    /// When it started (or was queued), in ms.
    pub at: i64,
    /// The session it ran in, once it has one.
    pub session: Option<String>,
    /// That session's handle here, so the Reviews tab opens it in place.
    pub native: Option<i64>,
}

impl ReviewRunRow {
    pub(crate) fn of(run: &gespan_core::automations::AutomationRun) -> Self {
        Self {
            title: run
                .event_title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| "Review".into()),
            status: run.status.replace('_', " "),
            at: run.started_at.unwrap_or(run.created_at),
            session: run.session_id.clone(),
            native: None,
        }
    }
}

/// What the Shell read of one reviewed repo, for its reviewer's tabs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ReviewerState {
    /// Its review runs, newest first.
    pub runs: Vec<ReviewRunRow>,
    /// Its signals, rule strengths and History.
    pub learning: Learning,
    /// Whether it learns: the review automation's own switch, which
    /// Settings › Git › Code review shows too.
    pub learns: bool,
}

impl Pilots {
    /// What the Shell read of each reviewed repo.
    pub(crate) fn set_reviewers(
        &mut self,
        reviewers: HashMap<String, ReviewerState>,
        cx: &mut Context<Self>,
    ) {
        if self.reviewers != reviewers {
            self.reviewers = reviewers;
            cx.notify();
        }
    }
    /// For Settings' reviewer card: `repo`'s review runs since `since` (ms)
    /// and the rules its reviewer learned.
    pub(crate) fn reviewer_counts(&self, repo: &str, since: i64) -> (usize, usize) {
        let runs = self
            .reviewers
            .get(repo)
            .map_or(0, |r| r.runs.iter().filter(|run| run.at >= since).count());
        let rules = self
            .roster
            .reviewer(repo)
            .map_or(0, |pilot| self.learned(pilot).len());
        (runs, rules)
    }
    /// What the Shell last read of the repo `pilot` reviews.
    pub(super) fn reviewer_state(&self, pilot: &Pilot) -> Option<&ReviewerState> {
        self.reviewers.get(pilot.reviewed_repo()?)
    }
}
