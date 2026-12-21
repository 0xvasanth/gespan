//! The selected pull request's head: where it lives and its branches, the
//! host's page and the ⋯ menu; its title; who opened it, its size, where its
//! review stands and why it is in your queue; and the Overview, Checks and
//! Files tabs with what each lets you do next.
use super::ui::{action, document_status, failed_check, files_label, icon_action, opened_line};
use super::*;
use crate::glass;
use gespan_core::inbox::queue::waiting;
use gpui::{AnyElement, ClipboardItem, Div, FontWeight, Role, SharedString, div, prelude::*, px};

/// A host's review state, in words.
pub(super) fn review_label(state: &str) -> String {
    match state.trim().to_uppercase().as_str() {
        "APPROVED" => "Approved".into(),
        "CHANGES_REQUESTED" => "Changes requested".into(),
        "COMMENTED" => "Commented".into(),
        "DISMISSED" => "Dismissed".into(),
        "PENDING" => "Pending".into(),
        "REVIEW_REQUIRED" => "Review required".into(),
        _ => state.replace('_', " ").to_lowercase(),
    }
}

/// A review state's pill: its words and tone.
pub(super) fn review_pill(state: queue::ReviewState) -> (&'static str, glass::Tone) {
    match state {
        queue::ReviewState::Draft => ("Draft", glass::Tone::Muted),
        queue::ReviewState::ChangesRequested => ("Changes requested", glass::Tone::Bad),
        queue::ReviewState::Approved => ("Approved", glass::Tone::Ok),
        queue::ReviewState::Requested => ("Review requested", glass::Tone::Waiting),
    }
}

/// The review pill and, when it waits on you, why, as the list row says it.
fn review_line(item: &Item) -> Option<AnyElement> {
    // Merged or closed, nothing waits on a review any more.
    if !item.state.eq_ignore_ascii_case("open") {
        return None;
    }
    let state = queue::review_state(item);
    let why = waiting(item);
    let urgent = why.group == queue::Group::You;
    if state.is_none() && !urgent {
        return None;
    }
    Some(
        div()
            .debug_selector(|| "inbox-review-line".into())
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .children(state.map(|state| {
                let (label, tone) = review_pill(state);
                glass::status(label, tone)
                    .h(px(22.))
                    .flex_none()
                    .debug_selector(|| "inbox-review-state".into())
            }))
            .when(urgent, |d| {
                d.child(
                    div()
                        .debug_selector(|| "inbox-review-why".into())
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(super::git_list::why_ink(why.tone))
                        .child(why.why),
                )
            })
            .into_any_element(),
    )
}

