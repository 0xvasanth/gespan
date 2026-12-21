//! The composer's rows as V3 draws them. Inside the box: attach, the agent
//! with its model, where the chat runs, then dictation and send at the end.
//! Under the box the workspace bar carries the branch, the access mode and
//! the keys that send.
use super::*;

/// The keys the bar under the composer names while nothing else speaks there.
pub(crate) const SEND_KEYS: &str = "↵ send · ⇧↵ new line";

/// This computer, as the composer and the Overview name it.
pub(crate) const LOCAL_MACHINE: &str = if cfg!(target_os = "macos") {
    "This Mac"
} else {
    "This computer"
};

/// Where a chat's turns run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Machine {
    Local,
    /// A remote environment, by the id its paths carry.
    Remote(String),
}

impl Machine {
    pub(crate) fn of(cwd: &str) -> Self {
        match gespan_core::remote::parse_remote_path(cwd) {
            Some(path) => Self::Remote(path.environment_id),
            None => Self::Local,
        }
    }
    pub(crate) fn name(&self) -> SharedString {
        match self {
            Self::Local => LOCAL_MACHINE.into(),
            Self::Remote(id) => crate::pickers::machine_name(id)
                .unwrap_or_else(|| id.clone())
                .into(),
        }
    }
    /// The quiet word after the name.
    pub(crate) fn reach(&self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Remote(_) => "Remote",
        }
    }
    pub(crate) fn icon(&self) -> &'static str {
        match self {
            Self::Local => "computer",
            Self::Remote(_) => "server",
        }
    }
}

/// The agent pill's words: the provider, then its model.
pub(crate) fn agent_label(kind: Kind, model: &str) -> String {
    match model.trim() {
        "" => kind.label().to_owned(),
        model => format!("{} · {model}", kind.label()),
    }
}

/// The access pill's glyph for a mode.
fn access_icon(access: AccessMode) -> &'static str {
    match access {
        AccessMode::FullAccess => "shield-alert",
        AccessMode::AutoAcceptEdits => "pencil-edit",
        AccessMode::Auto => "sparkles",
        AccessMode::ReadOnly | AccessMode::Supervised => "square-lock",
    }
}

impl Conversation {
    /// The toolbar inside the composer box.
    pub(super) fn composer_toolbar(
        &mut self,
        has_value: bool,
        trigger_effort: Option<SharedString>,
        controls: Vec<AnyElement>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let machine = Machine::of(&self.summary.cwd);
        div()
            .debug_selector(|| "composer-toolbar".into())
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .pb(px(10.))
            .child(self.add_pill(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(self.agent_pill(trigger_effort, cx))
                    .children(controls)
                    .child(machine_chip(&machine))
                    .children(self.browser_pill(cx)),
            )
            .child(dictation::mic_button(
                &self.dictation,
                &self.input,
                dictation::MicStyle::Pill,
                cx,
            ))
            .child(self.action(has_value, window, cx))
            .into_any_element()
    }

    fn add_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        tool_pill("composer-add", "Add files or choose a mode")
            .aria_expanded(self.menu_is(ComposerMenu::Add))
            .when(self.menu_is(ComposerMenu::Add), |d| d.bg(content(0.2)))
            .child(self.add_anchor.probe())
            .on_click(
                cx.listener(|this, _, window, cx| this.toggle_menu(ComposerMenu::Add, window, cx)),
            )
            .w(px(26.))
            .justify_center()
            .text_color(content(0.5))
            .child(
                icon("plus", 14.)
                    .text_color(content(0.5))
                    .group_hover("composer-add", |s| s.text_color(content(1.))),
            )
            .into_any_element()
    }

