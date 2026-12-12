//! Moves board cards as native session turns start and finish. One app-wide
//! `LinkedTurns` keeps turn keys alive across conversation views; the card
//! moves run on a background thread so a board failure never touches a turn.
use crate::{
    pilots::Pilots,
    runtime::{Database, locked},
};
use gespan_core::{
    board::{
        Service,
        auto_move::{LinkedWorkEvent, on_linked_work},
        linked_turns::{LinkedCall, LinkedTurns, turn_pilot_id},
    },
    pilot::Roster,
};
use gpui::{App, Global, WeakEntity};
use std::{
    collections::{BTreeSet, VecDeque},
    path::PathBuf,
};

/// How many settled turns `BoardTurns` remembers for boards that look late.
const SETTLE_LOG: usize = 64;

/// One write the board worker makes, in queue order.
pub(crate) enum BoardJob {
    /// An auto-move event for every card linked to the work.
    Event(LinkedCall),
    /// A completed turn's reply, as one agent comment on each card linked to
    /// the session whose board has write-back on (the store checks that).
    WriteBack { session_key: String, reply: String },
    /// The session started waiting on the user: `needs_input` on its cards.
    /// `first_in_run` marks the first wait this app run has seen, which may
    /// be a wait restored at start that the cards already recorded.
    NeedsInput {
        session_key: String,
        first_in_run: bool,
    },
}

