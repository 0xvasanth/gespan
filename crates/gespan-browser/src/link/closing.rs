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
        // The opening this close is for, so no step reaches a newer one.
        let Some((token, wire)) = self.while_current(token, |_, now| (Some(now), self.wire()))
        else {
            return;
        };
        if let Some(wire) = wire {
            self.cut_if_stalled(&wire, token, STALL_GRACE);
        }
        let tx = self.while_current(token, |status, _| {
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
        step: impl FnOnce(&mut LinkStatus, LinkToken) -> T,
    ) -> Option<T> {
        let mut status = self.inner.status.lock().unwrap_or_else(|e| e.into_inner());
        let opening = self.inner.opening.load(Ordering::Acquire);
        let current = token.is_none_or(|t| t.0 == opening && *status != LinkStatus::Closed);
        current.then(|| step(&mut status, LinkToken(opening)))
    }

    /// If a frame has been going to the socket for longer than `grace` (the
    /// browser stopped reading), shut the stream down: the stalled write
    /// fails at once and frees the writer lock. Returns whether it did.
    /// For OFF and closes, which must not wait out the write timeout.
    pub fn abort_if_write_stalled(&self, grace: Duration) -> bool {
        // The opening whose write stalled: a newer one is never cut.
        let (token, wire) = self
            .while_current(None, |_, now| (now, self.wire()))
            .expect("no token: always current");
        wire.is_some_and(|wire| self.cut_if_stalled(&wire, Some(token), grace))
    }

    fn wire(&self) -> Option<Arc<Wire>> {
        self.inner
            .wire
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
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
        self.while_current(token, |_, _| self.abort());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyState;
    use crate::protocol::BrowserSettings;
    use crate::testing::{FakeCdp, Received, Response};

    const BUDGET: Duration = Duration::from_secs(2);

    fn link() -> Link {
        let mut state = PolicyState::new(1, BrowserSettings::default());
        state.set_toggle(true);
        Link::new(Arc::new(Policy::new(state)))
    }

    /// Opens the link, closes it, then opens it again: the first opening's
    /// token and the link, now on its second opening.
    fn reopened(server: &FakeCdp) -> (LinkToken, Link) {
        let link = link();
        let first = link.open(&server.url, BUDGET).unwrap();
        link.close(Vec::new(), BUDGET);
        link.open(&server.url, BUDGET).unwrap();
        (first, link)
    }

    #[test]
    fn a_stale_token_never_closes_a_newer_link() {
        let server = FakeCdp::start();
        let (first, link) = reopened(&server);
        link.close_if(first, Vec::new(), BUDGET);
        assert_eq!(
            link.status(),
            LinkStatus::Open,
            "the old token closed the new link"
        );
    }

    #[test]
    fn a_second_close_waits_for_the_first_graceful_close() {
        let detach_takes = Duration::from_millis(400);
        let server = FakeCdp::start_with(move |request| match request.method.as_str() {
            "Target.detachFromTarget" => Response::Delay(detach_takes, json!({})),
            _ => Response::Result(json!({})),
        });
        let link = link();
        link.open(&server.url, BUDGET).unwrap();
        let first = {
            let link = link.clone();
            let session = CdpSessionId("S1".into());
            thread::spawn(move || link.close(vec![session], BUDGET))
        };
        let detaching = |r: &[_]| {
            r.iter()
                .any(|r: &Received| r.method == "Target.detachFromTarget")
        };
        assert!(server.wait_for(detaching, BUDGET));
        let second = Instant::now();
        link.close(Vec::new(), BUDGET);
        // Cutting the socket would end the first close's detach at once.
        assert!(
            second.elapsed() >= detach_takes / 2,
            "the second close cut the first one short"
        );
        first.join().unwrap();
        assert_eq!(link.status(), LinkStatus::Closed);
    }

    #[test]
    fn a_late_stall_cut_never_aborts_a_newer_link() {
        let server = FakeCdp::start();
        let link = link();
        link.open(&server.url, BUDGET).unwrap();
        // A write on the first opening that never ends.
        let wire = link.inner.wire.lock().unwrap().clone().unwrap();
        wire.writing.store(true, Ordering::Release);
        let cutter = {
            let link = link.clone();
            thread::spawn(move || link.abort_if_write_stalled(Duration::from_millis(500)))
        };
        // Meanwhile that opening goes away and a new one takes its place.
        link.abort();
        let closed = Instant::now() + BUDGET;
        while link.status() != LinkStatus::Closed && Instant::now() < closed {
            thread::sleep(Duration::from_millis(5));
        }
        link.open(&server.url, BUDGET).unwrap();
        cutter.join().unwrap();
        assert_eq!(
            link.status(),
            LinkStatus::Open,
            "the late cut aborted the new link"
        );
    }
}
