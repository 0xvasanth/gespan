//! The pages a window shows instead of a chat: Home, My tasks, Pull requests,
//! Notes, Automations, Flows and Board. What a page is lives in
//! `workspace::page_spec`; what it does on screen in `page`. This file is
//! the shell's only per-page list: which field holds a page, how it opens,
//! and whether settings let it show. Every match is exhaustive, so a new
//! page is a compile error here until it has its arms.
use super::*;
use crate::workspace::AppView;
mod page;
#[cfg(test)]
mod tests;

pub(crate) use page::PageHandle;

impl Shell {
    /// The page's view, once it has been opened.
    pub(super) fn page(&self, view: AppView) -> Option<&dyn PageHandle> {
        match view {
            AppView::Home => self.home.as_ref().map(|page| page as &dyn PageHandle),
            AppView::MyTasks => self.my_tasks.as_ref().map(|page| page as &dyn PageHandle),
            AppView::Inbox => self.inbox.as_ref().map(|page| page as &dyn PageHandle),
            AppView::Notes => self.notes.as_ref().map(|page| page as &dyn PageHandle),
            AppView::Automations => self
                .automations
                .as_ref()
                .map(|page| page as &dyn PageHandle),
            AppView::Flows => self.flows.as_ref().map(|page| page as &dyn PageHandle),
            AppView::Board => self.board.as_ref().map(|page| page as &dyn PageHandle),
        }
    }

    pub(super) fn active_page(&self) -> Option<&dyn PageHandle> {
        self.active_app_view.and_then(|view| self.page(view))
    }

    /// The active page's list card, drawn left of the content card. Settings
    /// and a Pilot take the content card's place, so they hide it.
    pub(super) fn page_side_card(&self, cx: &App) -> Option<gpui::AnyView> {
        if self.settings.is_some() || self.pilot_active(cx) {
            return None;
        }
        self.active_page()?.side_card(cx)
    }

    /// Opens a page. Each takes different data in, so opening stays a
    /// method per page.
    pub(super) fn open_page(&mut self, view: AppView, window: &mut Window, cx: &mut Context<Self>) {
        match view {
            AppView::Home => self.open_home(window, cx),
            AppView::MyTasks => self.open_my_tasks(window, cx),
            AppView::Inbox => self.open_inbox(window, cx),
            AppView::Notes => self.open_notes(window, cx),
            AppView::Automations => self.open_automations(window, cx),
            AppView::Flows => self.open_flows(window, cx),
            AppView::Board => self.open_board(window, cx),
        }
    }

    /// Whether settings let the page show anywhere: its title tab, the rail.
    pub(super) fn page_enabled(&self, view: AppView, cx: &App) -> bool {
        let preferences = &self.workspace.preferences;
        match view {
            AppView::Notes => preferences.notes,
            AppView::Board => preferences.board,
            AppView::Flows => crate::flows::visible(cx),
            AppView::Home | AppView::MyTasks | AppView::Inbox | AppView::Automations => true,
        }
    }

    /// Whether the rail lists the page: two have a sidebar switch of their own.
    pub(super) fn rail_shown(&self, view: AppView, cx: &App) -> bool {
        self.page_enabled(view, cx)
            && match view {
                AppView::Inbox => self.workspace.sidebar_inbox_visible,
                AppView::Automations => self.workspace.sidebar_automations_visible,
                AppView::Home
                | AppView::MyTasks
                | AppView::Notes
                | AppView::Flows
                | AppView::Board => true,
            }
    }
}
