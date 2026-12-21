//! The page header (V3): the top of the content panel says where you are,
//! with search, the page's menu and the side panel toggle at its end. It
//! replaces the title strip and its tabs: the left nav is where you switch.
use super::*;
use crate::workspace::{AppView, TitleTab};

/// The header's height inside the content panel.
pub(super) const PAGE_HEAD_HEIGHT: f32 = 48.;
/// Before the header's first mark, as the design draws it.
const LEAD: f32 = 18.;
/// After the window's navigation, while it floats over the header.
const AFTER_NAVIGATION: f32 = 6.;
/// The project's mark beside a chat's title.
const PROJECT_MARK: f32 = 16.;

/// What the content panel shows, as the header names it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Here {
    Settings,
    Page(AppView),
    Pilot(String),
    Chat(i64),
    /// A project with nothing open yet, while its first chat is created.
    Nothing,
}

impl Shell {
    pub(super) fn here(&self, cx: &App) -> Here {
        if self.settings.is_some() {
            return Here::Settings;
        }
        match self.active_title_tab(cx) {
            Some(TitleTab::App(view)) => Here::Page(view),
            Some(TitleTab::Pilot { id, .. }) => Here::Pilot(id),
            Some(TitleTab::Session(id)) => Here::Chat(id),
            None => Here::Nothing,
        }
    }

    /// Room the header leaves at its start for the window's navigation,
    /// which floats over its corner while the sidebar is closed. A page's
    /// list card holds that corner instead (`page_side_frame`), so then none.
    pub(super) fn page_head_lead(&self, cx: &App) -> f32 {
        if self.page_side_card(cx).is_some() {
            return 0.;
        }
        if self.workspace.boxy_layout() {
            return self.strip_lead();
        }
        // The panel starts `pl` past the window's edge (`layout_body`).
        (self.strip_lead() - 6. * (1. - self.sidebar_fraction)).max(0.)
    }

    /// Room the head leaves at its end for client-drawn window controls.
    /// When the rounded side panel is open its card holds the window's
    /// corner instead, starting below the controls (`layout_body`).
    pub(super) fn head_controls(&self, cx: &App) -> f32 {
        let side_holds_corner = !self.workspace.boxy_layout()
            && self.workspace.right_panel_open
            && self.right_panel_shown(cx);
        if side_holds_corner {
            0.
        } else {
            self.window_controls
        }
    }

