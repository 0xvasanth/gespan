//! Pinned tabs: pins lead the tab order, are skipped by the bulk closes and
//! survive ⌘W. The tab menu pins and unpins.
use super::*;
use crate::workspace::TitleTab;

impl Shell {
    pub(super) fn tab_pinned(&self, tab: &TitleTab) -> bool {
        self.workspace.pinned_tabs.contains(tab)
    }

    /// Pins `tab` to the end of the deck, or puts it back at the strip's
    /// left end.
    pub(super) fn toggle_pin_tab(&mut self, tab: TitleTab, cx: &mut Context<Self>) {
        if !self.workspace.title_order.contains(&tab) {
            return;
        }
        if self.tab_pinned(&tab) {
            self.workspace.pinned_tabs.retain(|t| *t != tab);
            // Unpinned, it rejoins the strip where the deck let go of it.
            self.reorder_title_tab(&tab, 0, cx);
        } else {
            self.workspace.pinned_tabs.push(tab);
        }
        self.persist(cx);
        self.tabs_frame.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    pub(super) fn tab_menu_target(&self, tab: &TitleTab) -> MenuTarget {
        match tab {
            TitleTab::Session(id) => MenuTarget::Tab(*id),
            TitleTab::Pilot { .. } => MenuTarget::PilotTab(tab.clone()),
            TitleTab::App(view) => MenuTarget::AppTab(*view),
        }
    }

    /// Every pinned tab of this window that can draw, from any project, in
    /// pin order. Pins are shared between windows, so another window's pin
    /// shows only once this window has that tab too.
    pub(super) fn pinned_visible(&self, cx: &App) -> Vec<TitleTab> {
        self.workspace
            .pinned_tabs
            .iter()
            .filter(|tab| self.workspace.title_order.contains(tab) && self.tab_drawable(tab, cx))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::window;
    use gpui::TestAppContext;

    fn add_session(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> i64 {
        let summary = locked(&shell.store)
            .unwrap()
            .create("codex", &shell.workspace.project)
            .unwrap();
        let id = summary.id;
        shell.add(summary, cx);
        let focus = shell.worktree_focus.get(&shell.workspace.project).cloned();
        shell.seed_worktree(id, focus.as_ref(), cx);
        shell.open(id, window, cx);
        id
    }

    #[gpui::test]
    fn pinned_tabs_lead_the_order_leave_the_strip_and_survive_bulk_closes(cx: &mut TestAppContext) {
        let (window, _, first) = window(cx);
        let (second, third) = window
            .update(cx, |shell, w, cx| {
                (add_session(shell, w, cx), add_session(shell, w, cx))
            })
            .unwrap();
        cx.run_until_parked();
        let (store, summaries, saved) = window
            .update(cx, |shell, w, cx| {
                let [a, b, c] = [first, second, third].map(TitleTab::Session);
                shell.run_menu(MenuTarget::Tab(third), "pin", None, w, cx);
                shell.run_menu(MenuTarget::Tab(second), "pin", None, w, cx);
                assert_eq!(shell.visible_tabs(cx), [c.clone(), b.clone(), a.clone()]);
                assert_eq!(shell.strip_tabs(cx), std::slice::from_ref(&a));
                // Dropping onto the strip counts only its own slots.
                shell.reorder_title_tab(&a, 0, cx);
                assert_eq!(shell.visible_tabs(cx), [c.clone(), b.clone(), a.clone()]);
                shell.run_menu(MenuTarget::Tab(first), "others", None, w, cx);
                assert_eq!(shell.visible_tabs(cx), [c.clone(), b.clone(), a.clone()]);
                shell.run_menu(MenuTarget::Tab(second), "unpin", None, w, cx);
                assert_eq!(shell.workspace.pinned_tabs, std::slice::from_ref(&c));
                assert_eq!(shell.strip_tabs(cx), [b.clone(), a.clone()]);
                let db = locked(&shell.store).unwrap();
                (
                    shell.store.clone(),
                    db.sessions().unwrap(),
                    serde_json::to_string(&shell.workspace).unwrap(),
                )
            })
            .unwrap();
        let restored = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Shell::new(store, summaries, "/work/gespan".into(), Some(saved), cx))
            })
            .unwrap()
        });
        cx.run_until_parked();
        restored
            .update(cx, |shell, w, cx| {
                assert_eq!(shell.workspace.pinned_tabs, [TitleTab::Session(third)]);
                shell.close(third, w, cx);
                assert!(shell.workspace.pinned_tabs.is_empty());
            })
            .unwrap();
    }

    #[gpui::test]
    fn cmd_w_leaves_a_pin_open_and_the_strip_keeps_a_blank_tab(cx: &mut TestAppContext) {
        let (window, _, first) = window(cx);
        cx.update(bind_keys);
        let second = window.update(cx, add_session).unwrap();
        window
            .update(cx, |shell, w, cx| {
                shell.toggle_pin_tab(TitleTab::Session(first), cx);
                shell.open(first, w, cx);
            })
            .unwrap();
        cx.run_until_parked();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        visual.simulate_keystrokes("secondary-w");
        visual.run_until_parked();
        window
            .update(visual, |shell, w, cx| {
                assert_eq!(shell.workspace.pinned_tabs, [TitleTab::Session(first)]);
                assert_eq!(shell.active_title_tab(cx), Some(TitleTab::Session(first)));
                // Closing the strip's last tab leaves a blank one, not the pin.
                shell.open(second, w, cx);
                shell.close_title_tabs(&[TitleTab::Session(second)], None, w, cx);
            })
            .unwrap();
        visual.run_until_parked();
        window
            .update(visual, |shell, _, cx| {
                let strip = shell.strip_tabs(cx);
                assert_eq!(strip.len(), 1);
                assert_eq!(shell.active_title_tab(cx), Some(strip[0].clone()));
            })
            .unwrap();
    }
}