pub(crate) struct BoardTurns {
    turns: LinkedTurns,
    /// One worker applies batches in order, so a turn's "started" always
    /// lands before its "completed" or "failed".
    queue: async_channel::Sender<Vec<BoardJob>>,
    pilots: Option<WeakEntity<Pilots>>,
    /// Session keys waiting on the user (an approval or a question).
    waiting: BTreeSet<String>,
    /// Session keys that have waited at least once this app run.
    waited: BTreeSet<String>,
    /// The newest settled turns as (sequence, session key), oldest first, so
    /// a board refreshes link status only for sessions linked to its cards.
    settles: VecDeque<(u64, String)>,
    settle_seq: u64,
    /// PR events already sent this run, as (PR url, event), so a refresh
    /// that sees the same state again writes nothing. The store also fires
    /// each at most once per card.
    pr_events: BTreeSet<(String, &'static str)>,
    /// Pilots as `(id, name)` for tests, which have no live roster.
    #[cfg(test)]
    pub(crate) test_pilots: Option<Vec<(String, String)>>,
}
impl Global for BoardTurns {}

/// Start moving cards with turns, against the board tables at `db_path`.
pub(crate) fn install(db_path: PathBuf, pilots: Option<WeakEntity<Pilots>>, cx: &mut App) {
    let (queue, batches) = async_channel::unbounded::<Vec<BoardJob>>();
    cx.background_executor()
        .spawn(async move {
            let mut service = None;
            while let Ok(calls) = batches.recv().await {
                if service.is_none() {
                    match Service::open(&db_path) {
                        Ok(opened) => service = Some(opened),
                        Err(error) => {
                            tracing::warn!(%error, "board unavailable");
                            continue;
                        }
                    }
                }
                let Some(service) = service.as_mut() else {
                    continue;
                };
                for job in calls {
                    match job {
                        BoardJob::Event((kind, id, event)) => {
                            if let Err(error) = on_linked_work(service, kind, &id, event) {
                                tracing::warn!(%error, ?kind, %id, "moving board cards failed");
                            }
                        }
                        BoardJob::WriteBack { session_key, reply } => {
                            if let Err(error) = service.write_back(&session_key, &reply) {
                                tracing::warn!(%error, "writing the turn back to its cards failed");
                            }
                        }
                        BoardJob::NeedsInput {
                            session_key,
                            first_in_run,
                        } => {
                            if first_in_run && cards_already_wait(service, &session_key) {
                                continue;
                            }
                            let event = LinkedWorkEvent::NeedsInput;
                            if let Err(error) =
                                on_linked_work(service, "session", &session_key, event)
                            {
                                tracing::warn!(%error, "moving board cards failed");
                            }
                        }
                    }
                }
            }
        })
        .detach();
    cx.set_global(BoardTurns {
        turns: LinkedTurns::default(),
        queue,
        pilots,
        waiting: BTreeSet::new(),
        waited: BTreeSet::new(),
        settles: VecDeque::new(),
        settle_seq: 0,
        pr_events: BTreeSet::new(),
        #[cfg(test)]
        test_pilots: None,
    });
}

/// The links whose work runs now, as `Service::running_cards` takes them:
/// every session with an open turn, the Pilot behind it, and every session
/// waiting on the user. A waiting session still counts as running for the
/// `linked: running` filter (ruling C5-m); its chip says "waiting".
pub(crate) fn running_links(cx: &App) -> Vec<(String, String)> {
    let Some(board) = cx.try_global::<BoardTurns>() else {
        return Vec::new();
    };
    let mut links = board.turns.open_links();
    links.extend(
        board
            .waiting
            .iter()
            .map(|key| ("session".to_string(), key.clone())),
    );
    links.sort();
    links.dedup();
    links
}

/// Session keys whose turn waits on the user.
pub(crate) fn waiting_sessions(cx: &App) -> BTreeSet<String> {
    cx.try_global::<BoardTurns>()
        .map(|board| board.waiting.clone())
        .unwrap_or_default()
}

/// Record whether a session waits on the user. Only a change notifies the
/// boards; starting to wait is the cards' `needs_input` event.
pub(crate) fn set_waiting(store: &Database, session: i64, waiting: bool, cx: &mut App) {
    let Some(board) = cx.try_global::<BoardTurns>() else {
        return;
    };
    let Some(key) = session_key(store, session) else {
        return;
    };
    if board.waiting.contains(&key) == waiting {
        return;
    }
    let board = cx.global_mut::<BoardTurns>();
    if waiting {
        board.waiting.insert(key.clone());
        let first_in_run = board.waited.insert(key.clone());
        dispatch(
            vec![BoardJob::NeedsInput {
                session_key: key,
                first_in_run,
            }],
            cx,
        );
    } else {
        board.waiting.remove(&key);
    }
}

/// Whether every card linked to the session already has `needs_input` as its
/// newest run event: a wait restored at app start that the cards recorded in
/// an earlier run. The event applies to all of the session's cards at once,
/// so one card that ran since (or a read that fails) writes it for all.
fn cards_already_wait(service: &mut Service, session_key: &str) -> bool {
    let Ok(cards) = service.cards_for_link("session", session_key) else {
        return false;
    };
    let boards: BTreeSet<String> = cards.iter().map(|card| card.board_id.clone()).collect();
    let mut latest = std::collections::HashMap::new();
    for board in boards {
        match service.latest_run_events(&board) {
            Ok(events) => latest.extend(events),
            Err(_) => return false,
        }
    }
    !cards.is_empty()
        && cards.iter().all(|card| {
            latest
                .get(&card.id)
                .is_some_and(|kind| kind == "needs_input")
        })
}

/// A link-status refresh saw a linked PR open or merged: the cards linked to
/// it get `pr_opened` or `pr_merged`, once.
pub(crate) fn pr_seen(url: &str, event: LinkedWorkEvent, cx: &mut App) {
    if !matches!(event, LinkedWorkEvent::PrOpened | LinkedWorkEvent::PrMerged)
        || !cx.has_global::<BoardTurns>()
    {
        return;
    }
    let board = cx.global_mut::<BoardTurns>();
    if !board.pr_events.insert((url.to_string(), event.as_str())) {
        return;
    }
    dispatch(vec![BoardJob::Event(("pr", url.to_string(), event))], cx);
}

/// The session keys whose turns settled after sequence `seen`, and the
/// newest sequence. A board that fell more than `SETTLE_LOG` settles behind
/// gets every remembered one.
pub(crate) fn settled_since(seen: u64, cx: &App) -> (u64, Vec<String>) {
    let Some(board) = cx.try_global::<BoardTurns>() else {
        return (seen, Vec::new());
    };
    let keys = board
        .settles
        .iter()
        .filter(|(seq, _)| *seq > seen)
        .map(|(_, key)| key.clone())
        .collect();
    (board.settle_seq, keys)
}

/// The newest settle sequence, so a board starts from now.
pub(crate) fn settle_seq(cx: &App) -> u64 {
    cx.try_global::<BoardTurns>()
        .map_or(0, |board| board.settle_seq)
}

/// The Pilot a session's turn counts for: its own chat, a habit run, or a
/// session the Pilot launched.
pub(crate) fn turn_pilot(roster: &Roster, session: i64) -> Option<String> {
    let own = roster.of_session(session).map(|p| p.id.as_str());
    let habit = roster
        .pilots
        .iter()
        .find(|p| p.habit_sessions.contains(&session))
        .map(|p| p.id.as_str());
    let launcher = roster
        .pilots
        .iter()
        .find(|p| p.launches.iter().any(|l| l.session_id == session))
        .map(|p| p.id.as_str());
    turn_pilot_id(own, habit, launcher)
}

/// The Pilot behind a session, from the app's live roster.
pub(crate) fn pilot_of_session(session: i64, cx: &App) -> Option<String> {
    let pilots = cx.try_global::<BoardTurns>()?.pilots.as_ref()?.upgrade()?;
    turn_pilot(&pilots.read(cx).roster, session)
}

/// Every Pilot as `(id, name)`, for linking cards and naming link chips.
pub(crate) fn pilots(cx: &App) -> Vec<(String, String)> {
    pilot_roster(cx).unwrap_or_default()
}

/// Every Pilot as `(id, name)`, or `None` when there is no roster to read.
pub(crate) fn pilot_roster(cx: &App) -> Option<Vec<(String, String)>> {
    #[cfg(test)]
    if let Some(pilots) = cx
        .try_global::<BoardTurns>()
        .and_then(|board| board.test_pilots.clone())
    {
        return Some(pilots);
    }
    let pilots = cx
        .try_global::<BoardTurns>()
        .and_then(|board| board.pilots.as_ref()?.upgrade())?;
    Some(
        pilots
            .read(cx)
            .roster
            .pilots
            .iter()
            .map(|pilot| (pilot.id.clone(), pilot.name.clone()))
            .collect(),
    )
}

/// A session's turn began: record it for the Pilot behind the session. Pilot
/// chats start turns from inside a `Pilots` update, and finding the Pilot reads
/// the roster, so this waits until the current update has finished.
pub(crate) fn turn_began(store: Database, session: i64, turn: u64, cx: &mut App) {
    cx.defer(move |cx| {
        let pilot = pilot_of_session(session, cx);
        turn_started(&store, session, pilot, turn, cx);
    });
}

/// One board store kept for reads made while building a view or menu, so a
/// build opens none. It reopens when the database path changes, and after a
/// failed read so a broken connection is never kept.
#[derive(Default)]
pub(crate) struct CachedService {
    slot: std::cell::RefCell<Option<(PathBuf, Service)>>,
    opens: std::cell::Cell<usize>,
}

impl CachedService {
    pub(crate) fn read<T>(
        &self,
        path: &std::path::Path,
        read: impl FnOnce(&mut Service) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut slot = self.slot.borrow_mut();
        if slot.as_ref().is_none_or(|(open, _)| open != path) {
            *slot = None;
            self.opens.set(self.opens.get() + 1);
            *slot = Some((path.to_path_buf(), Service::open(path)?));
        }
        let Some((_, service)) = slot.as_mut() else {
            unreachable!("opened above")
        };
        let result = read(service);
        if result.is_err() {
            *slot = None;
        }
        result
    }