    /// The header across the top of the content panel.
    pub(super) fn page_head(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let lead = self.page_head_lead(cx);
        let here = self.here(cx);
        let row = div()
            .id("page-head")
            .debug_selector(|| "page-head".into())
            .role(Role::Banner)
            .w_full()
            .h(px(PAGE_HEAD_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(content(0.06))
            .when(lead > 0., |d| {
                d.child(titlebar_drag_area().w(px(lead)).flex_shrink_0())
            });
        if let Here::Settings = here
            && let Some(settings) = self.settings.clone()
        {
            let search = !self.settings_nav_visible;
            let header = settings.update(cx, |v, cx| v.header(false, search, cx));
            return row
                .when(lead <= 0., |d| d.pl(px(LEAD)))
                .pr(px(self.head_controls(cx)))
                .child(header)
                .into_any_element();
        }
        let (label, sub) = self.here_words(&here, cx);
        row.child(
            titlebar_drag_area()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(9.))
                .pl(px(if lead > 0. { AFTER_NAVIGATION } else { LEAD }))
                .text_size(px(13.5))
                .children(self.here_mark(&here, cx))
                .child(
                    div()
                        .debug_selector(|| "page-head-label".into())
                        .flex_shrink_0()
                        .max_w(px(520.))
                        .truncate()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(content(1.))
                        .child(label),
                )
                .when_some(sub, |d, sub| {
                    d.child(
                        div()
                            .debug_selector(|| "page-head-sub".into())
                            .min_w_0()
                            .truncate()
                            .text_color(content(0.54))
                            .child(sub),
                    )
                }),
        )
        .children(self.chat_head_tools(&here, cx))
        .child(self.page_head_tools(&here, cx))
        .child(self.panel_toggle(cx))
        .into_any_element()
    }

    /// The bold label and the muted words after it.
    pub(super) fn here_words(&self, here: &Here, cx: &App) -> (SharedString, Option<SharedString>) {
        match here {
            Here::Settings => ("Settings".into(), None),
            Here::Page(view) => (
                view.label().into(),
                match view {
                    AppView::Inbox => Some("every project".into()),
                    AppView::Home
                    | AppView::MyTasks
                    | AppView::Automations
                    | AppView::Flows
                    | AppView::Board
                    | AppView::Notes => None,
                },
            ),
            Here::Pilot(id) => {
                let label = self
                    .pilots
                    .as_ref()
                    .and_then(|m| m.read(cx).roster.get(id).map(|p| p.label()))
                    .unwrap_or_else(|| "Pilot".into());
                (label.into(), self.pilot_head_sub(id, cx))
            }
            Here::Chat(id) => {
                let status = self.tab_status(*id, cx);
                let sub = match status {
                    tab_status::TabStatus::Idle => None,
                    tab_status::TabStatus::NeedsYou | tab_status::TabStatus::Working => {
                        Some(status.label().into())
                    }
                };
                (self.tab_headline(*id, cx).into(), sub)
            }
            Here::Nothing => (
                self.appearance(&self.workspace.project)
                    .label(&self.workspace.project)
                    .into(),
                None,
            ),
        }
    }

    /// What leads the label: a page's glyph in its tint, a Pilot's mascot,
    /// or a chat's project mark and name.
    fn here_mark(&self, here: &Here, cx: &App) -> Vec<AnyElement> {
        match here {
            Here::Settings | Here::Nothing => Vec::new(),
            Here::Page(view) => vec![
                div()
                    .debug_selector(|| "page-head-glyph".into())
                    .size(px(20.))
                    .flex_shrink_0()
                    .rounded(px(6.))
                    .bg(content(0.07))
                    .border_1()
                    .border_color(content(0.08))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon(view.icon(), 14.).text_color(crate::theme::nav_tile_ink(view.label())),
                    )
                    .into_any_element(),
            ],
            Here::Pilot(id) => self
                .pilots
                .as_ref()
                .and_then(|m| {
                    m.read(cx).roster.get(id).map(|pilot| {
                        let id = id.clone();
                        div()
                            .debug_selector(move || format!("page-head-pilot-{id}"))
                            .flex_shrink_0()
                            .child(crate::pilots::avatar::avatar(
                                &pilot.mascot,
                                pilot.color,
                                "idle",
                                14.,
                                true,
                            ))
                            .into_any_element()
                    })
                })
                .into_iter()
                .collect(),
            Here::Chat(_) => {
                let project = &self.workspace.project;
                let appearance = self.appearance(project);
                vec![
                    div()
                        .debug_selector(|| "page-head-project".into())
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_color(content(0.64))
                        .child(crate::project_settings::project_icon(
                            &appearance,
                            project,
                            PROJECT_MARK,
                        ))
                        .child(appearance.label(project))
                        .child(div().text_color(content(0.36)).child("/"))
                        .into_any_element(),
                ]
            }
        }
    }

    /// Search and the page's menu, in one quiet group.
    fn page_head_tools(&self, here: &Here, cx: &mut Context<Self>) -> AnyElement {
        if let Here::Pilot(_) = here
            && let Some(close) = self.pilot_settings_close(cx)
        {
            return close;
        }
        // The menu the panel's tab had: pin, the closes, archive and delete.
        let target = match here {
            Here::Chat(_) | Here::Page(_) | Here::Pilot(_) => self
                .active_title_tab(cx)
                .map(|tab| self.tab_menu_target(&tab)),
            Here::Settings | Here::Nothing => None,
        };
        let more = self.page_head_more.clone();
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(10.))
            .bg(content(0.04))
            .child(
                icon_button("page-head-search", SEARCH_LABEL, "search")
                    .debug_selector(|| "page-head-search".into())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, window, cx| this.focus_search(window, cx))),
            )
            .when_some(target, |d, target| {
                d.child(
                    icon_button("page-head-more", "More", "more-horizontal")
                        .debug_selector(|| "page-head-more".into())
                        .child(more.probe())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let anchor = Anchor::Slot(this.page_head_more.clone());
                            this.open_menu(target.clone(), anchor, window, cx);
                        })),
                )
            })
            .into_any_element()
    }
}

/// The search button's name, with its shortcut.
const SEARCH_LABEL: &str = if cfg!(target_os = "macos") {
    "Search (⌘K)"
} else {
    "Search (Ctrl+K)"
};
