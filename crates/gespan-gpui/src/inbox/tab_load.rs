//! The Files and Checks tabs fetch what they show when first opened. Each has
//! a [`Loader`], so an answer is kept for the pull request it was asked for,
//! whichever tab is open when it comes; selecting another pull request drops
//! it. A refresh keeps the old diff on screen until the new one comes.
use super::{
    Inbox, Tab, diff, queue,
    ui::{error, loading_panel, message},
};
use crate::{
    diff_view::DiffFile,
    ui::load::{Load, Loader},
};
use gespan_core::inbox::{Checks, Diff};
use gpui::{AnyElement, Context, div, prelude::*};

/// What the Files tab fetches: the patch, and the review's files built from
/// it in the background. The files move to the diff view when they arrive.
#[derive(Default)]
pub(super) struct Code {
    pub(super) diff: Diff,
    files: Vec<DiffFile>,
}
impl From<Diff> for Code {
    fn from(diff: Diff) -> Self {
        Self {
            files: diff::models(&diff),
            diff,
        }
    }
}

/// A tab fetches when it has nothing, or when its last fetch failed.
fn wants<T>(load: &Load<T>) -> bool {
    match load {
        Load::Idle | Load::Failed { .. } => true,
        Load::Loading { .. } | Load::Ready(_) => false,
    }
}

impl Inbox {
    pub(super) fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
        match tab {
            Tab::Summary => {}
            Tab::Code if wants(&self.diff.state) => self.load_code(cx),
            Tab::Checks if wants(&self.checks.state) => self.load_checks(cx),
            Tab::Code | Tab::Checks => {}
        }
    }
    /// The Files toolbar's refresh: the diff and its review threads again,
    /// from the host. Drafts stay, and so does the diff until the new one.
    pub(super) fn refresh_files(&mut self, cx: &mut Context<Self>) {
        self.load_detail(false, cx);
        self.load_code(cx);
    }
    /// The Files tab: the diff, kept through a refresh, and why a fetch failed.
    pub(super) fn diff_view(&self) -> AnyElement {
        div()
            .min_h_0()
            .flex_1()
            .flex()
            .flex_col()
            .children(match &self.diff.state {
                Load::Idle | Load::Ready(_) | Load::Loading { previous: Some(_) } => None,
                Load::Loading { previous: None } => Some(
                    loading_panel("inbox-loading-changes", "Loading changes…").into_any_element(),
                ),
                Load::Failed { error: text, .. } => Some(error(text.clone()).into_any_element()),
            })
            .when_some(self.shown_diff(), |d, diff| {
                d.child(div().flex_1().min_h_0().child(self.diff_view.clone()))
                    .when(diff.truncated, |d| {
                        d.child(message(
                            "This diff is truncated. Open the pull request to see all changes.",
                        ))
                    })
            })
            .into_any_element()
    }
    pub(super) fn shown_diff(&self) -> Option<&Diff> {
        self.diff.state.value().map(|code| &code.diff)
    }

    fn load_code(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.item() else {
            return;
        };
        let (service, backend) = (self.service.clone(), self.ci.backend);
        let work = async move { (backend.diff)(&service, &item).map(Code::from) };
        Loader::start(self, cx, |this| &mut this.diff, work, Self::code_arrived);
    }
    fn code_arrived(&mut self, cx: &mut Context<Self>) {
        let Load::Ready(code) = &mut self.diff.state else {
            return;
        };
        let files = std::mem::take(&mut code.files);
        let diff = &code.diff;
        let count = diff.files.len();
        let clamp = |lines: i64| lines.clamp(0, u32::MAX as i64) as u32;
        let totals = (clamp(diff.additions), clamp(diff.deletions));
        self.diff_view.update(cx, |view, cx| {
            view.file_count = Some(count);
            view.totals = Some(totals);
            view.set_files(files, cx);
        });
    }

    fn load_checks(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.item() else {
            return;
        };
        let (service, backend) = (self.service.clone(), self.ci.backend);
        let work = async move { (backend.checks)(&service, &item) };
        Loader::start(
            self,
            cx,
            |this| &mut this.checks,
            work,
            Self::checks_arrived,
        );
    }
    /// A failing pull request of yours opens on the failed job's log.
    fn checks_arrived(&mut self, cx: &mut Context<Self>) {
        let loaded = match &self.checks.state {
            Load::Ready(_) => true,
            Load::Idle | Load::Loading { .. } | Load::Failed { .. } => false,
        };
        if loaded && self.item().is_some_and(|item| queue::is_mine(&item)) {
            self.open_first_failure(cx);
        }
    }
}

/// The checks on screen, whether fresh or kept through a refresh.
pub(super) fn checks(inbox: &Inbox) -> Option<&Checks> {
    inbox.checks.state.value()
}
