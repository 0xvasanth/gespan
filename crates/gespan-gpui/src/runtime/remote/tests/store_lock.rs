//! A remote session's archive, rename and delete call its host. The store
//! stays free while that call is in flight, and what others save meanwhile
//! survives it.
use super::*;
use gespan_core::store::{self as sessions, SessionPatch};
use gespan_core::tool_servers::{Access, Mount, is_open};
use std::sync::mpsc;

/// A host that holds `method` until the test lets it answer.
struct Held {
    host: Host,
    arrived: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
}
fn held(method: &'static str) -> Held {
    let (arrived_tx, arrived) = mpsc::channel();
    let (release, release_rx) = mpsc::channel::<()>();
    let host = Host::new(move |request| {
        assert_eq!(request["method"], method);
        arrived_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(8)).unwrap();
        Some(json!({}))
    });
    Held {
        host,
        arrived,
        release,
    }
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
/// queues a prompt, as the composer does. Whether the store was free then.
fn while_in_flight(
    held: Held,
    store: &Database,
    id: i64,
    change: impl FnOnce(Arc<Connections>) -> Result<(), String> + Send + 'static,
) -> bool {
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
    worker.join().unwrap().unwrap();
    drop(held.host);
    free
}
fn queued(store: &Database, id: i64) -> Vec<Value> {
    locked(store)
        .unwrap()
        .remote_session(id)
        .unwrap()
        .unwrap()
        .outbox
}

#[test]
fn the_store_is_free_while_a_remote_session_is_archived() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let free = while_in_flight(held("sessions.update"), &store, id, move |client| {
        sessions::archive(&db, || Ok(client), id, true)
    });
    assert!(free, "the store was locked during the host call");
    assert_eq!(queued(&store, id)[0]["commandId"], "queued");
    let saved = locked(&store).unwrap().remote_session(id).unwrap().unwrap();
    assert!(saved.summary.archived);
    assert!(!is_open(id), "archiving ends the session's tool access");
}

#[test]
fn the_store_is_free_while_a_remote_session_is_renamed() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let free = while_in_flight(held("sessions.update"), &store, id, move |client| {
        sessions::patch(&db, || Ok(client), id, &SessionPatch::title("Renamed"))
    });
    assert!(free, "the store was locked during the host call");
    assert_eq!(queued(&store, id)[0]["commandId"], "queued");
    let saved = locked(&store).unwrap().remote_session(id).unwrap().unwrap();
    assert_eq!(saved.summary.title, "Renamed");
    assert!(is_open(id), "a rename keeps tool access");
}

#[test]
fn the_store_is_free_while_a_remote_session_is_deleted() {
    let dir = Directory::new();
    let store = dir.store();
    let id = hosted(&store);
    let db = store.clone();
    let free = while_in_flight(held("sessions.delete"), &store, id, move |client| {
        sessions::delete(&db, || Ok(client), id)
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
