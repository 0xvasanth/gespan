//! Closing the link: gracefully, at once, or only while it is still one
//! opening. A late close from an older connection attempt must never touch
//! a newer one.
use super::*;

impl Link {
    /// Graceful close used by OFF and by the UI "Prekini": detach the given
    /// sessions (system commands, total `budget`), send a Close frame, shut
    /// the socket. Blocks until the link thread has finished or `budget`
    /// plus half a second has passed.
    pub fn close(&self, detach: Vec<CdpSessionId>, budget: Duration) {
        self.close_opening(None, detach, budget);
    }

    /// [`Self::close`] for the opening `token` names, and nothing opened
    /// after it. Every step that could cut a stream first checks, under the
    /// status lock, that the link is still that opening: a newer one starts
    /// only once this one is `Closed`, and counts itself as it starts.
    pub fn close_if(&self, token: LinkToken, detach: Vec<CdpSessionId>, budget: Duration) {
        self.close_opening(Some(token), detach, budget);
    }

    fn close_opening(&self, token: Option<LinkToken>, detach: Vec<CdpSessionId>, budget: Duration) {
        // A write the browser is not reading holds the writer lock that the
        // graceful close (and every detach) needs: cut the stream instead of
        // queueing behind it. The detaches are best-effort; the browser drops
        // every session of a closed connection anyway.
        let wire = self.while_current(token, |_| {
            self.inner
                .wire
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        });
        let Some(wire) = wire else {
            return;
        };
        if let Some(wire) = wire {
            self.cut_if_stalled(&wire, token, STALL_GRACE);
        }
        let tx = self.while_current(token, |status| {
            let tx = self
                .inner
                .tx
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if tx.is_some() {
                *status = LinkStatus::Closing;
            }
            tx
        });
        let tx = match tx {
            None => return,
            Some(None) => return self.abort_for(token),
            Some(Some(tx)) => tx,
        };
        let (done, wait) = mpsc::channel();
        if tx
            .send(LinkMsg::Close {
                detach,
                budget,
                done,
            })
            .is_err()
        {
            return self.abort_for(token);
        }
        if wait
            .recv_timeout(budget + Duration::from_millis(500))
            .is_err()
        {
            self.abort_for(token);
        }
    }

    /// Runs `step` under the status lock if the link is still the opening
    /// `token` names (any link for `None`).
    fn while_current<T>(
        &self,
        token: Option<LinkToken>,
        step: impl FnOnce(&mut LinkStatus) -> T,
    ) -> Option<T> {
        let mut status = self.inner.status.lock().unwrap_or_else(|e| e.into_inner());
        let opening = self.inner.opening.load(Ordering::Acquire);
        let current = token.is_none_or(|t| t.0 == opening && *status != LinkStatus::Closed);
        current.then(|| step(&mut status))
    }

    /// If a frame has been going to the socket for longer than `grace` (the
    /// browser stopped reading), shut the stream down: the stalled write
    /// fails at once and frees the writer lock. Returns whether it did.
    /// For OFF and closes, which must not wait out the write timeout.
    pub fn abort_if_write_stalled(&self, grace: Duration) -> bool {
        let wire = self
            .inner
            .wire
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        wire.is_some_and(|wire| self.cut_if_stalled(&wire, None, grace))
    }

    fn cut_if_stalled(&self, wire: &Wire, token: Option<LinkToken>, grace: Duration) -> bool {
        let deadline = Instant::now() + grace;
        while wire.writing.load(Ordering::Acquire) {
            if Instant::now() >= deadline {
                log::debug!("browser-link: write stalled, closing the socket");
                self.abort_for(token);
                return true;
            }
            thread::sleep(Duration::from_millis(1));
        }
        false
    }

    /// Immediate shutdown of the TCP stream (also wakes a handshake waiting
    /// for consent). The link thread notices and exits.
    pub fn abort(&self) {
        self.inner.aborted.store(true, Ordering::Release);
        if let Some(stream) = self
            .inner
            .stream
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    fn abort_for(&self, token: Option<LinkToken>) {
        self.while_current(token, |_| self.abort());
    }
}
