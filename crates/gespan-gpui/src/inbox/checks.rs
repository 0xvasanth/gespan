//! The Checks tab: a pull request's checks with their job evidence, picking
//! checks for an agent to repair, rerunning failed jobs, and following
//! repairs. Decisions live in `gespan_core::inbox::ci_repair`; this file holds
//! the view state, the background calls and the rows.
use super::{
    Event, Inbox, Tab,
    ui::{action, error, loading, message},
};
use crate::{glass, right_panel::spinner, runtime::locked, theme::*, ui::load::Load};
use gespan_core::inbox::{
    Check, Checks, Diff, Item, Service,
    ci_repair::{
        CheckAnnotation, CheckDetails, CheckFilter, CheckRef, CheckSelection, CheckStep,
        ChecksView, Counts, RepairEvidence, RepairGroup, RepairItem, RepairPhase, RepairState,
        Repairs, TrackedRepair, build_repair_request, check_duration, check_groups,
        find_check_repair, fix_label, github_actions_job_id, headline, is_failed, repair_groups,
        rerun_run_ids, sort_checks, state_label,
    },
};
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, Role, SharedString, Stateful, div, prelude::*, px,
    rgb,
};
use std::collections::{HashMap, HashSet};

/// The host calls behind the Code and Checks tabs, which tests answer from
/// fixtures.
#[derive(Clone, Copy)]
pub(super) struct Backend {
    pub(super) diff: fn(&Service, &Item) -> Result<Diff, String>,
    pub(super) checks: fn(&Service, &Item) -> Result<Checks, String>,
    details: fn(&Service, &Item, &str) -> Result<CheckDetails, String>,
    rerun: fn(&Service, &Item, &[String]) -> Result<String, String>,
}
impl Default for Backend {
    fn default() -> Self {
        Self {
            diff: Service::diff,
            checks: Service::checks,
            details: Service::check_details,
            rerun: Service::rerun_failed,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum DetailsLoad {
    Loading,
    Loaded(CheckDetails),
    Failed(String),
}

/// A job's details are saved per state of that job, so a poll that changes
/// the check reloads them and one that does not keeps them on screen.
fn details_key(check: &Check) -> String {
    format!(
        "{}\0{}\0{}\0{}\0{}",
        check.name,
        check.url.as_deref().unwrap_or_default(),
        check.state,
        check.started_at.as_deref().unwrap_or_default(),
        check.completed_at.as_deref().unwrap_or_default(),
    )
}

/// The tab's state. Everything but the tracked repairs belongs to the
/// selected item and is dropped with it.
#[derive(Default)]
pub(super) struct CiState {
    pub(super) backend: Backend,
    repairs: Repairs,
    filter: CheckFilter,
    show_others: bool,
    selection: CheckSelection,
    pub(super) expanded: HashSet<CheckRef>,
    details: HashMap<String, DetailsLoad>,
    all_annotations: HashSet<CheckRef>,
    open_steps: HashSet<CheckRef>,
    open_cards: HashSet<Option<i64>>,
    refreshing: bool,
    refresh_queued: bool,
    /// The last refresh failed, so the rows on screen may be out of date.
    stale_error: Option<String>,
    form: bool,
    preparing: bool,
    form_error: Option<String>,
    rerunning: bool,
    rerun_notice: Option<String>,
    rerun_error: Option<String>,
    /// Drops answers meant for a previously selected item.
    request: u64,
}
impl CiState {
    pub(super) fn load(store: &gespan_core::store::Store) -> Self {
        Self {
            repairs: Repairs::load(store),
            ..Default::default()
        }
    }
    pub(super) fn reset(&mut self) {
        *self = Self {
            backend: self.backend,
            repairs: std::mem::take(&mut self.repairs),
            request: self.request + 1,
            ..Default::default()
        };
    }
}

impl Inbox {
    fn checks_snapshot(&self) -> ChecksView<'_> {
        ChecksView {
            checks: self.checks.state.value(),
            loading: self.checks.state.is_loading(),
            refreshing: self.ci.refreshing,
            stale: self.ci.stale_error.is_some(),
            error: self.ci.stale_error.is_some() || self.checks.state.error().is_some(),
        }
    }
    fn repair_groups(&self, item: &Item) -> Vec<RepairGroup> {
        repair_groups(
            &self.ci.repairs,
            &self.repair_cwd(item),
            &item.repo,
            item.number,
            &self.checks_snapshot(),
        )
    }
    fn repair_cwd(&self, item: &Item) -> String {
        if item.project_path.is_empty() {
            self.start_project.to_string_lossy().into_owned()
        } else {
            item.project_path.clone()
        }
    }
    fn repair_blocked(&self) -> bool {
        self.ci.refreshing || self.ci.stale_error.is_some() || self.checks.state.error().is_some()
    }
    fn save_repairs(&mut self) {
        if let Err(error) = locked(&self.store).and_then(|db| self.ci.repairs.save(&db)) {
            self.ci.form_error = Some(error);
        }
    }

    /// Reloads the checks behind the rows on screen. A failed refresh keeps
    /// them, marked out of date; a refresh during another runs right after it.
    pub(super) fn refresh_checks(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.item() else {
            return;
        };
        if self.checks.state.value().is_none() {
            self.set_tab(Tab::Checks, cx);
            return;
        }
        if self.ci.refreshing {
            self.ci.refresh_queued = true;
            return;
        }
        self.ci.refreshing = true;
        let request = self.ci.request;
        let (service, backend) = (self.service.clone(), self.ci.backend);
        let task = cx
            .background_executor()
            .spawn(async move { (backend.checks)(&service, &item) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.ci.request != request {
                    return;
                }
                this.ci.refreshing = false;
                match result {
                    Ok(checks) => {
                        this.ci.stale_error = None;
                        this.ci.selection.retain_failed(&checks);
                        if !checks.checks.iter().any(is_failed) {
                            this.ci.form = false;
                        }
                        this.checks.set(checks);
                        this.reload_open_details(cx);
                    }
                    Err(error) => this.ci.stale_error = Some(error),
                }
                if std::mem::take(&mut this.ci.refresh_queued) {
                    this.refresh_checks(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// After a refresh, open rows catch up with their job. A running job's
    /// steps advance without changing its row, so it always reloads.
    fn reload_open_details(&mut self, cx: &mut Context<Self>) {
        let Some(checks) = self.checks.state.value() else {
            return;
        };
        let stale = checks
            .checks
            .iter()
            .filter(|check| {
                self.ci.expanded.contains(&CheckRef::of(check))
                    && (check.state == "pending"
                        || !self.ci.details.contains_key(&details_key(check)))
            })
            .cloned()
            .collect::<Vec<_>>();
        for check in stale {
            self.load_details(&check, cx);
        }
    }

    fn load_details(&mut self, check: &Check, cx: &mut Context<Self>) {
        let Some(item) = self.item() else {
            return;
        };
        let Some(job) = github_actions_job_id(check.url.as_deref(), &item.repo) else {
            return;
        };
        let key = details_key(check);
        if !matches!(self.ci.details.get(&key), Some(DetailsLoad::Loaded(_))) {
            self.ci.details.insert(key.clone(), DetailsLoad::Loading);
        }
        let request = self.ci.request;
        let (service, backend) = (self.service.clone(), self.ci.backend);
        let task = cx
            .background_executor()
            .spawn(async move { (backend.details)(&service, &item, &job) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.ci.request == request {
                    this.ci.details.insert(
                        key,
                        match result {
                            Ok(details) => DetailsLoad::Loaded(details),
                            Err(error) => DetailsLoad::Failed(error),
                        },
                    );
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Opens the first failed job, with its log excerpt, unless one is open.
    pub(super) fn open_first_failure(&mut self, cx: &mut Context<Self>) {
        let Some(checks) = self.checks.state.value() else {
            return;
        };
        if !self.ci.expanded.is_empty() {
            return;
        }
        if let Some(check) = checks.checks.iter().find(|check| is_failed(check)).cloned() {
            self.toggle_details(&check, cx);
        }
    }

    fn toggle_details(&mut self, check: &Check, cx: &mut Context<Self>) {
        let key = CheckRef::of(check);
        if self.ci.expanded.remove(&key) {
            cx.notify();
            return;
        }
        self.ci.expanded.insert(key);
        if !self.ci.details.contains_key(&details_key(check)) {
            self.load_details(check, cx);
        }
        cx.notify();
    }

    fn open_form(&mut self, check: Option<&Check>, cx: &mut Context<Self>) {
        if let (Some(check), Some(checks)) = (check, self.checks.state.value()) {
            self.ci.selection.only(&checks.head_oid, check);
        }
        self.ci.form = true;
        self.ci.form_error = None;
        cx.notify();
    }

    /// Gathers the picked checks' job evidence, then hands the repair to an
    /// agent in a new project chat. The shell reports back on that chat.
    fn start_repair(&mut self, cx: &mut Context<Self>) {
        if self.ci.preparing || self.repair_blocked() {
            return;
        }
        let (Some(mut item), Some(checks)) = (self.item(), self.checks.state.value().cloned())
        else {
            return;
        };
        let targets = self.ci.selection.targets(&checks);
        if targets.is_empty() {
            return;
        }
        item.project_path = self.repair_cwd(&item);
        self.ci.preparing = true;
        self.ci.form_error = None;
        let request = self.ci.request;
        let (service, backend) = (self.service.clone(), self.ci.backend);
        let task = cx.background_executor().spawn({
            let item = item.clone();
            async move {
                let evidence = targets
                    .into_iter()
                    .map(|check| {
                        let details = github_actions_job_id(check.url.as_deref(), &item.repo)
                            .map(|job| (backend.details)(&service, &item, &job));
                        RepairEvidence { check, details }
                    })
                    .collect::<Vec<_>>();
                build_repair_request(&item.repo, item.number, &checks.head_oid, &evidence)
            }
        });
        cx.spawn(async move |this, cx| {
            let repair = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.ci.request != request {
                    return;
                }
                let tracked = TrackedRepair::new(
                    &item.project_path,
                    repair.target,
                    gespan_core::time::now_ms(),
                );
                let id = tracked.id.clone();
                this.ci.repairs.add(tracked);
                this.save_repairs();
                this.ci.preparing = false;
                this.ci.form = false;
                this.ci.selection.clear();
                cx.emit(Event::StartRepair {
                    item: Box::new(item),
                    prompt: repair.prompt,
                    repair: id,
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn track_test_repair(&mut self) -> String {
        let target = gespan_core::inbox::ci_repair::RepairTarget {
            repo: "acme/web".into(),
            number: 9,
            head_oid: "abc".into(),
            checks: vec![CheckRef::default()],
        };
        let repair = TrackedRepair::new("/work", target, 1);
        let id = repair.id.clone();
        self.ci.repairs.add(repair);
        id
    }
    #[cfg(test)]
    pub(crate) fn test_repair_progress(&self) -> (Option<i64>, RepairPhase) {
        let repair = &self.ci.repairs.items[0];
        (repair.session_id, repair.phase)
    }

    pub(crate) fn repair_session_started(
        &mut self,
        repair: &str,
        session: i64,
        cx: &mut Context<Self>,
    ) {
        if self.ci.repairs.attach_session(repair, session) {
            self.save_repairs();
            cx.notify();
        }
    }
    /// The chat could not be created, so nothing is repairing.
    pub(crate) fn repair_session_failed(
        &mut self,
        repair: &str,
        error: String,
        cx: &mut Context<Self>,
    ) {
        let shown = self.item().is_some_and(|item| {
            self.ci.repairs.items.iter().any(|tracked| {
                tracked.id == repair
                    && tracked.target.number == item.number
                    && tracked.target.repo.eq_ignore_ascii_case(&item.repo)
            })
        });
        if self.ci.repairs.remove(repair) {
            self.save_repairs();
            // The shell reports the error too; the form only reopens on its PR.
            self.ci.form = shown;
            self.ci.form_error = shown.then_some(error);
            cx.notify();
        }
    }
    pub(crate) fn repair_session_settled(&mut self, session: i64, cx: &mut Context<Self>) {
        if self.ci.repairs.settle(session, RepairPhase::Completed) {
            self.save_repairs();
            cx.notify();
        }
    }

    /// Reruns the picked checks' failed jobs, or every failed job when
    /// nothing is picked.
    fn rerun_checks(&mut self, cx: &mut Context<Self>) {
        if self.ci.rerunning {
            return;
        }
        let (Some(item), Some(checks)) = (self.item(), self.checks.state.value()) else {
            return;
        };
        let rows = if self.ci.selection.is_empty() {
            checks.checks.clone()
        } else {
            self.ci.selection.targets(checks)
        };
        let runs = rerun_run_ids(&rows, &item.repo);
        self.ci.rerunning = true;
        self.ci.rerun_notice = None;
        self.ci.rerun_error = None;
        let request = self.ci.request;
        let (service, backend) = (self.service.clone(), self.ci.backend);
        let task = cx
            .background_executor()
            .spawn(async move { (backend.rerun)(&service, &item, &runs) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.ci.request != request {
                    return;
                }
                this.ci.rerunning = false;
                match result {
                    Ok(notice) => {
                        this.ci.rerun_notice = Some(notice);
                        this.refresh_checks(cx);
                    }
                    Err(error) => this.ci.rerun_error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn checks_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let root = div()
            .id("inbox-checks-scroll")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .px(px(28.))
            .py(px(20.));
        let checks = match &self.checks.state {
            Load::Ready(checks)
            | Load::Loading {
                previous: Some(checks),
            }
            | Load::Failed {
                previous: Some(checks),
                ..
            } => checks.clone(),
            Load::Idle => return root.into_any_element(),
            // The root already holds the 28px column.
            Load::Loading { previous: None } => {
                let card = glass::card()
                    .debug_selector(|| "inbox-loading-checks".into())
                    .px(px(20.))
                    .py(px(18.))
                    .child(loading("Loading checks…"));
                return root.child(card).into_any_element();
            }
            Load::Failed {
                error: text,
                previous: None,
            } => {
                let retry =
                    selectable_action("inbox-checks-retry", "Retry", "Retry loading checks")
                        .on_click(cx.listener(|this, _, _, cx| this.refresh_checks(cx)));
                return root
                    .child(error(text.clone()))
                    .child(retry)
                    .into_any_element();
            }
        };
        let Some(item) = self.item() else {
            return root.into_any_element();
        };
        let groups = self.repair_groups(&item);
        let rows = sort_checks(&checks.checks);
        let counts = Counts::checks(&rows);
        let filter = self.ci.filter.active(&counts);
        let shown = check_groups(&rows, filter, self.ci.show_others);
        let mut ix = 0;
        root.child(self.checks_header(&item, &checks, &counts, cx))
            .when_some(self.ci.rerun_notice.clone(), |d, text| {
                d.child(message(text).py(px(4.)).px(px(8.)))
            })
            .when_some(self.ci.rerun_error.clone(), |d, text| {
                d.child(error(text).py(px(4.)).px(px(8.)))
            })
            .children(
                groups
                    .iter()
                    .enumerate()
                    .map(|(ix, group)| self.repair_card(ix, group, &checks, cx)),
            )
            .when(self.ci.stale_error.is_some(), |d| {
                d.child(
                    message("Saved results may be out of date.")
                        .py(px(4.))
                        .px(px(8.)),
                )
            })
            .when(self.ci.form, |d| {
                d.child(self.repair_form(&item, &checks, cx))
            })
            .when(!rows.is_empty(), |d| {
                d.child(self.filter_bar(&counts, rows.len(), filter, cx))
            })
            .when(rows.is_empty(), |d| d.child(message("No checks reported")))
            .children(shown.iter().filter(|group| !group.hidden).map(|group| {
                div()
                    .child(
                        div()
                            .mt(px(14.))
                            .mb(px(8.))
                            .px(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(glass::eyebrow(state_label(group.state)))
                            .child(glass::count(group.checks.len(), false)),
                    )
                    .child(glass::card().p(px(4.)).flex().flex_col().children(
                        group.checks.iter().map(|check| {
                            let row = self.check_row(ix, check, &checks, &groups, &item, cx);
                            ix += 1;
                            row
                        }),
                    ))
            }))
            .when(
                filter == CheckFilter::Attention && counts.pass + counts.skipping > 0,
                |d| {
                    let others = Counts {
                        pass: counts.pass,
                        skipping: counts.skipping,
                        ..Default::default()
                    };
                    d.child(
                        tagged("inbox-checks-others")
                            .role(Role::Button)
                            .cursor_pointer()
                            .mt(px(12.))
                            .pt(px(16.))
                            .px(px(8.))
                            .border_t_1()
                            .border_color(content(0.07))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(11.))
                            .text_color(content(0.5))
                            .hover(|s| s.text_color(content(1.)))
                            .child(icon(
                                if self.ci.show_others {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                12.,
                            ))
                            .child(others.describe().unwrap_or_default())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ci.show_others = !this.ci.show_others;
                                cx.notify();
                            })),
                    )
                },
            )
            .into_any_element()
    }

    fn checks_header(
        &self,
        item: &Item,
        checks: &Checks,
        counts: &Counts,
        cx: &mut Context<Self>,
    ) -> Div {
        let summary = Counts { fail: 0, ..*counts }.describe();
        let reruns = rerun_run_ids(&checks.checks, &item.repo);
        let blocked = self.repair_blocked();
        div()
            .mb(px(12.))
            .px(px(8.))
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!checks.checks.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(content(1.))
                                .child(headline(counts)),
                        )
                        .when_some(summary, |d, text| {
                            let mut chars = text.chars();
                            let text = chars
                                .next()
                                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                                .unwrap_or_default();
                            d.child(
                                div()
                                    .mt(px(4.))
                                    .text_size(px(12.))
                                    .text_color(content(0.55))
                                    .child(format!("{text}.")),
                            )
                        })
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(!reruns.is_empty(), |d| {
                        d.child(
                            selectable_action(
                                "inbox-checks-rerun",
                                if self.ci.rerunning {
                                    "Re-running…"
                                } else {
                                    "Re-run failed"
                                },
                                "Re-run failed jobs",
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.rerun_checks(cx))),
                        )
                    })
                    .when(counts.fail > 0, |d| {
                        d.child(
                            selectable_action(
                                "inbox-fix-checks",
                                fix_label(self.ci.selection.len()),
                                "Fix failed checks with an agent",
                            )
                            .bg(content(0.94))
                            .text_color(crate::theme::background_base())
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(blocked, |d| d.opacity(0.5))
                            .child(icon("sparkles", 14.))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.repair_blocked() {
                                        this.open_form(None, cx);
                                    }
                                },
                            )),
                        )
                    })
                    .child(
                        tagged("inbox-checks-refresh")
                            .role(Role::Button)
                            .aria_label("Refresh checks")
                            .size(px(24.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(content(0.1)))
                            .child(if self.ci.refreshing {
                                spinner("inbox-checks-refreshing", "loader", 14.)
                            } else {
                                icon("refresh-cw", 14.).into_any_element()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.ci.refreshing {
                                    this.refresh_checks(cx);
                                }
                            })),
                    ),
            )
    }

    fn filter_bar(
        &self,
        counts: &Counts,
        total: usize,
        active: CheckFilter,
        cx: &mut Context<Self>,
    ) -> Div {
        let option = |filter: CheckFilter, id: &str, label: &str, count: usize| {
            let on = filter == active;
            let enabled = filter == CheckFilter::All || count > 0;
            tagged(id)
                .role(Role::Button)
                .aria_label(format!("{label}: {count}"))
                .aria_toggled(if on {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .px(px(10.))
                .py(px(4.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(content(if on { 1. } else { 0.5 }))
                .when(on, |d| d.bg(content(0.1)))
                .when(!enabled, |d| d.opacity(0.4))
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.text_color(content(1.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ci.filter = filter;
                            this.ci.show_others = false;
                            cx.notify();
                        }))
                })
                .child(label.to_string())
                .child(div().text_color(content(0.4)).child(count.to_string()))
        };
        div()
            .py(px(8.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(content(0.07))
                    .child(option(
                        CheckFilter::Attention,
                        "inbox-checks-filter-attention",
                        "Needs attention",
                        counts.attention(),
                    ))
                    .child(option(
                        CheckFilter::All,
                        "inbox-checks-filter-all",
                        "All checks",
                        total,
                    )),
            )
            .when(counts.fail > 0, |d| {
                d.child(
                    div()
                        .text_size(px(10.))
                        .text_color(content(0.4))
                        .child("Failures first"),
                )
            })
    }

    fn repair_form(&self, item: &Item, checks: &Checks, cx: &mut Context<Self>) -> Stateful<Div> {
        let targets = self.ci.selection.targets(checks);
        let subject = if let [check] = targets.as_slice() {
            check.name.clone()
        } else {
            format!("{} failed checks", targets.len())
        };
        let blocked = self.repair_blocked();
        let busy = self.ci.preparing;
        div()
            .id("inbox-repair-form")
            .debug_selector(|| "inbox-repair-form".into())
            .role(Role::Dialog)
            .aria_label("Fix checks with AI")
            .mb(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(content(0.1))
            .child(
                div()
                    .p(px(12.))
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .child(icon("sparkles", 16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(content(1.))
                                    .child("Fix with an agent"),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(content(0.45))
                                    .child(format!("{subject} · PR #{}", item.number)),
                            ),
                    )
                    .child(
                        tagged("inbox-repair-close")
                            .role(Role::Button)
                            .aria_label("Close fix picker")
                            .cursor_pointer()
                            .child(icon("x", 14.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ci.form = false;
                                cx.notify();
                            })),
                    ),
            )
            .when_some(self.ci.form_error.clone(), |d, text| {
                d.child(error(text).py(px(4.)))
            })
            .when(blocked && !busy, |d| {
                d.child(message("Wait for the latest checks before starting a fix.").py(px(4.)))
            })
            .child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .border_t_1()
                    .border_color(content(0.07))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.))
                            .child(div().text_color(content(0.65)).child("New project chat"))
                            .child(div().text_color(content(0.35)).child("CI details included")),
                    )
                    .child(
                        selectable_action(
                            "inbox-repair-start",
                            if busy { "Preparing..." } else { "Start fix" },
                            "Start fix",
                        )
                        .bg(content(0.1))
                        .when(blocked || busy, |d| d.opacity(0.5))
                        .on_click(cx.listener(|this, _, _, cx| this.start_repair(cx))),
                    ),
            )
    }

    fn repair_card(
        &self,
        ix: usize,
        group: &RepairGroup,
        checks: &Checks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lead = group.lead();
        let session = group.session_id;
        let open = self.ci.open_cards.contains(&session);
        let single = group.single().cloned();
        let can_show = single.as_ref().is_some_and(|item| {
            item.state == RepairState::Pass
                && checks
                    .checks
                    .iter()
                    .filter(|c| c.name == item.check.name && c.workflow == item.check.workflow)
                    .count()
                    == 1
        });
        div()
            .mb(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(content(0.1))
            .child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        tagged(format!("inbox-repair-card-{ix}"))
                            .role(Role::Button)
                            .aria_label(format!("Repair details for {}", group.title()))
                            .cursor_pointer()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(repair_icon(lead, format!("inbox-repair-mark-{ix}")))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().flex().flex_wrap().gap(px(12.)).children(
                                        group.status_parts().into_iter().map(|(state, text)| {
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(repair_color(state))
                                                .child(text)
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .mt(px(2.))
                                            .truncate()
                                            .text_size(px(11.))
                                            .text_color(content(0.65))
                                            .child(group.title()),
                                    ),
                            )
                            .child(icon(
                                if open {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                12.,
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.ci.open_cards.remove(&session) {
                                    this.ci.open_cards.insert(session);
                                }
                                cx.notify();
                            })),
                    )
                    .when(can_show, |d| {
                        let item = single.clone();
                        d.child(
                            selectable_action(
                                format!("inbox-repair-show-{ix}"),
                                "Show check",
                                "Show check",
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.ci.filter = CheckFilter::All;
                                    this.ci.form = false;
                                    if let Some(item) = &item {
                                        this.reveal_check(item, cx);
                                    }
                                },
                            )),
                        )
                    })
                    .when_some(session, |d, id| {
                        d.child(
                            selectable_action(
                                format!("inbox-repair-open-{ix}"),
                                "Open conversation",
                                "Open conversation",
                            )
                            .child(icon("message-square", 14.))
                            .on_click(
                                cx.listener(move |_, _, _, cx| cx.emit(Event::OpenSession(id))),
                            ),
                        )
                    }),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .px(px(12.))
                        .py(px(10.))
                        .border_t_1()
                        .border_color(content(0.07))
                        .text_size(px(11.))
                        .text_color(content(0.55))
                        .child("Included checks")
                        .child(div().my(px(6.)).flex().flex_wrap().gap(px(6.)).children(
                            group.items.iter().map(|item| {
                                div()
                                    .px(px(8.))
                                    .py(px(4.))
                                    .rounded(px(4.))
                                    .bg(content(0.05))
                                    .text_color(content(0.75))
                                    .child(item.check.name.clone())
                            }),
                        ))
                        .child(format!(
                            "Latest PR commit: {}. Results appear in the checks below.",
                            checks.head_oid.chars().take(7).collect::<String>()
                        )),
                )
            })
            .into_any_element()
    }

    fn reveal_check(&mut self, repair: &RepairItem, cx: &mut Context<Self>) {
        let check = self.checks.state.value().and_then(|checks| {
            checks
                .checks
                .iter()
                .find(|c| c.name == repair.check.name && c.workflow == repair.check.workflow)
                .cloned()
        });
        if let Some(check) = check
            && !self.ci.expanded.contains(&CheckRef::of(&check))
        {
            self.toggle_details(&check, cx);
        }
        cx.notify();
    }

    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn check_row(
        &self,
        ix: usize,
        check: &Check,
        checks: &Checks,
        groups: &[RepairGroup],
        item: &Item,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = CheckRef::of(check);
        let expanded = self.ci.expanded.contains(&key);
        let expandable = github_actions_job_id(check.url.as_deref(), &item.repo).is_some();
        let load = self.ci.details.get(&details_key(check));
        let loaded = match load {
            Some(DetailsLoad::Loaded(details)) => Some(details),
            _ => None,
        };
        let repair = find_check_repair(groups, check, checks);
        let failed = is_failed(check);
        let selected = self.ci.selection.contains(check);
        let (mark, ink) = check_mark(&check.state);
        let duration = check_duration(check.started_at.as_deref(), check.completed_at.as_deref());
        let subtitle = (repair.is_none() || expanded)
            .then(|| loaded.and_then(CheckDetails::subtitle))
            .flatten();
        let head = checks.head_oid.clone();
        let row_check = check.clone();
        div()
            .rounded(px(8.))
            .when(expanded, |d| d.bg(content(0.02)))
            .child(
                div()
                    .px(px(8.))
                    .py(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(if failed {
                        let toggled = row_check.clone();
                        let head = head.clone();
                        tagged(format!("inbox-check-select-{ix}"))
                            .role(Role::CheckBox)
                            .aria_label(format!("Select {}", check.name))
                            .aria_toggled(if selected {
                                gpui::Toggled::True
                            } else {
                                gpui::Toggled::False
                            })
                            .size(px(16.))
                            .flex_shrink_0()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(content(0.3))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .when(selected, |d| d.bg(content(0.15)).child(icon("check", 12.)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ci.selection.toggle(&head, &toggled);
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        div().size(px(16.)).flex_shrink_0().into_any_element()
                    })
                    .child(icon(mark, 16.).text_color(ink))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(14.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(content(1.))
                                            .child(check.name.clone()),
                                    )
                                    .when(!check.workflow.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_size(px(11.))
                                                .text_color(content(0.4))
                                                .child(check.workflow.clone()),
                                        )
                                    }),
                            )
                            .when_some(subtitle, |d, text| {
                                d.child(
                                    div()
                                        .mt(px(2.))
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(content(0.55))
                                        .child(text),
                                )
                            }),
                    )
                    .child(match repair {
                        Some(repair) => div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(repair_color(repair.state))
                            .child(repair_icon(
                                repair.state,
                                format!("inbox-check-repair-mark-{ix}"),
                            ))
                            .child(repair.state.label()),
                        None => glass::status(state_label(&check.state), state_tone(&check.state))
                            .h(px(20.)),
                    })
                    .when_some(duration, |d, text| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .min_w(px(44.))
                                .text_right()
                                .text_size(px(11.5))
                                .text_color(content(0.5))
                                .child(text),
                        )
                    })
                    .when(failed, |d| {
                        let target = row_check.clone();
                        d.child(
                            row_button(
                                format!("inbox-check-fix-{ix}"),
                                format!("Fix {} with AI", check.name),
                                "sparkles",
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.repair_blocked() {
                                        this.open_form(Some(&target), cx);
                                    }
                                },
                            )),
                        )
                    })
                    .when(expandable, |d| {
                        let target = row_check.clone();
                        d.child(
                            row_button(
                                format!("inbox-check-expand-{ix}"),
                                format!(
                                    "{} {} details",
                                    if expanded { "Collapse" } else { "Expand" },
                                    check.name
                                ),
                                if expanded {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                            )
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_details(&target, cx)),
                            ),
                        )
                    })
                    .when_some(check.url.clone(), |d, url| {
                        d.child(
                            row_button(
                                format!("inbox-check-link-{ix}"),
                                format!("View {} on GitHub", check.name),
                                "external-link",
                            )
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                        )
                    }),
            )
            .when(expanded, |d| {
                d.child(self.check_evidence(ix, check, &key, load, cx))
            })
            .into_any_element()
    }

    fn check_evidence(
        &self,
        ix: usize,
        check: &Check,
        key: &CheckRef,
        load: Option<&DetailsLoad>,
        cx: &mut Context<Self>,
    ) -> Div {
        let body = div()
            .pl(px(40.))
            .pr(px(12.))
            .pb(px(12.))
            .text_size(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.));
        match load {
            None | Some(DetailsLoad::Loading) => body.child(message("Loading steps…").p_0()),
            Some(DetailsLoad::Failed(text)) => {
                let target = check.clone();
                body.child(message("Could not load job details.").p_0())
                    .child(message(text.clone()).p_0().text_size(px(11.)))
                    .child(
                        selectable_action(
                            format!("inbox-check-details-retry-{ix}"),
                            "Retry details",
                            "Retry details",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ci.details.remove(&details_key(&target));
                            this.load_details(&target, cx);
                        })),
                    )
            }
            Some(DetailsLoad::Loaded(details)) => {
                let all = self.ci.all_annotations.contains(key);
                let steps_open = self.ci.open_steps.contains(key);
                let annotations = details.annotations.len();
                let (more_key, steps_key) = (key.clone(), key.clone());
                body.children(
                    details
                        .annotations
                        .iter()
                        .take(if all { annotations } else { 5 })
                        .map(annotation_card),
                )
                .when(!all && annotations > 5, |d| {
                    d.child(
                        selectable_action(
                            format!("inbox-check-annotations-{ix}"),
                            format!("Show {} more annotations", annotations - 5),
                            "Show more annotations",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ci.all_annotations.insert(more_key.clone());
                            cx.notify();
                        })),
                    )
                })
                .when(details.steps.is_empty(), |d| {
                    d.child(message("No steps reported for this job.").p_0())
                })
                .when(!details.steps.is_empty(), |d| {
                    let counts = Counts::of(details.steps.iter().map(|s| s.state.as_str()));
                    d.child(
                        tagged(format!("inbox-check-steps-{ix}"))
                            .role(Role::Button)
                            .aria_label("View run steps")
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(11.))
                            .text_color(content(0.5))
                            .hover(|s| s.text_color(content(1.)))
                            .child(icon(
                                if steps_open {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                12.,
                            ))
                            .child(div().flex_1().child("View run steps"))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(content(0.35))
                                    .child(counts.describe().unwrap_or_default()),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.ci.open_steps.remove(&steps_key) {
                                    this.ci.open_steps.insert(steps_key.clone());
                                }
                                cx.notify();
                            })),
                    )
                    .when(steps_open, |d| {
                        d.children(details.steps.iter().map(step_row))
                    })
                })
                .when(
                    is_failed(check) && details.annotations.is_empty() && details.notice.is_none(),
                    |d| {
                        d.child(
                            message("No error annotations reported. View the full log on GitHub.")
                                .p_0(),
                        )
                    },
                )
                .when_some(details.notice.clone(), |d, text| {
                    d.child(message(text).p_0())
                })
            }
        }
    }
}