impl Inbox {
    pub(super) fn detail_head(
        &self,
        item: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_pr = item.kind == "pr";
        div()
            .w_full()
            .flex_shrink_0()
            .px(px(28.))
            .pt(px(22.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.place_line(item))
                    .child(self.head_buttons(item, cx)),
            )
            .child(
                div()
                    .line_clamp(2)
                    .text_size(px(24.))
                    .line_height(px(29.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(content(1.))
                    .child(self.text.text(item.title.clone())),
            )
            .child(self.byline(item, window, cx))
            .children(self.related_line(item, cx))
            .children(is_pr.then(|| self.tab_row(item, cx)))
            .when(!is_pr, |d| d.pb(px(10.)))
    }

    /// Its status, where it lives, and its branches (a click copies the head).
    fn place_line(&self, item: &Item) -> Div {
        let is_pr = item.kind == "pr";
        let details = self.details.clone().unwrap_or_default();
        let base_ref = if details.base_ref_name.is_empty() {
            self.thread
                .as_ref()
                .map(|t| t.base_ref_name.as_str())
                .unwrap_or("")
        } else {
            &details.base_ref_name
        };
        let head_ref = if details.head_ref_name.is_empty() {
            self.thread
                .as_ref()
                .map(|t| t.head_ref_name.as_str())
                .unwrap_or("")
        } else {
            &details.head_ref_name
        };
        let kind = if is_pr {
            features(&item.provider).noun()
        } else {
            "Issue"
        };
        let place = if item.team_name.is_empty() {
            item.repo.clone()
        } else {
            item.team_name.clone()
        };
        div()
            .min_w_0()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.))
            .text_color(content(0.62))
            .child(document_status(item).debug_selector(|| "inbox-document-status".into()))
            .child(div().min_w_0().truncate().child(if place.is_empty() {
                format!("{kind} {}", item.reference())
            } else {
                format!("{place} {}", item.reference())
            }))
            .when(!base_ref.is_empty() && !head_ref.is_empty(), |d| {
                let branch = head_ref.to_owned();
                d.child(div().text_color(content(0.45)).child("·")).child(
                    div()
                        .id("inbox-copy-branch")
                        .role(Role::Button)
                        .aria_label("Copy branch name")
                        .min_w_0()
                        .truncate()
                        .cursor_pointer()
                        .font_family(crate::fonts::monospace())
                        .text_size(px(11.5))
                        .hover(|s| s.text_color(content(1.)))
                        .child(format!("{head_ref} → {base_ref}"))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(branch.clone()))
                        }),
                )
            })
    }

    /// Issues: their project and a new session. Then the host's page and ⋯.
    fn head_buttons(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let is_pr = item.kind == "pr";
        let more = div()
            .id("inbox-more")
            .debug_selector(|| "inbox-more".into())
            .role(Role::Button)
            .aria_label("More actions")
            .relative()
            .flex_none()
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .bg(if is_light() {
                content(0.06)
            } else {
                white(0.12)
            })
            .border_1()
            .border_color(if is_light() {
                content(0.12)
            } else {
                white(0.18)
            })
            .text_color(content(0.9))
            .cursor_pointer()
            .hover(|s| s.bg(content(0.16)))
            .child(self.action_anchor.probe())
            .child(icon("more-horizontal", 16.))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(cx)));
        let start_session = (!is_pr).then(|| {
            glass::button(
                "inbox-send-agent",
                "Open in new session",
                glass::Button::Primary,
            )
            .h(px(30.))
            .role(Role::Button)
            .aria_label("Open in new session")
            .when(self.detail_loading || self.details.is_none(), |d| {
                d.opacity(0.4)
            })
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.detail_loading && this.details.is_some() {
                    this.start(cx);
                }
            }))
        });
        // The host's own page, beside the ⋯ menu.
        let open_on = (!item.url.is_empty()).then(|| {
            let url = item.url.clone();
            glass::button(
                "inbox-open-on-host",
                format!("Open on {}", model::provider_label(&item.provider)),
                glass::Button::Ghost,
            )
            .debug_selector(|| "inbox-open-on-host".into())
            .h(px(30.))
            .role(Role::Button)
            .on_click(move |_, _, cx| cx.open_url(&url))
        });
        let choose_project = (!is_pr && item.project_path.is_empty()).then(|| {
            icon_action(
                "inbox-choose-project",
                &self.project_label(&self.start_project.to_string_lossy()),
                "folder",
            )
            .relative()
            .h(px(30.))
            .bg(glass::fill())
            .border_1()
            .border_color(glass::edge())
            .child(icon("chevron-down", 12.))
            .child(self.project_anchor.probe())
            .on_click(cx.listener(|this, _, _, cx| {
                this.project_picker = !this.project_picker;
                cx.notify();
            }))
        });
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .children(choose_project)
            .children(start_session)
            .children(open_on)
            .child(more)
    }

    /// Who opened it and when, its size, its review and why it waits on
    /// you, a running automation, and what the last action did.
    fn byline(&self, item: &Item, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let is_pr = item.kind == "pr";
        let details = self.details.clone().unwrap_or_default();
        let diff_pill = self.shown_diff().map(|diff| {
            div()
                .debug_selector(|| "inbox-diff-pill".into())
                .flex_none()
                .h(px(22.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .bg(glass::fill())
                .border_1()
                .border_color(glass::edge())
                .text_size(px(11.5))
                .text_color(content(0.62))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(diff_foreground(true))
                        .child(format!("+{}", diff.additions)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(diff_foreground(false))
                        .child(format!("−{}", diff.deletions)),
                )
                .child(files_label(diff.files.len()))
        });
        let author = if details.author.is_empty() {
            item.author.clone()
        } else {
            details.author.clone()
        };
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .overflow_hidden()
            .text_size(px(13.))
            .text_color(content(0.62))
            .when(!author.is_empty(), |d| {
                d.child(if details.author_avatar_url.is_empty() {
                    menu::initials_avatar(&author)
                } else {
                    avatar::person(
                        &item.provider,
                        &author,
                        &details.author_avatar_url,
                        22.,
                        window,
                        cx,
                    )
                    .into_any_element()
                })
            })
            .child(self.text.text(opened_line(&author, &item.created_at)))
            .children(diff_pill.map(|pill| pill.ml(px(6.))))
            .children(is_pr.then(|| review_line(item)).flatten())
            .children(self.run_pill_view(item, cx))
            .when_some(self.action_notice.clone(), |d, notice| {
                d.child(
                    div()
                        .debug_selector(|| "inbox-action-notice".into())
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(content(0.55))
                        .child(notice),
                )
            })
    }

    /// The chats already opened about it.
    fn related_line(&self, item: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let sessions = self.related_sessions(item);
        (!sessions.is_empty()).then(|| {
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .overflow_hidden()
                .child(icon("message-multiple", 14.).text_color(content(0.45)))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(content(0.45))
                        .child("Related threads"),
                )
                .children(sessions.into_iter().map(|session| {
                    action(format!("inbox-session-{}", session.id), session.title)
                        .h(px(24.))
                        .bg(glass::fill())
                        .border_1()
                        .border_color(glass::edge())
                        .max_w(px(256.))
                        .truncate()
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(Event::OpenSession(session.id))),
                        )
                }))
        })
    }

    /// Overview, Checks and Files, each with its count, and what the tab
    /// lets you do next at the row's end.
    fn tab_row(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let failed = tab_load::checks(self)
            .map(|checks| {
                checks
                    .checks
                    .iter()
                    .filter(|check| failed_check(&check.state))
                    .count()
            })
            .unwrap_or(0);
        let actions = self.tab_actions(item, cx);
        div()
            .mt(px(4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                glass::segmented()
                    .id("inbox-pr-tabs")
                    .role(Role::TabList)
                    .aria_label("Pull request view")
                    .children(
                        [
                            (Tab::Summary, "Overview"),
                            (Tab::Checks, "Checks"),
                            (Tab::Code, "Files"),
                        ]
                        .into_iter()
                        .filter(|(tab, _)| *tab != Tab::Checks || features(&item.provider).checks)
                        .map(|(tab, label)| {
                            let count = match tab {
                                Tab::Summary => None,
                                Tab::Code => {
                                    self.shown_diff().map(|diff| (diff.files.len(), false))
                                }
                                Tab::Checks => tab_load::checks(self)
                                    .map(|checks| (checks.checks.len(), failed > 0)),
                            };
                            glass::segment(
                                SharedString::from(format!("inbox-tab-{label}")),
                                label,
                                self.tab == tab,
                            )
                            .debug_selector(move || format!("inbox-tab-{label}"))
                            .role(Role::Tab)
                            .aria_label(label)
                            .aria_selected(self.tab == tab)
                            .when_some(count.filter(|(n, _)| *n > 0), |d, (n, hot)| {
                                d.child(glass::count(n, hot))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
                        }),
                    ),
            )
            .child(div().flex_1())
            .children(actions)
    }

    /// What the tab lets you do next, at the end of the tab row, from
    /// `TabAction::FOR`; each action says when it applies.
    fn tab_actions(&self, item: &Item, cx: &mut Context<Self>) -> Vec<AnyElement> {
        TabAction::of(self.tab)
            .iter()
            .filter(|action| self.offers(**action, item))
            .map(|action| action.button(item, cx))
            .collect()
    }
    fn offers(&self, action: TabAction, item: &Item) -> bool {
        match action {
            TabAction::ReviewWithAgent => features(&item.provider).agent_reviews,
            // Not while the review it would start is already open in Files.
            TabAction::StartReview => {
                self.review_open() && !(self.tab == Tab::Code && self.review.composing)
            }
        }
    }

    /// "Start review": the diff, where line comments are drafted, with the
    /// review's summary and verdict open under it.
    pub(super) fn start_review(&mut self, cx: &mut Context<Self>) {
        self.set_tab(Tab::Code, cx);
        self.open_submit(cx);
    }
}

/// An action at the end of the pull request's tab row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabAction {
    ReviewWithAgent,
    StartReview,
}

impl TabAction {
    /// What each tab offers, in the row's order. Checks keeps its re-run and
    /// fix in its own toolbar.
    pub(super) fn of(tab: Tab) -> &'static [TabAction] {
        match tab {
            Tab::Summary | Tab::Code => &[Self::ReviewWithAgent, Self::StartReview],
            Tab::Checks => &[],
        }
    }
    fn button(self, item: &Item, cx: &mut Context<Inbox>) -> AnyElement {
        match self {
            Self::ReviewWithAgent => {
                let reviewed = item.clone();
                glass::button("inbox-review", "Review with an agent", glass::Button::Glass)
                    .debug_selector(|| "inbox-review".into())
                    .h(px(30.))
                    .role(Role::Button)
                    .aria_label("Review this pull request with an agent")
                    .child(icon("sparkles", 13.))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Event::ReviewWithAgent(Box::new(reviewed.clone())))
                    }))
                    .into_any_element()
            }
            Self::StartReview => {
                glass::button("inbox-start-review", "Start review", glass::Button::Primary)
                    .debug_selector(|| "inbox-start-review".into())
                    .h(px(30.))
                    .role(Role::Button)
                    .on_click(cx.listener(|this, _, _, cx| this.start_review(cx)))
                    .into_any_element()
            }
        }
    }
}
