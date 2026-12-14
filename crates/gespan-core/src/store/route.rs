//! Session changes that may reach a remote host. A host call is a network
//! round trip, so it never runs with the store locked: each function locks to
//! find the session's [`Route`], unlocks to call the host, then locks again,
//! re-reads the session and applies only its own fields. Re-reading keeps
//! what others saved meanwhile, such as a prompt queued in the outbox.
//! Ending a session's tool and browser access also runs unlocked.
use super::{remote::RemoteSession, Store};
use crate::remote::{Connections, Machine};
use crate::session_groups::WorkItem;
use crate::transcript::Transcript;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};

/// Where a change to a session goes.
pub(crate) enum Route {
    /// A session saved on this computer.
    Local,
    /// A remote session the host has not created yet: only its binding here
    /// changes, and the queued create carries it to the host.
    Unsent,
    /// A session the host owns.
    Remote {
        session_id: String,
        environment: String,
        project_id: String,
    },
}

/// The host connections. Asked for only when a session is remote, so local
/// sessions work without them.
pub trait Connect: Fn() -> Result<Arc<Connections>, String> {}
impl<F: Fn() -> Result<Arc<Connections>, String>> Connect for F {}

/// The metadata fields one change sets; `None` leaves a field alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionPatch {
    pub title: Option<String>,
    pub archived: Option<bool>,
    pub pinned: Option<bool>,
    /// `Some(None)` unlinks the session's work item.
    pub work_item: Option<Option<WorkItem>>,
}

impl SessionPatch {
    pub fn title(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            ..Self::default()
        }
    }
    pub fn pinned(pinned: bool) -> Self {
        Self {
            pinned: Some(pinned),
            ..Self::default()
        }
    }
    pub fn work_item(item: Option<WorkItem>) -> Self {
        Self {
            work_item: Some(item),
            ..Self::default()
        }
    }
    fn archived(archived: bool) -> Self {
        Self {
            archived: Some(archived),
            ..Self::default()
        }
    }
    /// The host's `sessions.update` parameters, by their wire names.
    fn wire(&self) -> Value {
        let mut params = json!({});
        if let Some(title) = &self.title {
            params["title"] = json!(title);
        }
        if let Some(archived) = self.archived {
            params["archived"] = json!(archived);
        }
        if let Some(pinned) = self.pinned {
            params["pinned"] = json!(pinned);
        }
        if let Some(item) = &self.work_item {
            params["linkedWorkItem"] = json!(item);
        }
        params
    }
    fn apply(&self, remote: &mut RemoteSession) {
        let summary = &mut remote.summary;
        if let Some(title) = &self.title {
            summary.title.clone_from(title);
        }
        if let Some(archived) = self.archived {
            summary.archived = archived;
        }
        if let Some(pinned) = self.pinned {
            summary.pinned = pinned;
        }
        if let Some(item) = &self.work_item {
            summary.work_item.clone_from(item);
        }
    }
}

/// Archives or restores a session. Archiving ends its tool and browser
/// access once the store records it, so a turn starting meanwhile sees the
/// session archived; access ends even if that write fails.
pub fn archive(
    db: &Mutex<Store>,
    connect: impl Connect,
    id: i64,
    archived: bool,
) -> Result<(), String> {
    update(db, connect, id, &SessionPatch::archived(archived), || {
        if archived {
            end_access(id);
        }
    })
}

/// Pins or unpins sessions: the local ones in one write, each remote one
/// through its host.
pub fn pin(
    db: &Mutex<Store>,
    connect: impl Connect,
    ids: &[i64],
    pinned: bool,
) -> Result<(), String> {
    let local: Vec<i64> = {
        let store = lock(db)?;
        let is_local = |id: &&i64| matches!(store.route(**id), Ok(Route::Local));
        ids.iter().filter(is_local).copied().collect()
    };
    if !local.is_empty() {
        lock(db)?.shared_pins(&local, pinned)?;
    }
    for id in ids.iter().filter(|id| !local.contains(id)) {
        update(db, &connect, *id, &SessionPatch::pinned(pinned), || {})?;
    }
    Ok(())
}

/// Changes a session's title, pin or work item.
pub fn patch(
    db: &Mutex<Store>,
    connect: impl Connect,
    id: i64,
    patch: &SessionPatch,
) -> Result<(), String> {
    update(db, connect, id, patch, || {})
}

/// Deletes a session for good, on its host too, and ends its access.
pub fn delete(db: &Mutex<Store>, connect: impl Connect, id: i64) -> Result<(), String> {
    let route = lock(db)?.route(id)?;
    if let Route::Remote {
        session_id,
        environment,
        project_id,
    } = &route
    {
        let client = connect()?;
        let params = json!({"sessionId": session_id, "projectId": project_id});
        client.request(
            &machine(&client, environment)?.id,
            "sessions.delete",
            params,
        )?;
    }
    // The host let it go: its access ends even if the local copy stays.
    let removed = lock(db).and_then(|store| store.remove_session(id));
    end_access(id);
    removed
}

/// A session's transcript; a remote one is read from its host.
pub fn load(db: &Mutex<Store>, connect: impl Connect, id: i64) -> Result<Transcript, String> {
    // Its own statement, so the guard is gone before an arm locks again.
    let route = lock(db)?.route(id)?;
    let (session_id, environment) = match route {
        Route::Local => return lock(db)?.load(id),
        Route::Unsent => return Ok(Transcript::default()),
        Route::Remote {
            session_id,
            environment,
            ..
        } => (session_id, environment),
    };
    let client = connect()?;
    let mut snapshot =
        client.load_session(&machine(&client, &environment)?.id, &session_id, None)?;
    crate::remote::attachments::qualify_snapshot(&mut snapshot, &environment, &session_id);
    Store::project_remote_history(&snapshot).map(|(history, _)| history)
}

