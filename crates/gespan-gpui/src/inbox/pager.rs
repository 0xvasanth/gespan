//! Under the list: which pull requests the page shows, and the pages.
use super::*;
use gespan_core::inbox::queue as q;
use gpui::{AnyElement, Role, SharedString, div, prelude::*, px};

impl Inbox {
    pub(super) fn pager(
        &self,
        page: &q::Page<'_>,
        held: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut bar = div()
            .debug_selector(|| "git-pager".into())
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(14.))
            .py(px(10.))
            .border_t_1()
            .border_color(content(0.06))
            .text_size(px(12.))
            .text_color(content(0.62));
        if page.total == 0 {
            return bar
                .child(format!(
                    "{} · checks again every {} min",
                    if self.loading {
                        "Syncing…".to_string()
                    } else {
                        "Up to date".into()
                    },
                    if self.active { 2 } else { 5 }
                ))
                .into_any_element();
        }
        bar = bar.child(
            div()
                .debug_selector(|| "git-page-range".into())
                .flex_1()
                .min_w_0()
                .truncate()
                .child(format!(
                    "{}–{} of {}{}",
                    page.start + 1,
                    page.end,
                    page.total,
                    if held > 0 {
                        format!(" + {held} new")
                    } else {
                        String::new()
                    }
                )),
        );
        if page.pages > 1 {
            let last = page.pages - 1;
            let index = page.index;
            let step = |id: &'static str,
                        glyph: &'static str,
                        label: &'static str,
                        to: usize,
                        enabled: bool| {
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .role(Role::Button)
                    .aria_label(label)
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .when(!enabled, |d| d.opacity(0.35))
                    .when(enabled, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(content(0.08)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.page = to;
                                cx.notify();
                            }))
                    })
                    .child(icon(glyph, 13.).text_color(content(0.7)))
            };
            bar = bar.child(step(
                "git-page-prev",
                "chevron-left",
                "Previous page",
                index.saturating_sub(1),
                index > 0,
            ));
            // At most five numbers, around the current page.
            let from = index.saturating_sub(2).min(page.pages.saturating_sub(5));
            for n in from..(from + 5).min(page.pages) {
                bar = bar.child(
                    div()
                        .id(SharedString::from(format!("git-page-{n}")))
                        .debug_selector(move || format!("git-page-{n}"))
                        .role(Role::Button)
                        .aria_label(format!("Page {}", n + 1))
                        .aria_selected(n == index)
                        .min_w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .cursor_pointer()
                        .when(n == index, |d| d.bg(content(0.10)).text_color(content(1.)))
                        .hover(|s| s.bg(content(0.08)))
                        .child((n + 1).to_string())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.page = n;
                            cx.notify();
                        })),
                );
            }
            bar = bar.child(step(
                "git-page-next",
                "chevron-right",
                "Next page",
                (index + 1).min(last),
                index < last,
            ));
        }
        bar.into_any_element()
    }
}
