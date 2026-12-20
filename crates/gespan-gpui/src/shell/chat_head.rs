//! What a chat adds to the page head (V3): its branch with the changes on
//! it, and quick ways to the chat's files and terminal. It also tells the
//! side panel which chat its Overview describes.
use super::page_head::Here;
use super::tab_status::TabStatus;
use super::*;
use crate::right_panel::RightTab;

impl Shell {
    /// The chat whose Overview the side panel shows, with what it is doing:
    /// the active pane's, while a chat (not a page, a Pilot or Settings)
    /// fills the content panel.
    pub(super) fn overview_chat(&self, cx: &App) -> Option<(Entity<Conversation>, TabStatus)> {
        if self.app_view_open() || self.settings.is_some() || self.pilot_active(cx) {
            return None;
        }
        let pane = self.workspace.active?;
        let chat = self
            .sessions
            .get(&self.workspace.session_for_pane(pane))
            .filter(|chat| chat.read(cx).settings.pilot.is_none())?;
        let tab = self.workspace.active_tab()?;
        Some((chat.clone(), self.tab_status(tab, cx)))
    }

    /// After any chat changes: the page head redraws, and the Overview takes
    /// the tab's new state, even when the chat is another split pane's.
    pub(super) fn chat_chrome_changed(&mut self, cx: &mut Context<Self>) {
        self.invalidate_chrome(cx);
        self.sync_right_panel(cx);
    }

    /// The page head is cached, so a chat whose branch moves without a
    /// finished turn (a git refresh, a new base) redraws it.
    pub(super) fn observe_chat_branch(
        &mut self,
        view: &Entity<Conversation>,
        cx: &mut Context<Self>,
    ) {
        let seen = std::cell::RefCell::new(view.read(cx).workspace_branch());
        self.observations
            .push(cx.observe(view, move |this, view, cx| {
                let branch = view.read(cx).workspace_branch();
                if *seen.borrow() != branch {
                    seen.replace(branch);
                    this.tabs_frame.update(cx, |_, cx| cx.notify());
                }
            }));
    }

    /// The branch pill and the Files and Terminal buttons, for a chat.
    pub(super) fn chat_head_tools(
        &self,
        here: &Here,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Here::Chat(_) = here else {
            return None;
        };
        // The focused pane's chat, whose checkout `self.git` follows, so the
        // branch and its counts always come from the same place.
        let pane = self.workspace.active?;
        let chat = self.sessions.get(&self.workspace.session_for_pane(pane))?;
        let chat = chat.read(cx);
        let branch = chat.workspace_branch();
        // A new worktree's draft names the base it will be cut from; the
        // checkout's changes won't be in it, so it shows none.
        let drafting_worktree = !chat.summary.has_messages && chat.settings.new_worktree;
        let counts = if drafting_worktree {
            Vec::new()
        } else {
            crate::right_panel::changes_stat(self.git.read(cx).stats.as_ref())
        };
        let shown: Vec<HeadTool> = HeadTool::ALL
            .into_iter()
            .filter(|tool| self.head_tool_shown(*tool, cx))
            .collect();
        let tools: Vec<AnyElement> = shown.into_iter().map(|t| self.head_tool(t, cx)).collect();
        Some(
            div()
                .flex_shrink_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .mr(px(8.))
                .children(branch.map(|branch| branch_pill(branch, counts)))
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .p(px(2.))
                        .rounded(px(10.))
                        .bg(content(0.04))
                        .children(tools),
                )
                .into_any_element(),
        )
    }

    fn head_tool_shown(&self, tool: HeadTool, cx: &App) -> bool {
        match tool {
            // Nothing to show without a folder: the panel would not open.
            HeadTool::Files => self.git.read(cx).available(),
            HeadTool::Terminal => !self.workspace.project.starts_with("remote://"),
        }
    }

    fn head_tool_on(&self, tool: HeadTool, cx: &App) -> bool {
        match tool {
            HeadTool::Files => {
                self.workspace.right_panel_open
                    && self
                        .right_panel
                        .as_ref()
                        .is_some_and(|p| p.read(cx).tab() == RightTab::Files)
            }
            // Wherever the terminal lives (dock or panel), as the footer says.
            HeadTool::Terminal => self.dock_open(cx),
        }
    }

    fn head_tool(&self, tool: HeadTool, cx: &mut Context<Self>) -> AnyElement {
        let (id, label, glyph) = tool.facts();
        let on = self.head_tool_on(tool, cx);
        icon_button(id, label, glyph)
            .debug_selector(move || id.into())
            .aria_selected(on)
            .when(on, |d| d.bg(content(0.08)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| match tool {
                HeadTool::Files => this.toggle_chat_files(window, cx),
                // As the Toggle Terminal shortcut: title bar terminals open a
                // new tab; the dock and panel toggle.
                HeadTool::Terminal if this.terminal_in_title() => {
                    this.new_title_terminal(window, cx)
                }
                HeadTool::Terminal => this.toggle_terminal(window, cx),
            }))
            .into_any_element()
    }

    /// Opens the side panel on the chat's files, or closes it when it
    /// already shows them.
    pub(super) fn toggle_chat_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_right_panel(window, cx);
        let Some(panel) = self.right_panel.clone() else {
            return;
        };
        if self.workspace.right_panel_open && panel.read(cx).tab() == RightTab::Files {
            self.set_right_panel_open(false, window, cx);
            return;
        }
        panel.update(cx, |p, cx| p.select(RightTab::Files, cx));
        self.set_right_panel_open(true, window, cx);
        panel.update(cx, |p, cx| p.focus_pane(window, cx));
        self.tabs_frame.update(cx, |_, cx| cx.notify());
    }
}