    /// How many times a board store was opened.
    #[cfg(test)]
    pub(crate) fn opens(&self) -> usize {
        self.opens.get()
    }
}

/// The session's own "Agent may change ticket status" choice: `Some(on)`,
/// or `None` to follow its boards. An error when the board store can't be
/// opened or the setting can't be read, so the menu never shows a failed
/// read as following the boards. Reads through `boards`, the caller's kept
/// board store.
pub(crate) fn status_setting(
    store: &Database,
    session: i64,
    boards: &CachedService,
) -> Result<Option<bool>, String> {
    let key = session_key(store, session).ok_or("Session no longer exists")?;
    let path = locked(store)?.database_path().to_path_buf();
    boards.read(&path, |service| service.session_status_setting(&key))
}

/// Saves the session's choice (`None`: follow the boards) and tells its
/// running turn, so the turn's status permission follows at once.
pub(crate) fn set_status_setting(
    store: &gespan_core::store::Store,
    session: i64,
    may_change: Option<bool>,
) -> Result<(), String> {
    let key = store.persisted_session_id(session)?;
    Service::open(store.database_path())?.set_session_status_setting(&key, may_change)?;
    crate::runtime::ticket_scope::changed(Some(session));
    Ok(())
}

/// The key the board store knows a session by: its persisted id, or
/// `remote:{env}:{session}` for a remote session (ruling C5-d).
pub(crate) fn session_key(store: &Database, session: i64) -> Option<String> {
    locked(store).ok()?.persisted_session_id(session).ok()
}

pub(crate) fn turn_started(
    store: &Database,
    session: i64,
    pilot: Option<String>,
    turn: u64,
    cx: &mut App,
) {
    if !cx.has_global::<BoardTurns>() {
        return;
    }
    let Some(key) = session_key(store, session) else {
        return;
    };
    let calls = cx
        .global_mut::<BoardTurns>()
        .turns
        .started(&key, turn, pilot);
    dispatch(events(calls), cx);
}

/// A finished turn: `stopped` when the user stopped it, else `ok` when it
/// ended without an error. A completed turn's `reply` is written back to
/// its cards, once: a turn that settles again finds itself closed.
pub(crate) fn turn_settled(
    store: &Database,
    session: i64,
    turn: u64,
    stopped: bool,
    ok: bool,
    reply: Option<String>,
    cx: &mut App,
) {
    if !cx.has_global::<BoardTurns>() {
        return;
    }
    let Some(key) = session_key(store, session) else {
        return;
    };
    let board = cx.global_mut::<BoardTurns>();
    let calls = if stopped {
        board.turns.cancelled(&key, turn);
        Vec::new()
    } else {
        board.turns.settled(&key, turn, ok)
    };
    let write_back = (ok && !stopped && !calls.is_empty())
        .then_some(reply)
        .flatten()
        .filter(|reply| !reply.trim().is_empty())
        .map(|reply| BoardJob::WriteBack {
            session_key: key.clone(),
            reply,
        });
    let mut jobs = events(calls);
    jobs.extend(write_back);
    // A finished turn may also have answered what it was waiting on.
    board.waiting.remove(&key);
    board.settle_seq += 1;
    board.settles.push_back((board.settle_seq, key));
    while board.settles.len() > SETTLE_LOG {
        board.settles.pop_front();
    }
    dispatch(jobs, cx);
}

/// What one runtime update says about a local turn, for the Board.
pub(crate) struct TurnUpdate {
    pub finished: bool,
    /// The user asked the turn to stop.
    pub stopping: bool,
    /// How the turn ended (final update only).
    pub outcome: Option<crate::runtime::outcome::TurnOutcome>,
    /// The update carries transcript rows, so the prompt was taken.
    pub has_rows: bool,
    /// A completed turn's last assistant or plan block (final update only).
    pub reply: Option<String>,
}

/// One local turn's life on the Board, fed every runtime update the
/// conversation applies. The Board turn starts on the first update that
/// shows the prompt was taken, so a rejected preflight never moves a card,
/// and a view that goes away mid-turn closes its turn like a stop.
#[derive(Default)]
pub(crate) struct TurnTracker {
    began: bool,
    settled: bool,
}

impl TurnTracker {
    pub(crate) fn observe(
        &mut self,
        store: &Database,
        session: i64,
        turn: u64,
        update: TurnUpdate,
        cx: &mut App,
    ) {
        if self.settled {
            return;
        }
        if !self.began {
            // A final update first means nothing ran: the runtime rejected
            // the prompt, or the user stopped it before it started.
            let succeeded = update.outcome.as_ref().is_some_and(|o| o.succeeded());
            if update.finished && (update.stopping || !(update.has_rows || succeeded)) {
                self.settled = true;
                return;
            }
            self.began = true;
            turn_began(store.clone(), session, turn, cx);
        }
        if update.finished {
            use crate::runtime::outcome::TurnOutcome;
            // A held turn settles like a stop: it did not fail.
            let (cancelled, ok) = match update.outcome {
                Some(TurnOutcome::Succeeded) => (update.stopping, true),
                Some(TurnOutcome::Stopped | TurnOutcome::Held) => (true, false),
                Some(TurnOutcome::Failed(_) | TurnOutcome::Rejected(_)) | None => {
                    (update.stopping, false)
                }
            };
            self.settle(store, session, turn, (cancelled, ok), update.reply, cx);
        }
    }

