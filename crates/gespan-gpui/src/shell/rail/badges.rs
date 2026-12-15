//! What the rail adds to a page's row: its spoken label and the badge after
//! its name. Matched on the page, every page named, so renaming a label
//! cannot drop a badge and a new page is asked whether it has one.
use super::*;
use crate::workspace::AppView;

/// The live numbers the rail's badges show.
pub(super) struct Counts {
    pub(super) waiting: usize,
    pub(super) unread: usize,
    pub(super) runs_going: usize,
    pub(super) runs_failing: usize,
}

pub(super) fn aria(view: AppView, counts: &Counts) -> SharedString {
    let label = view.label();
    match view {
        AppView::MyTasks if counts.waiting > 0 => {
            format!("{label}, {} waiting", counts.waiting).into()
        }
        AppView::Inbox if counts.unread > 0 => format!("{label}, {} new", counts.unread).into(),
        AppView::Automations => automations_aria(counts.runs_going, counts.runs_failing).into(),
        AppView::Home
        | AppView::MyTasks
        | AppView::Inbox
        | AppView::Notes
        | AppView::Flows
        | AppView::Board => label.into(),
    }
}

pub(super) fn trailing(view: AppView, counts: &Counts) -> Option<AnyElement> {
    let label = view.label();
    match view {
        AppView::MyTasks if counts.waiting > 0 => Some(
            div()
                .debug_selector(move || format!("sidebar-navigation-count-{label}"))
                .h(px(16.))
                .min_w(px(16.))
                .px(px(5.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(Hsla::from(rgb(WAIT)).opacity(0.22))
                .text_size(px(11.))
                .text_color(wait_ink())
                .child(counts.waiting.to_string())
                .into_any_element(),
        ),
        AppView::Inbox if counts.unread > 0 => Some(
            div()
                .debug_selector(move || format!("sidebar-navigation-unread-{label}"))
                .size(px(7.))
                .rounded_full()
                .bg(rail_tint(label).unwrap_or_else(accent_color))
                .into_any_element(),
        ),
        AppView::Automations if counts.runs_going > 0 || counts.runs_failing > 0 => {
            Some(automations_badge(label, counts).into_any_element())
        }
        AppView::Home
        | AppView::MyTasks
        | AppView::Inbox
        | AppView::Automations
        | AppView::Notes
        | AppView::Flows
        | AppView::Board => None,
    }
}

/// A live dot while runs go, and the failed count in red.
fn automations_badge(label: &'static str, counts: &Counts) -> gpui::Div {
    let failing = counts.runs_failing;
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .when(counts.runs_going > 0, |d| {
            d.child(
                live_dot(Some(Live::Running))
                    .debug_selector(move || format!("sidebar-navigation-running-{label}")),
            )
        })
        .when(failing > 0, |d| {
            d.child(
                div()
                    .debug_selector(move || format!("sidebar-navigation-failing-{label}"))
                    .h(px(16.))
                    .min_w(px(16.))
                    .px(px(5.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(crate::glass::Tone::Bad.ink().opacity(0.22))
                    .text_size(px(11.))
                    .text_color(crate::glass::Tone::Bad.ink())
                    .child(failing.to_string()),
            )
        })
}