/// The quick buttons after a chat's branch, in order. The next one (say a
/// browser) is a variant here plus its arms in the matches below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadTool {
    Files,
    Terminal,
}

impl HeadTool {
    const ALL: [HeadTool; 2] = [HeadTool::Files, HeadTool::Terminal];

    /// Its element id (and test selector), label and glyph.
    fn facts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Files => ("page-head-files", "Files", "folder"),
            Self::Terminal => ("page-head-terminal", "Terminal", "terminal"),
        }
    }
}

/// The chat's branch in a quiet mono pill, with its changes after it.
fn branch_pill(branch: String, counts: Vec<(String, u32)>) -> AnyElement {
    div()
        .debug_selector(|| "page-head-branch".into())
        .flex_shrink_1()
        .min_w_0()
        .max_w(px(260.))
        .h(px(28.))
        .px(px(10.))
        .rounded(px(8.))
        .bg(content(0.05))
        .flex()
        .items_center()
        .gap(px(7.))
        .font_family(crate::fonts::monospace())
        .text_size(px(11.5))
        .text_color(content(0.74))
        .child(icon("git-branch", 14.).text_color(content(0.6)))
        .child(div().min_w_0().truncate().child(branch))
        .children(counts.into_iter().map(|(text, color)| {
            div()
                .flex_shrink_0()
                .text_color(gpui::rgb(color))
                .child(text)
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::overview::NEW_WORKTREE;
    use crate::workspace::AppView;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};

    fn shell(cx: &mut TestAppContext) -> WindowHandle<Shell> {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (window, _, _) = crate::shell::tests::window(cx);
        window
    }

    fn active_chat(shell: &Shell) -> Entity<Conversation> {
        shell.sessions[&shell.workspace.active.unwrap()].clone()
    }

    fn redraw(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.refresh().unwrap();
    }

    #[gpui::test]
    fn a_chat_heads_its_branch_and_opens_and_closes_its_files(cx: &mut TestAppContext) {
        let window = shell(cx);
        window
            .update(cx, |shell, _, cx| {
                active_chat(shell).update(cx, |c, cx| {
                    c.set_branch_for_test("glass-home");
                    cx.notify();
                });
                shell.tabs_frame.update(cx, |_, cx| cx.notify());
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        redraw(visual);
        let head = visual.debug_bounds("page-head").unwrap();
        let branch = visual.debug_bounds("page-head-branch").unwrap();
        assert!(branch.top() >= head.top() && branch.bottom() <= head.bottom());
        let files = visual.debug_bounds("page-head-files").unwrap();
        visual.simulate_click(files.center(), Default::default());
        redraw(visual);
        window
            .update(visual, |shell, _, cx| {
                assert!(shell.workspace.right_panel_open);
                let panel = shell.right_panel.clone().unwrap();
                assert_eq!(panel.read(cx).tab(), RightTab::Files);
            })
            .unwrap();
        // A second press closes what the first opened.
        let files = visual.debug_bounds("page-head-files").unwrap();
        visual.simulate_click(files.center(), Default::default());
        redraw(visual);
        window
            .update(visual, |shell, _, _| {
                assert!(!shell.workspace.right_panel_open)
            })
            .unwrap();
    }

    #[gpui::test]
    fn the_head_redraws_when_a_chat_branch_moves_without_a_turn(cx: &mut TestAppContext) {
        let window = shell(cx);
        let set = |window: WindowHandle<Shell>, cx: &mut TestAppContext, branch: &str| {
            let branch = branch.to_owned();
            window
                .update(cx, |shell, _, cx| {
                    // Only the chat notifies, as a git refresh does.
                    active_chat(shell).update(cx, |c, cx| {
                        c.set_branch_for_test(&branch);
                        cx.notify();
                    });
                })
                .unwrap();
        };
        set(window, cx, "a");
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        redraw(visual);
        let short = visual.debug_bounds("page-head-branch").unwrap().size.width;
        set(window, visual, "a-much-longer-branch-name");
        redraw(visual);
        let long = visual.debug_bounds("page-head-branch").unwrap().size.width;
        assert!(
            long > short,
            "the cached head shows the new branch: {short:?} -> {long:?}"
        );
    }

    #[gpui::test]
    fn the_terminal_button_opens_the_terminal_where_it_lives(cx: &mut TestAppContext) {
        let window = shell(cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        redraw(visual);
        let terminal = visual.debug_bounds("page-head-terminal").unwrap();
        visual.simulate_click(terminal.center(), Default::default());
        redraw(visual);
        window
            .update(visual, |shell, _, cx| {
                assert!(shell.dock_open(cx));
                assert!(shell.head_tool_on(HeadTool::Terminal, cx));
                // A remote project has no terminal here.
                let project = std::mem::replace(
                    &mut shell.workspace.project,
                    "remote://devbox/home/me/ae".into(),
                );
                assert!(!shell.head_tool_shown(HeadTool::Terminal, cx));
                shell.workspace.project = project;
            })
            .unwrap();
    }

    #[gpui::test]
    fn pages_have_no_branch_pill(cx: &mut TestAppContext) {
        let window = shell(cx);
        window
            .update(cx, |shell, window, cx| {
                shell.show_app_view(AppView::Home, window, cx)
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        redraw(visual);
        assert!(visual.debug_bounds("page-head-branch").is_none());
        assert!(visual.debug_bounds("page-head-files").is_none());
    }

    #[gpui::test]
    fn the_overview_leads_the_side_panel_while_a_chat_is_in_front(cx: &mut TestAppContext) {
        let window = shell(cx);
        window
            .update(cx, |shell, window, cx| {
                shell.toggle_right_panel(window, cx);
                shell.ensure_right_panel(window, cx);
                shell.sync_right_panel(cx);
                let panel = shell.right_panel.clone().unwrap();
                assert_eq!(panel.read(cx).tabs(cx)[0], RightTab::Overview);
                panel.update(cx, |p, cx| p.select(RightTab::Overview, cx));
                // A page takes the chat away: Explorer stands in.
                shell.show_app_view(AppView::Home, window, cx);
                assert!(!panel.read(cx).tabs(cx).contains(&RightTab::Overview));
                assert_eq!(panel.read(cx).tab(), RightTab::Files);
            })
            .unwrap();
        window
            .update(cx, |shell, window, cx| {
                // Back on the chat, the Overview it showed comes back.
                let id = shell.workspace.active.unwrap();
                shell.activate_session(id, window, cx);
                let panel = shell.right_panel.clone().unwrap();
                assert_eq!(panel.read(cx).tab(), RightTab::Overview);
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        redraw(visual);
        assert!(visual.debug_bounds("chat-overview").is_some());
        assert!(visual.debug_bounds("overview-agent").is_some());
    }

    #[gpui::test]
    fn the_overview_says_what_the_page_head_says(cx: &mut TestAppContext) {
        let window = shell(cx);
        window
            .update(cx, |shell, _, cx| {
                let (chat, state) = shell.overview_chat(cx).unwrap();
                assert_eq!(state, TabStatus::Idle);
                let facts = chat.read(cx).overview_facts(state, cx);
                assert!(facts.agent.starts_with("Claude Code"), "{}", facts.agent);
                chat.update(cx, |c, _| c.busy = true);
                let tab = shell.workspace.active_tab().unwrap();
                let (_, state) = shell.overview_chat(cx).unwrap();
                assert_eq!(state, shell.tab_status(tab, cx));
                assert_eq!(state, TabStatus::Working);
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_new_worktree_names_only_the_branch_it_is_cut_from(cx: &mut TestAppContext) {
        let window = shell(cx);
        window
            .update(cx, |shell, _, cx| {
                let chat = active_chat(shell);
                chat.update(cx, |c, _| {
                    c.summary.has_messages = false;
                    c.settings.new_worktree = true;
                    c.settings.worktree_base = Some("main".into());
                });
                let facts = chat.read(cx).overview_facts(TabStatus::Idle, cx);
                assert_eq!(facts.branch.as_deref(), Some(NEW_WORKTREE));
                assert_eq!(facts.base.as_deref(), Some("main"));
                // After its first turn the chat has a branch of its own.
                chat.update(cx, |c, _| {
                    c.summary.has_messages = true;
                    c.set_branch_for_test("feature");
                });
                let facts = chat.read(cx).overview_facts(TabStatus::Idle, cx);
                assert_eq!(facts.branch.as_deref(), Some("feature"));
                assert_eq!(facts.base, None);
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_tab_picked_while_no_chat_is_in_front_is_kept(cx: &mut TestAppContext) {
        let window = shell(cx);
        window
            .update(cx, |shell, window, cx| {
                shell.toggle_right_panel(window, cx);
                shell.ensure_right_panel(window, cx);
                shell.sync_right_panel(cx);
                let panel = shell.right_panel.clone().unwrap();
                panel.update(cx, |p, cx| p.select(RightTab::Overview, cx));
                shell.show_app_view(AppView::Home, window, cx);
                panel.update(cx, |p, cx| p.select(RightTab::Graph, cx));
                let id = shell.workspace.active.unwrap();
                shell.activate_session(id, window, cx);
                assert_eq!(panel.read(cx).tab(), RightTab::Graph);
            })
            .unwrap();
    }
}
