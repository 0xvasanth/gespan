//! The connection attempt and the state it reports, behind one lock. A check
//! ("is this attempt still current?") and the write it guards happen under
//! the same guard, so an attempt a toggle made stale can never report over
//! the toggle's own state. Lock order: the policy first, then this.
use crate::policy::now_ms;
use crate::protocol::{BrowserInfo, ConnectionInfo, ConnectionState};

pub(crate) struct Attempt {
    /// Bumped by every toggle or mode change. An attempt from an older
    /// generation neither reports its state nor keeps a socket it opened.
    generation: u64,
    /// The generation of the attempt running now.
    running: Option<u64>,
    /// Tests: how many attempts have ended, stale ones included.
    #[cfg(test)]
    pub(crate) ended: u64,
    /// Whether an agent request may still start an attempt that shows the
    /// browser's consent dialog: one per drop. Restored when a connection is
    /// established or the toggle goes ON, spent by the first automatic
    /// attempt that reaches the browser.
    dialog: bool,
    pub(crate) state: ConnectionInfo,
}

impl Attempt {
    pub(crate) fn new() -> Self {
        Self {
            generation: 0,
            running: None,
            #[cfg(test)]
            ended: 0,
            dialog: true,
            state: ConnectionInfo {
                state: ConnectionState::Off,
                browser: None,
                detail: Some("Browser access is off.".into()),
                since_ms: now_ms(),
                last_error: None,
            },
        }
    }
    /// A toggle or mode change: every attempt running now is stale.
    pub(crate) fn next_generation(&mut self) {
        self.generation += 1;
    }
    pub(crate) fn current(&self, generation: u64) -> bool {
        self.generation == generation
    }
    /// Starts an attempt for the current generation, unless one already runs
    /// for it. A stale one (from before a toggle change) does not hold up
    /// the new one.
    pub(crate) fn start(&mut self) -> Option<u64> {
        if self.running == Some(self.generation) {
            return None;
        }
        self.running = Some(self.generation);
        Some(self.generation)
    }
    /// The attempt of `generation` ended; a newer one keeps running.
    pub(crate) fn finish(&mut self, generation: u64) {
        #[cfg(test)]
        {
            self.ended += 1;
        }
        if self.running == Some(generation) {
            self.running = None;
        }
    }
    pub(crate) fn running(&self) -> bool {
        self.running.is_some()
    }
    pub(crate) fn restore_dialog(&mut self) {
        self.dialog = true;
    }
    /// Whether this automatic attempt may show the dialog; spends it.
    pub(crate) fn take_dialog(&mut self) -> bool {
        std::mem::replace(&mut self.dialog, false)
    }
    pub(crate) fn set(
        &mut self,
        state: ConnectionState,
        detail: Option<String>,
        browser: Option<BrowserInfo>,
        last_error: Option<String>,
    ) {
        let connection = &mut self.state;
        connection.state = state;
        connection.detail = detail;
        connection.browser = browser;
        connection.since_ms = now_ms();
        if state == ConnectionState::Connected {
            connection.last_error = None;
        } else if last_error.is_some() {
            connection.last_error = last_error;
        }
    }
}

/// Tests: points where a connection attempt stops until the test lets it go
/// on, so a race can be played in a fixed order.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pause {
    /// Just after `Link::open` succeeded, before the stale check.
    Opened,
    /// Inside the attempt's state report, between its check and its write.
    Reporting,
}

#[cfg(test)]
type Armed = (
    Pause,
    std::sync::mpsc::Sender<()>,
    std::sync::mpsc::Receiver<()>,
);

/// Tests: at most one armed [`Pause`], taken by the first attempt reaching it.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Pauses(std::sync::Mutex<Option<Armed>>);

#[cfg(test)]
impl Pauses {
    /// Arms `at`. The first receiver hears when an attempt stopped there;
    /// a send on the second lets it go on.
    pub(crate) fn arm(
        &self,
        at: Pause,
    ) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
        let (reached_tx, reached) = std::sync::mpsc::channel();
        let (release, release_rx) = std::sync::mpsc::channel();
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((at, reached_tx, release_rx));
        (reached, release)
    }
    pub(crate) fn at(&self, here: Pause) {
        let armed = self
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take_if(|(at, _, _)| *at == here);
        if let Some((_, reached, release)) = armed {
            let _ = reached.send(());
            let _ = release.recv_timeout(std::time::Duration::from_secs(10));
        }
    }
}