    /// The agent and its model: one pill that opens the model menu.
    fn agent_pill(&self, effort: Option<SharedString>, cx: &mut Context<Self>) -> AnyElement {
        let kind = Kind::from_id(&self.summary.provider);
        let no_agent = self.no_agent_hint(cx);
        let open = self.menu_is(ComposerMenu::Model)
            || self.menu_is(ComposerMenu::Recent)
            || self.pilot_ui.models.is_some();
        tool_pill("composer-model", "Model")
            .debug_selector(|| "composer-model".into())
            .when_some(no_agent, |d, hint| {
                d.aria_description(hint)
                    .opacity(0.5)
                    .tooltip(move |_, cx| cx.new(|_| HintTooltip(hint)).into())
            })
            .min_w_0()
            .max_w(px(260.))
            .flex_shrink(1.)
            .aria_label(format!(
                "{}, {}{}",
                kind.label(),
                self.model_label(),
                effort
                    .as_ref()
                    .map(|effort| format!(", effort {effort}"))
                    .unwrap_or_default()
            ))
            .child(self.model_anchor.probe())
            .aria_expanded(open)
            .on_click(cx.listener(|this, _, window, cx| {
                // Disabled: it leads to where a CLI is set up.
                if this.no_agent_hint(cx).is_some() {
                    this.open_agent_settings(window, cx);
                } else {
                    this.toggle_menu(ComposerMenu::Model, window, cx)
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_recent_models(window, cx)
                }),
            )
            .child(provider_icon(&self.summary.provider, 16.))
            .child(pill_label(agent_label(kind, &self.model_label())))
            .when_some(effort, |d, effort| {
                d.child(
                    div()
                        .debug_selector(|| "composer-model-effort".into())
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(content(0.5))
                        .child(effort),
                )
            })
            .child(icon("chevron-down", 12.))
            .into_any_element()
    }

    /// The access mode, in the bar under the composer.
    pub(super) fn access_trigger(&self, cx: &mut Context<Self>) -> AnyElement {
        let access = self.settings.access;
        let full = access == AccessMode::FullAccess;
        quiet_chip("composer-access", 24.)
            .role(Role::Button)
            .aria_label(format!("Access, {}", access.label()))
            .aria_expanded(self.menu_is(ComposerMenu::Access))
            .group("composer-access")
            .cursor_pointer()
            .rounded_md()
            .text_size(px(12.))
            .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.access_anchor.probe())
            .on_click(
                cx.listener(|this, _, window, cx| {
                    this.toggle_menu(ComposerMenu::Access, window, cx)
                }),
            )
            .child(icon(access_icon(access), 14.).text_color(if full {
                tint(AMBER_400, 0.9)
            } else {
                content(0.55)
            }))
            .child(access.label())
            .child(icon("chevron-down", 12.))
            .into_any_element()
    }

    /// The keys that send, at the bar's end while it has nothing else to say.
    pub(super) fn send_keys_hint(&self) -> Option<AnyElement> {
        let quiet = !self.busy && !self.loading && self.status == "Ready";
        quiet.then(|| {
            div()
                .debug_selector(|| "composer-send-keys".into())
                // The first thing to give way in a narrow chat.
                .flex_shrink(1.)
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .text_color(content(0.36))
                .child(SEND_KEYS)
                .into_any_element()
        })
    }
}

/// The shape the composer's quiet controls share: a glyph and a few muted
/// words, no fill until hovered. The access trigger and the machine chip are
/// both one; the next quiet control should be too.
fn quiet_chip(id: &'static str, height: f32) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .flex_shrink_0()
        .h(px(height))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_color(content(0.55))
}

/// Where the chat runs: a quiet chip, since a chat never moves machines.
fn machine_chip(machine: &Machine) -> AnyElement {
    quiet_chip("composer-machine", 26.)
        .role(Role::Status)
        .aria_label(format!("Runs on {}", machine.name()))
        .text_size(px(11.))
        .child(icon(machine.icon(), 14.).text_color(content(0.55)))
        .child(machine.name())
        .into_any_element()
}

