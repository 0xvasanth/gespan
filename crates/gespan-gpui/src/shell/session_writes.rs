//! The sidebar's saves, run one after another in the order they were made.
use super::*;
use gespan_core::store::{SessionPatch, Store};

impl Shell {
    /// Saves with the store locked. A change a remote host must accept goes
    /// through [`Self::session_patch`] instead.
    pub(super) fn store_write(
        &mut self,
        what: &'static str,
        cx: &mut Context<Self>,
        write: impl FnOnce(&mut Store) -> Result<(), String> + Send + 'static,
    ) {
        let store = self.store.clone();
        self.queue_write(what, cx, move || write(&mut *locked(&store)?));
    }
    /// Changes sessions' title, pin or work item. A remote session's host is
    /// called with the store unlocked.
    pub(super) fn session_patch(
        &mut self,
        what: &'static str,
        ids: Vec<i64>,
        patch: SessionPatch,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        self.queue_write(what, cx, move || {
            for id in ids {
                gespan_core::store::patch(&store, default_connections, id, &patch)?;
                if patch.work_item.is_some() {
                    // A running turn's ticket tools follow the new link at once.
                    crate::runtime::ticket_scope::changed(Some(id));
                }
            }
            Ok(())
        });
    }
    /// Pins: the local sessions in one write, a remote one through its host.
    pub(super) fn save_pins(&mut self, ids: Vec<i64>, pinned: bool, cx: &mut Context<Self>) {
        let store = self.store.clone();
        self.queue_write("pin the session", cx, move || {
            gespan_core::store::pin(&store, default_connections, &ids, pinned)
        });
    }
    /// A rename, from the sidebar or the phone.
    pub(super) fn save_title(&mut self, id: i64, title: String, cx: &mut Context<Self>) {
        self.session_patch(
            "rename the session",
            vec![id],
            SessionPatch::title(title),
            cx,
        );
    }
    fn queue_write(
        &mut self,
        what: &'static str,
        cx: &mut Context<Self>,
        write: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) {
        let previous = self.group_writes.take();
        self.group_writes = Some(cx.spawn(async move |this, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            if let Err(error) = cx.background_executor().spawn(async move { write() }).await {
                let _ = this.update(cx, |this, cx| {
                    this.error = Some(format!("Could not {what}: {error}"));
                    cx.notify();
                });
            }
        }));
    }
}
