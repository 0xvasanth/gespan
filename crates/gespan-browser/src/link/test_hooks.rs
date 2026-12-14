//! Test-only handles on a [`Link`]: its write log and a write the browser
//! never reads.
use super::*;

impl Link {
    pub fn write_log(&self) -> Vec<(u64, Instant)> {
        self.inner
            .write_log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Arrange a write the browser will not read: `stall` stops the fake
    /// reading, then an agent click far larger than the socket buffering is
    /// sent on its own thread. Returns once that thread is in the socket
    /// write. Both ends' buffers are pinned small (the fake's receive buffer
    /// by `start_stalling`, this stream's send buffer here): left to
    /// autotune, Windows loopback takes in even a 48 MiB frame.
    pub(crate) fn start_stalled_write(
        &self,
        stall: &crate::testing::Stall,
        ctx: &RequestCtx,
        session: &CdpSessionId,
    ) -> thread::JoinHandle<Result<Value, CdpError>> {
        use crate::testing::{set_socket_buffer, SocketBuffer, STALL_SOCKET_BUFFER};
        let send_buffer = {
            let stream = self.inner.stream.lock().unwrap_or_else(|e| e.into_inner());
            let stream = stream.as_ref().expect("link open");
            set_socket_buffer(stream, SocketBuffer::Send, STALL_SOCKET_BUFFER)
                .expect("size the link's send buffer")
        };
        // Well past what macOS lets a loopback socket autotune its buffers
        // to (several MiB each way), and under MAX_MESSAGE_BYTES: at 8 MiB
        // the macOS runner sometimes took the whole frame and never stalled.
        let pad = 32 * 1024 * 1024;
        let buffered = send_buffer + stall.receive_buffer();
        assert!(
            pad >= 8 * buffered,
            "a {pad}-byte frame is too close to the {buffered} bytes the sockets buffer"
        );
        stall.arm();
        let _version = self
            .request_system(Command::browser(Method::BrowserGetVersion, json!({})))
            .expect("link open");
        stall.wait();
        let (about_tx, about_rx) = mpsc::channel();
        self.on_before_write(about_tx);
        let link = self.clone();
        let ctx = ctx.clone();
        let session = session.clone();
        let action = thread::spawn(move || {
            link.send(
                &ctx,
                Command::in_session(
                    &session,
                    Method::InputDispatchMouseEvent,
                    json!({
                        "type": "mousePressed",
                        "x": 1,
                        "y": 1,
                        "pad": "x".repeat(pad),
                    }),
                ),
            )
        });
        // Wait for the action's own frame, the only one at least `pad` long.
        // Any frame the host writes while the action thread is still building
        // its padded command also passes the hook, and it fits the empty
        // socket buffers at once: checking after that one saw a finished
        // write, not a stall. Encoding the pad takes a second or more in a
        // debug build, hence the long wait.
        let wait_until = Instant::now() + Duration::from_secs(30);
        loop {
            assert!(
                Instant::now() < wait_until,
                "the action never reached its write"
            );
            match about_rx.recv_timeout(Duration::from_millis(100)) {
                Ok((_, len)) if len >= pad => break,
                Ok(_) => {}
                // An action that failed before its write fails the test now.
                Err(_) => assert!(!action.is_finished(), "the action ended before its write"),
            }
        }
        *self
            .inner
            .before_write
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        // Confirm the stall instead of trusting the size: a frame the socket
        // buffers could take would be out in a few ms. This fails loudly
        // rather than letting a stall test pass without a stall.
        let check = Instant::now() + Duration::from_millis(100);
        while Instant::now() < check {
            assert!(
                self.write_in_progress(),
                "the write finished: the socket did not stall"
            );
            thread::sleep(Duration::from_millis(5));
        }
        action
    }

    /// Whether a frame's bytes are going to the socket right now.
    pub(crate) fn write_in_progress(&self) -> bool {
        self.inner
            .wire
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|wire| wire.writing.load(Ordering::Acquire))
    }

    fn on_before_write(&self, tx: mpsc::Sender<(u64, usize)>) {
        *self
            .inner
            .before_write
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }
}