/// The host part of a change, then the store's part, then `after_write`
/// with the store unlocked, whether or not the write succeeded.
fn update(
    db: &Mutex<Store>,
    connect: impl Connect,
    id: i64,
    patch: &SessionPatch,
    after_write: impl FnOnce(),
) -> Result<(), String> {
    let route = lock(db)?.route(id)?;
    send(&route, connect, patch)?;
    let written = lock(db).and_then(|store| store.write_patch(id, &route, patch));
    after_write();
    written
}

fn send(route: &Route, connect: impl Connect, patch: &SessionPatch) -> Result<(), String> {
    let Route::Remote {
        session_id,
        environment,
        project_id,
    } = route
    else {
        return Ok(());
    };
    let client = connect()?;
    let mut params = patch.wire();
    params["sessionId"] = json!(session_id);
    params["projectId"] = json!(project_id);
    client.request(
        &machine(&client, environment)?.id,
        "sessions.update",
        params,
    )?;
    Ok(())
}

pub(super) fn machine(client: &Connections, environment: &str) -> Result<Machine, String> {
    client
        .list()?
        .into_iter()
        .find(|machine| machine.environment_id == environment)
        .ok_or_else(|| {
            "Machine is no longer connected. Reconnect in Settings → Connections.".into()
        })
}

pub(super) fn end_access(id: i64) {
    crate::tool_servers::revoke(id);
    crate::browser::session_deleted(id);
}

fn lock(db: &Mutex<Store>) -> Result<MutexGuard<'_, Store>, String> {
    db.lock().map_err(|_| "Session store is unavailable".into())
}

impl Store {
    pub(crate) fn route(&self, id: i64) -> Result<Route, String> {
        Ok(match self.remote_session(id)? {
            None => Route::Local,
            Some(RemoteSession {
                session_id: None, ..
            }) => Route::Unsent,
            Some(RemoteSession {
                session_id: Some(session_id),
                project,
                ..
            }) => Route::Remote {
                session_id,
                environment: project.environment_id,
                project_id: project.project_id,
            },
        })
    }
    /// The store's part of a change the host (if any) has accepted. A remote
    /// session is read again, so only the patch's fields change.
    fn write_patch(&self, id: i64, route: &Route, patch: &SessionPatch) -> Result<(), String> {
        if let Route::Local = route {
            return self.patch_local(id, patch);
        }
        let mut remote = self
            .remote_session(id)?
            .ok_or("Remote session no longer exists")?;
        patch.apply(&mut remote);
        self.save_remote_session(&remote)
    }
    fn patch_local(&self, id: i64, patch: &SessionPatch) -> Result<(), String> {
        let mut fields = Vec::new();
        if let Some(title) = &patch.title {
            fields.push(("title", json!(title)));
        }
        if let Some(archived) = patch.archived {
            fields.push(("archived", json!(archived)));
        }
        if let Some(item) = &patch.work_item {
            let encoded = item.as_ref().map(super::shared::encode).transpose()?;
            fields.push(("linked_work_item_json", json!(encoded)));
        }
        if !fields.is_empty() {
            self.shared_patch(id, &fields)?;
        }
        match patch.pinned {
            Some(pinned) => self.shared_pins(&[id], pinned),
            None => Ok(()),
        }
    }
    /// [`patch`] for a caller that holds the store, which must never wait on
    /// a host: a local or not-yet-sent session only. A host-owned one is
    /// refused, since its host must accept the change first.
    pub(super) fn patch_locked(&self, id: i64, patch: &SessionPatch) -> Result<(), String> {
        let route = self.route(id)?;
        if matches!(route, Route::Remote { .. }) {
            return Err("A host-owned session changes through store::patch".into());
        }
        self.write_patch(id, &route, patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::Row;

    /// Local sessions never ask for connections, and nothing here locks the
    /// store twice on one thread (a held guard would hang the test).
    #[test]
    fn local_sessions_change_and_load_without_connections() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("native.db")).unwrap();
        let (a, b) = (
            store.create("codex", "/p").unwrap().id,
            store.create("codex", "/p").unwrap().id,
        );
        let rows = vec![Row {
            role: "user".into(),
            text: "Keep me".into(),
            first: true,
            sent_at: None,
        }];
        store.write_rows(a, 0, &rows).unwrap();
        let db = Mutex::new(store);
        let none = || Err::<Arc<Connections>, _>("no connections".to_string());
        assert_eq!(load(&db, none, a).unwrap().rows, rows);
        patch(&db, none, a, &SessionPatch::title("Renamed")).unwrap();
        pin(&db, none, &[a, b], true).unwrap();
        archive(&db, none, b, true).unwrap();
        let listed = db.lock().unwrap().sessions().unwrap();
        let find = |id| listed.iter().find(|s| s.id == id).unwrap().clone();
        assert_eq!(find(a).title, "Renamed");
        assert!(find(a).pinned && find(b).pinned);
        assert!(find(b).archived && !find(a).archived);
        delete(&db, none, a).unwrap();
        assert!(db
            .lock()
            .unwrap()
            .sessions()
            .unwrap()
            .iter()
            .all(|s| s.id != a));
    }
}
