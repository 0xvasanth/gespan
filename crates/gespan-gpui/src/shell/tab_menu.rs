//! A title tab's context menu: what its bulk closes reach, and running its
//! actions.
use super::*;
use crate::workspace::TitleTab;
use gespan_core::files::path_key;

impl Shell {
    /// The tabs `tab`'s menu works over: this scope's, pins first. A tab
    /// another project shows on the strip works over the pins and that
    /// project's tabs instead, so its bulk closes never reach this one's.
    pub(super) fn menu_tabs(&self, tab: &TitleTab, cx: &App) -> Vec<TitleTab> {
        let tabs = self.visible_tabs(cx);
        if tabs.contains(tab) {
            return tabs;
        }
        let key = |tab: &TitleTab| self.tab_project(tab, cx).map(|p| path_key(&p));
        let project = key(tab);
        let strip = self
            .global_strip_tabs(cx)
            .into_iter()
            .filter(|entry| entry == tab || key(entry) == project);
        self.pinned_visible(cx).into_iter().chain(strip).collect()
    }

    pub(super) fn run_title_tab_menu(
        &mut self,
        tab: TitleTab,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tabs = self.menu_tabs(&tab, cx);
        let Some(index) = tabs.iter().position(|entry| *entry == tab) else {
            return;
        };
        if matches!(action, "pin" | "unpin") {
            self.toggle_pin_tab(tab, cx);
            return;
        }
        if action == "close" {
            if let Some(id) = tab.session() {
                self.close(id, window, cx);
            } else {
                self.close_title_tabs(&[tab], None, window, cx);
            }
            return;
        }
        // Like a browser's pinned tabs, these survive the bulk closes.
        let closing = tabs
            .into_iter()
            .enumerate()
            .filter(|(_, entry)| !self.workspace.pinned_tabs.contains(entry))
            .filter(|(ix, entry)| match action {
                "others" => *entry != tab,
                "right" => *ix > index,
                "left" => *ix < index,
                "all" => true,
                _ => false,
            })
            .map(|(_, entry)| entry)
            .collect::<Vec<_>>();
        self.close_title_tabs(&closing, (action == "others").then_some(tab), window, cx);
    }

    /// The items of `tab`'s context menu: pin, the closes, and for a session
    /// with messages, archive and delete.
    pub(super) fn title_tab_menu_items(&self, tab: &TitleTab, cx: &App) -> Vec<MenuItem> {
        let tabs = self.menu_tabs(tab, cx);
        let ix = tabs.iter().position(|entry| entry == tab).unwrap_or(0);
        let count = tabs.len();
        let closable = tab.session().is_none_or(|id| self.tab_can_close(id, cx));
        let pinned = self.tab_pinned(tab);
        let mut items = vec![
            MenuAction::new(
                if pinned { "unpin" } else { "pin" },
                if pinned { "Unpin Tab" } else { "Pin Tab" },
            )
            .into(),
            MenuItem::Separator,
            MenuAction::new("close", "Close Tab")
                .shortcut(format!("{MOD}W"))
                .disabled(!closable)
                .into(),
            MenuItem::Separator,
            MenuAction::new("others", "Close Other Tabs")
                .disabled(count < 2)
                .into(),
            MenuAction::new("right", "Close Tabs to the Right")
                .disabled(ix + 1 >= count)
                .into(),
            MenuAction::new("left", "Close Tabs to the Left")
                .disabled(ix == 0)
                .into(),
            MenuAction::new("all", "Close All Tabs")
                .shortcut(if cfg!(target_os = "macos") {
                    "⌘⇧W"
                } else {
                    "Ctrl+Shift+W"
                })
                .disabled(count < 2 && !closable)
                .into(),
        ];
        // Closing a tab keeps its session; archive also hides it from
        // the active history while preserving everything on disk.
        if let Some(id) = tab.session().filter(|id| {
            self.session_summaries.contains_key(id)
                && self.session_metadata(*id, cx).summary.has_messages
        }) {
            items.extend([
                MenuItem::Separator,
                MenuAction::new(
                    "archive",
                    if self.session_metadata(id, cx).summary.archived {
                        "Unarchive"
                    } else {
                        "Archive"
                    },
                )
                .into(),
                MenuAction::new("delete", "Delete").danger().into(),
            ]);
        }
        items
    }
}
