//! A remote session's archive, rename, delete and load call its host. The
//! store stays free while that call is in flight, what others save meanwhile
//! survives it, and a host that refuses leaves the session as it was.
use super::*;
use gespan_core::store::{self as sessions, SessionPatch};
use gespan_core::tool_servers::{Access, Mount, is_open};
use std::sync::mpsc;

/// A host that holds the first `method` call until the test lets it answer
/// with `reply`; later calls are answered at once.
struct Held {
    host: Host,
    arrived: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
}
fn held(method: &'static str, reply: Value) -> Held {
    let (arrived_tx, arrived) = mpsc::channel();
    let (release, release_rx) = mpsc::channel::<()>();
    let mut first = true;
    let host = Host::new(move |request| {
        assert_eq!(request["method"], method);
        if std::mem::take(&mut first) {
            arrived_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(8)).unwrap();
        }
        Some(reply.clone())
    });
    Held {
        host,
        arrived,
        release,
    }
}
/// A host that refuses every call.
fn refusing() -> Host {
    Host::new(|_| Some(json!({"error": {"code": -32000, "message": "refused"}})))
}
/// A session the host owns, with tool access open.
fn hosted(store: &Database) -> i64 {
    let mut binding = binding(store);
    binding.session_id = Some("host-session".into());
    locked(store)
        .unwrap()
        .save_remote_session(&binding)
        .unwrap();
    let id = binding.summary.id;
    let mount = Mount {
        session: id,
        ..Default::default()
    };
    assert!(Access::open(&mount).is_some() && is_open(id));
    id
}
/// Runs `change` on another thread, and while its host call is in flight
/// queues a prompt, as the composer does. Whether the store was free then,
/// and what `change` returned.
fn while_in_flight<T: Send + 'static>(
    held: Held,
    store: &Database,
    id: i64,
    change: impl FnOnce(Arc<Connections>) -> Result<T, String> + Send + 'static,
) -> (bool, T) {
    let client = held.host.client.clone();
    let worker = thread::spawn(move || change(client));
    held.arrived.recv_timeout(Duration::from_secs(8)).unwrap();
    let free = match store.try_lock() {
        Ok(store) => {
            let mut binding = store.remote_session(id).unwrap().unwrap();
            binding
                .outbox
                .push(json!({"type":"send","commandId":"queued","text":"keep me"}));
            store.save_remote_session(&binding).unwrap();
            true
        }
        Err(_) => false,
    };
    // Answer first, so a failing assertion never leaves the host waiting.
    held.release.send(()).unwrap();
    let result = worker.join().unwrap().unwrap();
    drop(held.host);
    (free, result)
}
fn saved(store: &Database, id: i64) -> RemoteSession {
    locked(store).unwrap().remote_session(id).unwrap().unwrap()
}

#[test]
fn the_store_is_free_while_a_remote_session_is_archived() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let host = held("sessions.update", json!({}));
    let (free, ()) = while_in_flight(host, &store, id, move |client| {
        sessions::archive(&db, move || Ok(client.clone()), id, true)
    });
    assert!(free, "the store was locked during the host call");
    let saved = saved(&store, id);
    assert_eq!(saved.outbox[0]["commandId"], "queued");
    assert!(saved.summary.archived);
    assert!(!is_open(id), "archiving ends the session's tool access");
}

#[test]
fn the_store_is_free_while_a_remote_session_is_renamed() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let host = held("sessions.update", json!({}));
    let (free, ()) = while_in_flight(host, &store, id, move |client| {
        let rename = SessionPatch::title("Renamed");
        sessions::patch(&db, move || Ok(client.clone()), id, &rename)
    });
    assert!(free, "the store was locked during the host call");
    let saved = saved(&store, id);
    assert_eq!(saved.outbox[0]["commandId"], "queued");
    assert_eq!(saved.summary.title, "Renamed");
    assert!(is_open(id), "a rename keeps tool access");
}

#[test]
fn the_store_is_free_while_a_remote_session_is_deleted() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let host = held("sessions.delete", json!({}));
    let (free, ()) = while_in_flight(host, &store, id, move |client| {
        sessions::delete(&db, move || Ok(client.clone()), id)
    });
    assert!(free, "the store was locked during the host call");
    assert!(
        locked(&store)
            .unwrap()
            .remote_session(id)
            .unwrap()
            .is_none()
    );
    assert!(!is_open(id), "deleting ends the session's tool access");
}