    /// The conversation stopped reading updates before the final one.
    pub(crate) fn abandon(&mut self, store: &Database, session: i64, turn: u64, cx: &mut App) {
        if self.began && !self.settled {
            self.settle(store, session, turn, (true, false), None, cx);
        }
    }

    fn settle(
        &mut self,
        store: &Database,
        session: i64,
        turn: u64,
        (stopped, ok): (bool, bool),
        reply: Option<String>,
        cx: &mut App,
    ) {
        self.settled = true;
        let store = store.clone();
        // Deferred like `turn_began`, so a turn's start is always queued first.
        cx.defer(move |cx| turn_settled(&store, session, turn, stopped, ok, reply, cx));
    }
}

fn events(calls: Vec<LinkedCall>) -> Vec<BoardJob> {
    calls.into_iter().map(BoardJob::Event).collect()
}

fn dispatch(calls: Vec<BoardJob>, cx: &mut App) {
    if !calls.is_empty() {
        let _ = cx.global::<BoardTurns>().queue.try_send(calls);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::{
        board::Service,
        pilot::{Launch, Roster},
        store::Store,
    };
    use gpui::TestAppContext;
    use std::{
        path::Path,
        sync::{Arc, Mutex},
    };

    struct Setup {
        store: Database,
        db: PathBuf,
        session: i64,
        card: String,
        board: String,
        _dir: TempDir,
    }

    struct TempDir(PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn setup(cx: &mut TestAppContext, link: Option<(&str, &str)>) -> Setup {
        let dir = tempfile::Builder::new()
            .prefix("gespan-board-turns-")
            .tempdir()
            .unwrap()
            .keep();
        let db = dir.join("gespan.db");
        let store = Store::open_gespan(Path::new(":memory:")).unwrap();
        let session = store.create("codex", "/work").unwrap().id;
        let persisted = store.persisted_session_id(session).unwrap();
        let store: Database = Arc::new(Mutex::new(store));
        let mut service = Service::open(&db).unwrap();
        let board = service.create("Work").unwrap();
        let backlog = service.get(&board.id).unwrap().columns[0].id.clone();
        let card = service.card_create(&backlog, "Linked", "").unwrap();
        let (kind, id) = link.unwrap_or(("session", persisted.as_str()));
        service.card_link(&card.id, Some(kind), Some(id)).unwrap();
        let path = db.clone();
        cx.update(|cx| install(path, None, cx));
        Setup {
            store,
            db,
            session,
            card: card.id,
            board: board.id,
            _dir: TempDir(dir),
        }
    }

    fn state(s: &Setup) -> (String, Vec<String>) {
        let mut service = Service::open(&s.db).unwrap();
        let detail = service.get(&s.board).unwrap();
        let card = detail.cards.iter().find(|c| c.id == s.card).unwrap();
        let column = detail
            .columns
            .iter()
            .find(|c| c.id == card.column_id)
            .unwrap()
            .name
            .clone();
        let kinds = service
            .activity(&s.board, Some(&s.card), 20)
            .unwrap()
            .into_iter()
            .map(|row| row.kind)
            .filter(|kind| kind != "created" && kind != "linked")
            .collect();
        (column, kinds)
    }

    #[gpui::test]
    fn a_linked_session_turn_moves_its_card_to_doing_then_review(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        cx.update(|cx| turn_started(&s.store, s.session, None, 1, cx));
        cx.run_until_parked();
        assert_eq!(state(&s).0, "In Progress");
        cx.update(|cx| turn_settled(&s.store, s.session, 1, false, true, None, cx));
        cx.run_until_parked();
        let (column, kinds) = state(&s);
        assert_eq!(column, "Review");
        assert_eq!(kinds, ["completed", "moved", "started", "moved"]);
    }

    #[gpui::test]
    fn an_error_finish_logs_failed_and_the_card_stays(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        cx.update(|cx| turn_started(&s.store, s.session, None, 1, cx));
        cx.update(|cx| turn_settled(&s.store, s.session, 1, false, false, None, cx));
        cx.run_until_parked();
        let (column, kinds) = state(&s);
        assert_eq!(column, "In Progress");
        assert_eq!(kinds[0], "failed");
    }

    #[gpui::test]
    fn a_stopped_turn_logs_only_started(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        cx.update(|cx| turn_started(&s.store, s.session, None, 1, cx));
        cx.update(|cx| turn_settled(&s.store, s.session, 1, true, false, None, cx));
        cx.run_until_parked();
        let (column, kinds) = state(&s);
        assert_eq!(column, "In Progress");
        assert_eq!(kinds, ["started", "moved"]);
    }

    #[gpui::test]
    fn a_held_turn_settles_like_a_stop(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        let mut tracker = TurnTracker::default();
        observe(cx, &s, &mut tracker, update(false, false, true));
        let held = TurnUpdate {
            outcome: Some(crate::runtime::outcome::TurnOutcome::Held),
            ..update(true, false, true)
        };
        observe(cx, &s, &mut tracker, held);
        // Not done and not failed: only that it started.
        assert_eq!(
            state(&s),
            (
                "In Progress".to_string(),
                vec!["started".into(), "moved".into()]
            )
        );
    }

    #[gpui::test]
    fn a_turn_for_a_pilot_also_moves_the_pilots_card(cx: &mut TestAppContext) {
        let s = setup(cx, Some(("pilot", "p-1")));
        cx.update(|cx| turn_started(&s.store, s.session, Some("p-1".into()), 1, cx));
        cx.run_until_parked();
        assert_eq!(state(&s).0, "In Progress");
    }

    #[gpui::test]
    fn without_the_board_installed_turns_change_nothing(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        cx.update(|cx| cx.remove_global::<BoardTurns>());
        cx.update(|cx| turn_started(&s.store, s.session, None, 1, cx));
        cx.run_until_parked();
        assert_eq!(state(&s).0, "Backlog");
    }

    fn update(finished: bool, succeeded: bool, has_rows: bool) -> TurnUpdate {
        TurnUpdate {
            finished,
            stopping: false,
            outcome: finished.then(|| {
                if succeeded {
                    crate::runtime::outcome::TurnOutcome::Succeeded
                } else {
                    crate::runtime::outcome::TurnOutcome::Failed("failed".into())
                }
            }),
            has_rows,
            reply: None,
        }
    }

    fn observe(cx: &mut TestAppContext, s: &Setup, tracker: &mut TurnTracker, turn: TurnUpdate) {
        cx.update(|cx| tracker.observe(&s.store, s.session, 1, turn, cx));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_prompt_the_runtime_rejects_never_moves_its_card(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        let mut tracker = TurnTracker::default();
        // A rejected preflight's only update is a final one with no rows.
        observe(cx, &s, &mut tracker, update(true, false, false));
        assert_eq!(state(&s), ("Backlog".to_string(), Vec::<String>::new()));
    }

    #[gpui::test]
    fn a_tracked_turn_starts_on_its_first_update_and_settles_on_its_last(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        let mut tracker = TurnTracker::default();
        observe(cx, &s, &mut tracker, update(false, false, true));
        assert_eq!(state(&s).0, "In Progress");
        observe(cx, &s, &mut tracker, update(false, false, true));
        observe(cx, &s, &mut tracker, update(true, true, true));
        let (column, kinds) = state(&s);
        assert_eq!(column, "Review");
        assert_eq!(kinds, ["completed", "moved", "started", "moved"]);
    }

    #[gpui::test]
    fn a_turn_whose_only_update_is_a_failure_starts_then_fails(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        let mut tracker = TurnTracker::default();
        // A provider that fails to launch still took the prompt (its rows).
        observe(cx, &s, &mut tracker, update(true, false, true));
        let (column, kinds) = state(&s);
        assert_eq!(column, "In Progress");
        assert_eq!(kinds, ["failed", "started", "moved"]);
    }

    #[gpui::test]
    fn a_view_closed_mid_turn_frees_its_turn_for_the_next_view(cx: &mut TestAppContext) {
        let s = setup(cx, None);
        let mut closed = TurnTracker::default();
        observe(cx, &s, &mut closed, update(false, false, true));
        cx.update(|cx| closed.abandon(&s.store, s.session, 1, cx));
        cx.run_until_parked();
        assert_eq!(state(&s).1, ["started", "moved"], "closed like a stop");
        // A new view numbers its turns from 1 again; its turn still counts.
        let mut next = TurnTracker::default();
        observe(cx, &s, &mut next, update(false, false, true));
        observe(cx, &s, &mut next, update(true, true, true));
        let (column, kinds) = state(&s);
        assert_eq!(column, "Review");
        assert_eq!(kinds[0], "completed");
        let started = kinds.iter().filter(|kind| *kind == "started").count();
        assert_eq!(
            started, 2,
            "the second view's turn started afresh: {kinds:?}"
        );
    }

    fn roster_with(session: i64) -> (Roster, [String; 3]) {
        let mut roster = Roster::default();
        let ids = [0, 1, 2].map(|_| roster.create(vec!["/work".into()]).id.clone());
        roster.get_mut(&ids[0]).unwrap().session_id = Some(session);
        roster
            .get_mut(&ids[1])
            .unwrap()
            .habit_sessions
            .push(session);
        roster.get_mut(&ids[2]).unwrap().launches.push(Launch {
            session_id: session,
            cwd: "/work".into(),
            title: "Spawned".into(),
            harness: "codex".into(),
            model: None,
            origin_turn: 0,
            notify_on_complete: false,
            completed: false,
            dismissed: false,
        });
        (roster, ids)
    }

    #[test]
    fn a_sessions_pilot_is_its_own_chat_then_its_habit_then_its_launcher() {
        let (mut roster, [own, habit, launcher]) = roster_with(7);
        assert_eq!(turn_pilot(&roster, 7), Some(own.clone()));
        roster.get_mut(&own).unwrap().session_id = None;
        assert_eq!(turn_pilot(&roster, 7), Some(habit.clone()));
        roster.get_mut(&habit).unwrap().habit_sessions.clear();
        assert_eq!(turn_pilot(&roster, 7), Some(launcher));
        assert_eq!(turn_pilot(&roster, 8), None);
    }
}
