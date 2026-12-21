//! A Pilot's Settings (V3): a page in the chat's place, in Settings' quiet
//! cards. Its title says whose it is, General, Soul and Memory sit beside it
//! as tabs, and the page head above names it "/ Settings" with a close.
use super::panels::{SettingsSection, project_machine};
use super::*;
use crate::popover::MenuItem;
use crate::settings::quiet::{self, Weight};
use gpui::{Div, FontWeight};

#[cfg(test)]
#[path = "settings_tests.rs"]
mod settings_tests;

/// The page's tabs, in order, with their labels and what each one holds.
pub(super) const SECTIONS: [(SettingsSection, &str, &str); 3] = [
    (
        SettingsSection::General,
        "General",
        "Who it is, what it may do, and where it works. Its soul and memory have their own tabs.",
    ),
    (
        SettingsSection::Soul,
        "Soul",
        "Who it is and how it works: SOUL.md, read before every run.",
    ),
    (
        SettingsSection::Memory,
        "Memory",
        "What it has learned: MEMORY.md and a note for each topic.",
    ),
];

/// The modes the page offers, with the word on each segment. What each one
/// lets the Pilot do is the chat's own picker's to say.
pub(super) const OFFERED: [(AccessMode, &str); 3] = [
    (AccessMode::Supervised, "Ask"),
    (AccessMode::Auto, "Auto"),
    (AccessMode::FullAccess, "Full"),
];

/// Whether the page has a segment for `mode`. Read-only and Auto-accept
/// edits are set from the chat's own picker and show lit after the three.
pub(super) fn offered(mode: AccessMode) -> bool {
    OFFERED.iter().any(|(m, _)| *m == mode)
}

/// What the chat's access picker says for the mode it has checked, with
/// its per-provider hints.
pub(super) fn checked_description(items: Vec<MenuItem>) -> Option<SharedString> {
    items.into_iter().find_map(|item| match item {
        MenuItem::Action(action) if action.checked => action.description,
        _ => None,
    })
}

/// A project row's description: where it lives, and on which machine.
pub(super) fn project_line(shown: &str, machine: &str) -> String {
    format!("{shown} · {machine}")
}

impl Pilots {
    /// A section that is a file (Soul, Memory): the title row, then the
    /// file's editor filling the rest under a hairline.
    fn document_section(
        &self,
        pilot: &Pilot,
        section: SettingsSection,
        file: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                quiet::page()
                    .flex_shrink_0()
                    .px(px(28.))
                    .pt(px(18.))
                    .pb(px(14.))
                    .child(self.settings_title(pilot, section, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(crate::glass::hairline())
                    .child(file),
            )
            .into_any_element()
    }

    /// The Settings page, while it is open.
    pub(super) fn setup_page(
        &mut self,
        pilot: &Pilot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let section = self.settings?;
        let body = match section {
            SettingsSection::General => div()
                .id("pilot-setup-general")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    quiet::page()
                        .px(px(28.))
                        .pt(px(18.))
                        .pb(px(32.))
                        .gap(px(14.))
                        .child(self.settings_title(pilot, section, cx))
                        .child(self.general_settings(pilot, cx)),
                )
                .into_any_element(),
            SettingsSection::Soul => {
                let file = self.soul_setup(pilot, cx);
                self.document_section(pilot, section, file, cx)
            }
            SettingsSection::Memory => {
                let file = self.memory_page(pilot, window, cx);
                self.document_section(pilot, section, file, cx)
            }
        };
        self.bind_settings_blurs(window, cx);
        Some(
            div()
                .id("pilot-settings-dialog")
                .debug_selector(|| "pilot-setup".into())
                .role(Role::Region)
                .track_focus(&self.settings_focus)
                .aria_label(format!("{} settings", pilot.label()))
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(body)
                .into_any_element(),
        )
    }