#[test]
fn the_store_is_free_while_a_remote_transcript_loads() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let host = held(
        "sessions.sync",
        json!({"kind": "snapshot", "value": snapshot("idle", 1)}),
    );
    let (free, history) = while_in_flight(host, &store, id, move |client| {
        sessions::load(&db, move || Ok(client.clone()), id)
    });
    assert!(free, "the store was locked during the host call");
    assert!(
        history
            .rows
            .iter()
            .any(|row| row.text == "Original message"),
        "{:?}",
        history.rows
    );
}

#[test]
fn a_host_that_refuses_leaves_the_session_as_it_was() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let host = refusing();
    let client = host.client.clone();
    let connect = move || Ok(client.clone());
    assert!(sessions::archive(&store, &connect, id, true).is_err());
    assert!(!saved(&store, id).summary.archived);
    assert!(is_open(id), "a refused archive keeps tool access");
    let rename = SessionPatch::title("Renamed");
    assert!(sessions::patch(&store, &connect, id, &rename).is_err());
    assert_ne!(saved(&store, id).summary.title, "Renamed");
    assert!(sessions::delete(&store, &connect, id).is_err());
    assert!(
        locked(&store)
            .unwrap()
            .remote_session(id)
            .unwrap()
            .is_some()
    );
    assert!(is_open(id), "a refused delete keeps tool access");
}

#[test]
fn pinning_a_mixed_selection_sends_only_the_remote_session_to_its_host() {
    let dir = Directory::new();
    let store = dir.store();
    let remote = hosted(&store);
    let local = locked(&store).unwrap().create("codex", "/p").unwrap().id;
    let (sent_tx, sent) = mpsc::channel();
    let host = Host::new(move |request| {
        sent_tx.send(request.clone()).unwrap();
        Some(json!({}))
    });
    let client = host.client.clone();
    sessions::pin(&store, move || Ok(client.clone()), &[local, remote], true).unwrap();
    let requests: Vec<Value> = sent.try_iter().collect();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_eq!(requests[0]["method"], "sessions.update");
    let params = &requests[0]["params"];
    assert_eq!(
        (params["sessionId"].clone(), params["pinned"].clone()),
        (json!("host-session"), json!(true))
    );
    let listed = locked(&store).unwrap().sessions().unwrap();
    assert!(
        listed
            .iter()
            .filter(|s| [local, remote].contains(&s.id))
            .all(|s| s.pinned)
    );
    assert!(saved(&store, remote).summary.pinned);
}

/// Runs `change` against a held host, and while the host call is in flight
/// breaks the store (a thread panics holding it), so the local part of the
/// change fails after the host accepted it. What `change` returned.
fn store_breaks_mid_call(
    held: Held,
    store: &Database,
    change: impl FnOnce(Arc<Connections>) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let client = held.host.client.clone();
    let worker = thread::spawn(move || change(client));
    held.arrived.recv_timeout(Duration::from_secs(8)).unwrap();
    let broken = store.clone();
    let _ = thread::spawn(move || {
        let _held = broken.lock().unwrap();
        panic!("the store breaks while the host call is in flight");
    })
    .join();
    held.release.send(()).unwrap();
    let result = worker.join().unwrap();
    drop(held.host);
    result
}

#[test]
fn a_failed_local_archive_still_ends_tool_access() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let host = held("sessions.update", json!({}));
    let result = store_breaks_mid_call(host, &store, move |client| {
        sessions::archive(&db, move || Ok(client.clone()), id, true)
    });
    assert!(result.is_err(), "the local write failed: {result:?}");
    assert!(!is_open(id), "the host archived it, so access ends anyway");
}

#[test]
fn a_failed_local_removal_still_ends_tool_access() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let host = held("sessions.delete", json!({}));
    let result = store_breaks_mid_call(host, &store, move |client| {
        sessions::delete(&db, move || Ok(client.clone()), id)
    });
    assert!(result.is_err(), "the local removal failed: {result:?}");
    assert!(!is_open(id), "the host deleted it, so access ends anyway");
}

#[test]
fn the_locked_setters_never_call_a_host() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let store = locked(&store).unwrap();
    for refused in [
        store.title(id, "Renamed"),
        store.set_pinned(&[id], true),
        store.set_work_item(id, None),
    ] {
        let error = refused.unwrap_err();
        assert!(error.contains("store::patch"), "{error}");
    }
    assert_ne!(
        store.remote_session(id).unwrap().unwrap().summary.title,
        "Renamed"
    );
}
