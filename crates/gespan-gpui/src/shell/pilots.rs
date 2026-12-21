use super::*;
use gespan_core::agent::Settings;
pub(crate) struct PilotSession {
    pub id: i64,
    pub title: String,
    pub cwd: String,
    pub busy: bool,
    pub has_messages: bool,
    pub updated_at: u64,
    pub needs_input: bool,
    /// Held, or waiting for its turn to resume: it has not finished.
    pub held: bool,
}
impl Shell {
    /// Pilot `id`'s tab in this project and worktree.
    pub(super) fn pilot_tab(&self, id: String) -> TitleTab {
        TitleTab::Pilot {
            id,
            project: self.workspace.project.clone(),
            worktree: self.working_copy().into(),
        }
    }

    pub(crate) fn close_pilot_tab(
        &mut self,
        tab: &TitleTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_title_tabs(std::slice::from_ref(tab), None, window, cx);
    }

    pub(crate) fn pilot_install_app(
        &mut self,
        summary: Session,
        settings: Settings,
        draft: bool,
        cx: &mut Context<Self>,
    ) {
        let id = summary.id;
        self.draft_sessions.insert(id);
        self.session_worktrees
            .insert(id, settings.worktree_cwd.clone());
        self.add_loaded(summary, cx);
        self.sessions[&id].update(cx, |view, cx| view.install_app_launch(settings, !draft, cx));
        self.invalidate_chrome(cx);
    }
    /// As a restart would: the store's session list omits hidden launches.
    #[cfg(test)]
    pub(crate) fn pilot_forget_session(&mut self, id: i64) {
        self.order.retain(|s| *s != id);
        self.session_summaries.remove(&id);
        self.sessions.remove(&id);
    }
    #[cfg(test)]
    pub(crate) fn pilot_manager(&self) -> Entity<crate::pilots::Pilots> {
        self.pilots.as_ref().unwrap().clone()
    }
    #[cfg(all(target_os = "macos", not(test)))]
    pub(crate) fn pilot_quick_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_quick_composer(window, cx);
    }
    /// Every Pilot's id and name, for pickers outside the Pilot views.
    pub(super) fn pilot_names(&self, cx: &App) -> Vec<(String, String)> {
        self.pilots
            .as_ref()
            .map(|pilots| pilots.read(cx).names())
            .unwrap_or_default()
    }
    /// A Pilot's Setup takes the full width: its right panel steps aside
    /// until Back to chat.
    pub(super) fn pilot_setup_open(&self, cx: &App) -> bool {
        self.pilots
            .as_ref()
            .is_some_and(|m| m.read(cx).setup_open())
    }
    /// The page head's words after Pilot `id`'s name.
    pub(crate) fn pilot_head_sub(&self, id: &str, cx: &App) -> Option<SharedString> {
        self.pilots.as_ref()?.read(cx).page_head_sub(id, cx)
    }
    /// While a Pilot's Settings is open the page head's tools give way to
    /// one close, back to its chat.
    pub(super) fn pilot_settings_close(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pilots = self.pilots.clone().filter(|m| m.read(cx).setup_open())?;
        Some(
            div()
                .flex_shrink_0()
                .p(px(2.))
                .rounded(px(10.))
                .bg(content(0.04))
                .child(
                    icon_button("pilot-setup-back", "Back to chat", "close")
                        .debug_selector(|| "pilot-setup-back".into())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            pilots.update(cx, |m, cx| m.close_setup(cx));
                        }),
                )
                .into_any_element(),
        )
    }
    pub(super) fn pilot_active(&self, cx: &App) -> bool {
        self.pilots
            .as_ref()
            .is_some_and(|m| m.read(cx).active.is_some())
    }
    // Called from the macOS menu-bar item, which tests and other systems don't build.
    #[cfg_attr(any(test, not(target_os = "macos")), allow(dead_code))]
    pub(crate) fn pilot_toggle_hold(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.hold_from_menu(cx);
    }
    #[cfg_attr(any(test, not(target_os = "macos")), allow(dead_code))]
    pub(crate) fn pilot_request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request_quit(window, cx);
    }
    pub(crate) fn pilot_session_views(&self, cx: &App) -> Vec<PilotSession> {
        // A Pilot's launches are usually hidden from the sidebar, so they are
        // known by summary only, outside the sidebar's order.
        let listed: HashSet<_> = self.order.iter().collect();
        let hidden = self
            .session_summaries
            .keys()
            .filter(|id| !listed.contains(id));
        self.order
            .iter()
            .chain(hidden)
            .map(|&id| {
                let metadata = self.session_metadata(id, cx);
                let live = self.sessions.get(&id).map(|v| v.read(cx));
                PilotSession {
                    id,
                    title: metadata.summary.title.clone(),
                    cwd: metadata.summary.cwd.clone(),
                    busy: metadata.busy || live.is_some_and(|v| v.pilot_external_pending()),
                    has_messages: metadata.summary.has_messages,
                    updated_at: metadata.summary.updated_at,
                    needs_input: metadata.needs_approval(),
                    held: self.session_held(id, live, cx),
                }
            })
            .collect()
    }
    /// Load the sessions a Pilot launched that the sidebar hides, so its panel
    /// can list and open them. They stay out of the sidebar.
    pub(crate) fn pilot_track_sessions(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        let missing: Vec<_> = ids
            .into_iter()
            .filter(|id| !self.session_summaries.contains_key(id) && !self.deleting.contains(id))
            .collect();
        if missing.is_empty() {
            return;
        }
        let store = self.store.clone();
        let work = cx.background_executor().spawn(async move {
            let store = locked(&store)?;
            Ok::<_, String>(
                missing
                    .into_iter()
                    .filter_map(|id| store.pilot_session(id).ok().flatten())
                    .collect::<Vec<_>>(),
            )
        });
        cx.spawn(async move |this, cx| {
            let Ok(found) = work.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                for summary in found {
                    if this.session_summaries.contains_key(&summary.id) {
                        continue;
                    }
                    this.sidebar_hidden_sessions.insert(summary.id);
                    this.session_summaries.insert(summary.id, summary);
                }
                if let Some(pilots) = &this.pilots {
                    pilots.update(cx, |_, cx| cx.notify());
                }
            });
        })
        .detach();
    }
    pub(crate) fn pilot_session_entity(&self, id: i64) -> Option<Entity<Conversation>> {
        self.sessions.get(&id).cloned()
    }
    pub(crate) fn pilot_ensure_session(
        &mut self,
        id: i64,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Conversation>> {
        self.ensure_session(id, cx)
    }
    pub(crate) fn pilot_groups(&self, project: &str) -> gespan_core::session_groups::Groups {
        self.groups.get(project).cloned().unwrap_or_default()
    }
    /// A project's groups if the sidebar has loaded them.
    pub(crate) fn pilot_loaded_groups(
        &self,
        project: &str,
    ) -> Option<gespan_core::session_groups::Groups> {
        self.groups.get(project).cloned()
    }
    pub(crate) fn pilot_apply_groups(
        &mut self,
        project: String,
        groups: gespan_core::session_groups::Groups,
        cx: &mut Context<Self>,
    ) {
        self.groups.insert(project, groups);
        self.invalidate_chrome(cx);
    }
    pub(crate) fn pilot_remove(
        &mut self,
        id: i64,
        delete: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if delete {
            self.delete_session(id, window, cx);
        } else if self.session_summaries.contains_key(&id)
            && !self.session_metadata(id, cx).summary.archived
        {
            self.toggle_archive(id, cx);
        }
    }
}
