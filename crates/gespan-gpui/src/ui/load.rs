//! One shape for a value a view fetches: nothing yet, on its way, here, or
//! failed. A refresh and a failure keep the last value, so the screen never
//! goes blank while a newer one comes.
//!
//! [`Loader`] holds the request on its way. Starting another drops it, and so
//! does [`Loader::reset`], so an answer that arrives late is never applied:
//! the latest request always wins, with no counter to compare.

use gpui::{Context, Task};
use std::future::Future;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Load<T> {
    Idle,
    Loading { previous: Option<T> },
    Ready(T),
    Failed { error: String, previous: Option<T> },
}

impl<T> Load<T> {
    /// What to show: the value, or the last one while a newer comes or after
    /// it failed.
    pub(crate) fn value(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            Self::Loading { previous } | Self::Failed { previous, .. } => previous.as_ref(),
            Self::Idle => None,
        }
    }
    pub(crate) fn is_loading(&self) -> bool {
        match self {
            Self::Loading { .. } => true,
            Self::Idle | Self::Ready(_) | Self::Failed { .. } => false,
        }
    }
    /// Why the last fetch failed, while no newer one is on its way.
    pub(crate) fn error(&self) -> Option<&str> {
        match self {
            Self::Failed { error, .. } => Some(error),
            Self::Idle | Self::Loading { .. } | Self::Ready(_) => None,
        }
    }
    fn take_value(&mut self) -> Option<T> {
        match std::mem::replace(self, Self::Idle) {
            Self::Ready(value) => Some(value),
            Self::Loading { previous } | Self::Failed { previous, .. } => previous,
            Self::Idle => None,
        }
    }
}

/// A [`Load`] and the request on its way.
pub(crate) struct Loader<T> {
    pub(crate) state: Load<T>,
    task: Option<Task<()>>,
}

impl<T> Default for Loader<T> {
    fn default() -> Self {
        Self {
            state: Load::Idle,
            task: None,
        }
    }
}

impl<T: Send + 'static> Loader<T> {
    /// Runs `work` in the background and shows Loading at once, keeping the
    /// value on screen. Its answer replaces the state, then `after` runs and
    /// the view redraws. An older request still on its way is dropped.
    pub(crate) fn start<V: 'static>(
        view: &mut V,
        cx: &mut Context<V>,
        slot: fn(&mut V) -> &mut Loader<T>,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
        after: fn(&mut V, &mut Context<V>),
    ) {
        let loader = slot(view);
        let previous = loader.state.take_value();
        loader.state = Load::Loading { previous };
        let answer = cx.background_executor().spawn(work);
        loader.task = Some(cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |view, cx| {
                let loader = slot(view);
                loader.task = None;
                loader.state = match answer {
                    Ok(value) => Load::Ready(value),
                    Err(error) => Load::Failed {
                        error,
                        previous: loader.state.take_value(),
                    },
                };
                after(view, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl<T> Loader<T> {
    /// Forgets the value and drops the request on its way, so its answer is
    /// never applied.
    pub(crate) fn reset(&mut self) {
        self.task = None;
        self.state = Load::Idle;
    }
    /// A value that came another way, such as a poll, without a load. A
    /// request on its way is dropped: this value is newer.
    pub(crate) fn set(&mut self, value: T) {
        self.task = None;
        self.state = Load::Ready(value);
    }
}

#[cfg(test)]
mod tests;