fn tagged(id: impl Into<SharedString>) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
    div().id(id).debug_selector(move || selector)
}
/// An [`action`] tests can find, whose accessible name outlasts its label.
fn selectable_action(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    name: impl Into<SharedString>,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
    action(id, label)
        .aria_label(name)
        .debug_selector(move || selector)
}
fn row_button(id: String, label: String, name: &'static str) -> Stateful<Div> {
    tagged(id)
        .role(Role::Button)
        .aria_label(label)
        .size(px(24.))
        .flex_shrink_0()
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(content(0.07)))
        .child(icon(name, 13.))
}
/// The pill tone a check's state shows in.
pub(super) fn state_tone(state: &str) -> glass::Tone {
    match state {
        "pass" => glass::Tone::Ok,
        "fail" => glass::Tone::Bad,
        "pending" => glass::Tone::Running,
        _ => glass::Tone::Muted,
    }
}
fn check_mark(state: &str) -> (&'static str, Hsla) {
    match state {
        "pass" => ("check-circle", rgb(0x4ade80).into()),
        "fail" => ("circle-x", rgb(0xf87171).into()),
        "pending" => ("loader", content(0.55)),
        "cancel" => ("minus", content(0.45)),
        "skipping" => ("circle-dashed", content(0.4)),
        _ => ("alert-circle", content(0.45)),
    }
}
fn repair_color(state: RepairState) -> Hsla {
    match state {
        RepairState::Pass => rgb(0x4ade80).into(),
        RepairState::Fail | RepairState::AgentError => rgb(0xf87171).into(),
        RepairState::Repairing | RepairState::Pending => rgb(0xfbbf24).into(),
        _ => content(0.55),
    }
}
fn repair_icon(state: RepairState, id: String) -> AnyElement {
    if state.spins() {
        return spinner(SharedString::from(id), "loader", 14.);
    }
    let name = match state {
        RepairState::Pass => "check-circle",
        RepairState::Fail | RepairState::AgentError => "circle-x",
        _ => "circle-dashed",
    };
    icon(name, 14.)
        .text_color(repair_color(state))
        .into_any_element()
}
fn annotation_card(annotation: &CheckAnnotation) -> Div {
    let failure = annotation.level == "failure";
    let (title, rest) = annotation
        .message
        .split_once('\n')
        .unwrap_or((annotation.message.as_str(), ""));
    div()
        .rounded(px(8.))
        .border_1()
        .border_color(content(0.1))
        .when(!annotation.path.is_empty(), |d| {
            d.child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(content(0.07))
                    .truncate()
                    .text_color(content(0.65))
                    .child(annotation.location()),
            )
        })
        .child(
            div()
                .p(px(12.))
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    icon(if failure { "circle-x" } else { "alert-circle" }, 12.).text_color(
                        if failure {
                            rgb(0xf87171)
                        } else {
                            rgb(0xfbbf24)
                        },
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_color(content(0.75)).child(title.to_string()))
                        .when(!rest.trim().is_empty(), |d| {
                            d.child(
                                div()
                                    .mt(px(6.))
                                    .font_family(crate::fonts::monospace())
                                    .text_size(px(11.))
                                    .text_color(content(0.65))
                                    .child(rest.to_string()),
                            )
                        }),
                ),
        )
}
fn step_row(step: &CheckStep) -> Div {
    let (mark, ink) = check_mark(&step.state);
    div()
        .px(px(8.))
        .py(px(4.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .when(step.state == "fail", |d| d.bg(gpui::rgba(0xf8717110)))
        .child(icon(mark, 14.).text_color(ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(content(0.8))
                .child(step.name.clone()),
        )
        .when_some(
            check_duration(step.started_at.as_deref(), step.completed_at.as_deref()),
            |d, text| d.child(div().flex_shrink_0().text_color(content(0.45)).child(text)),
        )
}

#[cfg(test)]
mod tests;