    /// The page's title (the Pilot's name and what the tab holds) with the
    /// General / Soul / Memory tabs at its end.
    fn settings_title(
        &self,
        pilot: &Pilot,
        section: SettingsSection,
        cx: &mut Context<Self>,
    ) -> Div {
        let subtitle = SECTIONS
            .iter()
            .find(|(s, _, _)| *s == section)
            .map_or("", |(_, _, d)| d);
        div()
            .debug_selector(|| "pilot-settings-title".into())
            .flex()
            .items_end()
            .gap(px(16.))
            .child(quiet::title(pilot.label(), subtitle))
            .child(
                quiet::segmented("pilot-settings-navigation", "Settings sections")
                    .debug_selector(|| "pilot-settings-navigation".into())
                    .role(Role::TabList)
                    .children(SECTIONS.iter().map(|&(tab, label, _)| {
                        let row_id = format!("pilot-settings-{label}");
                        quiet::option(SharedString::from(row_id.clone()), label, section == tab)
                            .debug_selector(move || row_id.clone())
                            .role(Role::Tab)
                            .h(px(28.))
                            .px(px(12.))
                            .text_size(px(12.5))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.save_open_file(cx);
                                this.settings = Some(tab);
                                window.focus(&this.settings_focus, cx);
                                cx.notify();
                            }))
                    })),
            )
    }

    /// Settings › General: Identity, Model and permissions, Projects and
    /// Conversation, each a quiet card.
    fn general_settings(&mut self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("pilot-general-settings")
            .debug_selector(|| "pilot-general-settings".into())
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.identity_card(pilot, cx))
            .child(self.model_card(pilot, cx))
            .child(self.projects_card(pilot, cx))
            .child(self.conversation_card(pilot, cx))
            .into_any_element()
    }

    fn identity_card(&self, pilot: &Pilot, cx: &mut Context<Self>) -> Div {
        let id = pilot.id.clone();
        quiet::card()
            .debug_selector(|| "pilot-setup-identity".into())
            .child(quiet::head("Identity"))
            .child(
                quiet::row(true)
                    .child(quiet::label(
                        "Name and mascot",
                        Some("How it shows in the sidebar, Tasks and Home.".into()),
                    ))
                    .when(pilot.is_system(), |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(12.5))
                                .text_color(content(0.86))
                                .child(pilot.label()),
                        )
                    })
                    .when(!pilot.is_system(), |d| {
                        d.child(
                            quiet::pick(
                                "pilot-settings-look",
                                format!("Name and mascot, {}", pilot.label()),
                            )
                            .debug_selector(|| "pilot-settings-look".into())
                            .child(self.settings_anchor.probe())
                            .child(avatar::avatar(
                                &pilot.mascot,
                                pilot.color,
                                "idle",
                                16.,
                                true,
                            ))
                            .child(div().truncate().child(pilot.label()))
                            .child(quiet::caret())
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_options(&id, None, window, cx);
                                    this.menu_anchor = Anchor::Slot(this.settings_anchor.clone());
                                },
                            )),
                        )
                    }),
            )
    }

    fn model_card(&self, pilot: &Pilot, cx: &mut Context<Self>) -> Div {
        let chat = self.chat();
        let model = chat
            .as_ref()
            .map(|v| v.read(cx).pilot_model_label())
            .unwrap_or_else(|| "Loading…".into());
        let mode = chat
            .as_ref()
            .map(|v| v.read(cx).settings.access)
            .unwrap_or(AccessMode::Auto);
        let permission = chat
            .as_ref()
            .and_then(|v| checked_description(v.read(cx).pilot_access_options()));
        let options = chat
            .as_ref()
            .map(|v| v.read(cx).pilot_model_options())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| match item {
                MenuItem::Action(option) => Some(self.model_option_row(*option, cx)),
                _ => None,
            })
            .collect::<Vec<_>>();
        let machine = pilot
            .projects
            .first()
            .map_or_else(|| project_machine(""), |p| project_machine(p));
        quiet::card()
            .debug_selector(|| "pilot-setup-model".into())
            .child(quiet::head("Model and permissions"))
            .child(
                quiet::row(true)
                    .child(quiet::label(
                        "Model",
                        Some("Used for the chat and the steps it starts.".into()),
                    ))
                    .child(
                        quiet::pick("pilot-settings-model", format!("Choose model, {model}"))
                            .debug_selector(|| "pilot-settings-model".into())
                            .child(self.model_anchor.probe())
                            .child(div().truncate().child(model))
                            .child(quiet::caret())
                            .on_click(cx.listener(|this, _, w, cx| this.open_model_picker(w, cx))),
                    ),
            )
            .children(options)
            .child(
                quiet::row(false)
                    .child(quiet::label(
                        "Runs on",
                        Some("Where its sessions start: its default project's machine.".into()),
                    ))
                    .child(
                        div()
                            .debug_selector(|| "pilot-settings-machine".into())
                            .flex_none()
                            .text_size(px(12.5))
                            .text_color(content(0.86))
                            .child(machine),
                    ),
            )
            .child(
                quiet::row(false)
                    .child(quiet::label("Permissions", permission))
                    .child(self.permission_control(mode, cx)),
            )
    }

    /// Ask / Auto / Full. A mode the page doesn't offer shows lit after them,
    /// so the row never reads as none.
    fn permission_control(&self, mode: AccessMode, cx: &mut Context<Self>) -> AnyElement {
        quiet::segmented("pilot-settings-access", "Permissions")
            .debug_selector(|| "pilot-settings-access".into())
            .children(OFFERED.iter().map(|&(access, label)| {
                let selector = format!("pilot-access-{label}");
                let lit = access == mode;
                quiet::option(SharedString::from(selector.clone()), label, lit)
                    .debug_selector(move || selector.clone())
                    .when(lit && access == AccessMode::FullAccess, |d| {
                        d.text_color(rgb(0xffb900))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(view) = this.chat() {
                            view.update(cx, |v, cx| v.pilot_access(access, cx));
                        }
                        cx.notify();
                    }))
            }))
            .when(!offered(mode), |d| {
                d.child(
                    quiet::option("pilot-access-other", mode.label(), true)
                        .debug_selector(|| "pilot-access-other".into()),
                )
            })
            .into_any_element()
    }

    /// A provider option (effort, thinking) as a row with its picker.
    fn model_option_row(
        &self,
        option: crate::popover::MenuAction,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = option.label.clone();
        let value = option
            .value
            .clone()
            .unwrap_or_else(|| if option.checked { "On" } else { "Off" }.into());
        let anchor = AnchorSlot::default();
        let probe = anchor.probe();
        quiet::row(false)
            .child(quiet::label(label.clone(), None))
            .child(
                quiet::pick(
                    SharedString::from(format!("pilot-option-{}", option.id)),
                    format!("{label}, {value}"),
                )
                .child(probe)
                .child(div().truncate().child(value))
                .child(quiet::caret())
                .on_click(cx.listener(move |this, _, w, cx| {
                    if option.submenu.is_empty() {
                        if let Some(chat) = this.chat()
                            && let Err(e) =
                                chat.update(cx, |v, cx| v.pilot_pick_model_option(&option.id, cx))
                        {
                            this.error = Some(e);
                        }
                        this.changed(cx);
                    } else {
                        this.open_model_option(
                            option.label.clone(),
                            option.submenu.clone(),
                            anchor.clone(),
                            w,
                            cx,
                        );
                    }
                })),
            )
            .into_any_element()
    }

    fn projects_card(&self, pilot: &Pilot, cx: &mut Context<Self>) -> Div {
        let add = pilot.id.clone();
        quiet::card()
            .debug_selector(|| "pilot-setup-projects".into())
            .child(
                quiet::head("Projects").child(
                    quiet::trailing().child(
                        quiet::button("pilot-add-project", "+ Add project", Weight::Ghost)
                            .debug_selector(|| "pilot-add-project".into())
                            .aria_label("Add project")
                            .child(self.projects_anchor.probe())
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.pick_project(&add, w, cx)),
                            ),
                    ),
                ),
            )
            .children(
                pilot.projects.iter().enumerate().map(|(ix, project)| {
                    self.project_row(ix, project, pilot.projects.len() > 1, cx)
                }),
            )
    }

    /// A project: its name over its path and machine. The first is where
    /// the Pilot works by default.
    fn project_row(
        &self,
        ix: usize,
        project: &str,
        removable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let appearance = self
            .owner
            .read(cx, |o, _| {
                o.workspace.project_appearance.get(project).cloned()
            })
            .flatten()
            .unwrap_or_default();
        let shown = gespan_core::remote::parse_remote_path(project)
            .map(|remote| remote.host_path)
            .unwrap_or_else(|| project.to_string());
        let remove = project.to_string();
        quiet::row(ix == 0)
            .id(("pilot-project", ix))
            .debug_selector(move || format!("pilot-project-{ix}"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(content(0.92))
                            .child(appearance.label(project)),
                    )
                    .child(
                        quiet::path(project_line(&shown, &project_machine(project)))
                            .mt(px(2.))
                            .truncate(),
                    ),
            )
            .when(ix == 0, |d| {
                d.child(
                    quiet::chip("Default", crate::glass::Tone::Ok)
                        .debug_selector(|| "pilot-project-default".into()),
                )
            })
            // Any project can go while another is left to take its place;
            // the next one up becomes the default.
            .when(removable, |d| {
                d.child(
                    quiet::icon_button(("pilot-remove-project", ix), "Remove project", "close")
                        .debug_selector(move || format!("pilot-remove-project-{ix}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_project(&remove, cx);
                        })),
                )
            })
            .into_any_element()
    }

    fn remove_project(&mut self, project: &str, cx: &mut Context<Self>) {
        let Some(id) = self.active.clone() else {
            return;
        };
        if let Some(m) = self.roster.get_mut(&id) {
            m.projects.retain(|p| p != project);
        }
        self.configure_chat(&id, cx);
        self.save(cx);
    }

    fn conversation_card(&self, pilot: &Pilot, cx: &mut Context<Self>) -> Div {
        let reset = pilot.id.clone();
        quiet::card()
            .debug_selector(|| "pilot-setup-conversation".into())
            .child(quiet::head("Conversation"))
            .child(
                quiet::row(true)
                    .child(quiet::label(
                        "Reset conversation",
                        Some("Start the chat fresh. Soul, memory and docs stay.".into()),
                    ))
                    .child(
                        quiet::button("pilot-reset", "Reset", Weight::Danger)
                            .debug_selector(|| "pilot-reset".into())
                            .aria_label("Reset conversation")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.reset_conversation(&reset, w, cx)
                            })),
                    ),
            )
    }
}