#[cfg(test)]
impl Conversation {
    pub(crate) fn set_branch_for_test(&mut self, branch: &str) {
        self.branch = Some(branch.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::store::Store;
    use gpui::{
        Bounds, TestAppContext, VisualTestContext, WindowBounds, WindowOptions, point, size,
    };
    use std::sync::Mutex;

    fn chat(cx: &mut TestAppContext) -> gpui::WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let mut summary = store.create("claude", "/work/gespan").unwrap();
        summary.has_messages = true;
        let store = Arc::new(Mutex::new(store));
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        point(px(0.), px(0.)),
                        size(px(900.), px(700.)),
                    ))),
                    ..Default::default()
                },
                |_, cx| cx.new(|cx| Conversation::new(summary, store, cx)),
            )
            .unwrap()
        })
    }

    fn settle(
        window: gpui::WindowHandle<Conversation>,
        visual: &mut VisualTestContext,
        busy: bool,
    ) {
        window
            .update(visual, |c, _, cx| {
                c.loaded = true;
                c.busy = busy;
                c.status = "Ready".into();
                cx.notify();
            })
            .unwrap();
        visual.run_until_parked();
        visual.refresh().unwrap();
    }

    #[gpui::test]
    fn the_toolbar_ends_with_dictation_and_send_and_access_moves_under_the_box(
        cx: &mut TestAppContext,
    ) {
        let window = chat(cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        settle(window, visual, false);
        let [boxed, model, machine, mic, send, access] = [
            "composer-box",
            "composer-model",
            "composer-machine",
            "composer-mic",
            "send-or-stop",
            "composer-access",
        ]
        .map(|name| {
            visual
                .debug_bounds(name)
                .unwrap_or_else(|| panic!("{name}"))
        });
        // Attach, the agent, then where it runs, left to right.
        assert!(
            machine.left() >= model.right(),
            "{machine:?} after {model:?}"
        );
        // Dictation sits just before send, at the toolbar's end.
        assert!(mic.left() >= machine.right(), "{mic:?} after {machine:?}");
        assert!(mic.right() <= send.left(), "{mic:?} before {send:?}");
        assert!(send.right() <= boxed.right());
        // The access mode is in the bar under the box, not in it.
        assert!(access.top() >= boxed.bottom(), "{access:?} under {boxed:?}");
        assert!(visual.debug_bounds("composer-send-keys").is_some());
    }

    #[gpui::test]
    fn the_send_keys_step_aside_while_the_agent_works(cx: &mut TestAppContext) {
        let window = chat(cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        settle(window, visual, true);
        assert!(visual.debug_bounds("composer-send-keys").is_none());
        settle(window, visual, false);
        assert!(visual.debug_bounds("composer-send-keys").is_some());
        // A status worth reading takes the hint's place.
        window
            .update(visual, |c, _, cx| {
                c.status = "Reconnecting…".into();
                cx.notify();
            })
            .unwrap();
        visual.run_until_parked();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("composer-send-keys").is_none());
    }

    #[test]
    fn local_folders_run_on_this_computer_and_remote_paths_on_their_environment() {
        assert_eq!(Machine::of("/Users/me/repo"), Machine::Local);
        assert_eq!(Machine::of("C:/repo"), Machine::Local);
        let devbox = Machine::of("remote://devbox/home/me/repo");
        assert_eq!(devbox, Machine::Remote("devbox".into()));
        assert_eq!(devbox.name().as_ref(), "devbox");
        assert_eq!(devbox.reach(), "Remote");
        assert_eq!(Machine::Local.name().as_ref(), LOCAL_MACHINE);
        assert_eq!(Machine::Local.reach(), "Local");
        // A remote prefix without an environment is not a machine.
        assert_eq!(Machine::of("remote:///repo"), Machine::Local);
    }

    #[test]
    fn the_agent_pill_names_the_provider_then_its_model() {
        assert_eq!(
            agent_label(Kind::Claude, "Opus 4.5"),
            "Claude Code · Opus 4.5"
        );
        assert_eq!(agent_label(Kind::Codex, "GPT-5"), "Codex · GPT-5");
        // No model yet: the provider alone, never a dangling separator.
        assert_eq!(agent_label(Kind::Claude, "  "), "Claude Code");
    }
}
