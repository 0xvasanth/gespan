use super::*;
use crate::{
    pickers::{ModelList, ModelPicked},
    popover::{MenuAction, MenuItem, MenuStyle, Side},
    project_settings::{BackgroundDialog, Event as BackgroundEvent},
};
use gespan_core::project_appearance::{MASCOTS, ProjectAppearance};
use gpui::{AnyView, Div, FontWeight, Stateful};
#[derive(Clone, Copy, PartialEq)]
pub(super) enum OverviewTab {
    /// The pilot's pipelines (flows) and where the current run is.
    Pipeline,
    /// The sessions it started.
    History,
    /// What it wrote.
    Docs,
    /// When it runs by itself (habits).
    Schedule,
    /// Each step a message took, reached from History.
    Activity,
    /// A reviewer Pilot's learned review rules, with where each came from.
    Learned,
    /// Its signals not yet a rule.
    Waiting,
    /// Its learning log, labelled "History" (not runs: see `History`).
    ReviewHistory,
    /// The pull requests its review read.
    PullRequests,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SettingsSection {
    General,
    Soul,
    Memory,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Route {
    Session(i64),
    Document(String),
    Habit(String),
    NewHabit,
}
impl Route {
    pub(super) fn key(&self) -> String {
        match self {
            Self::Session(id) => format!("session:{id}"),
            Self::Document(id) => format!("document:{id}"),
            Self::Habit(id) => format!("habit:{id}"),
            Self::NewHabit => "new-habit".into(),
        }
    }
}
/// The panel head's height, as the page head beside it.
pub(super) const PANEL_HEAD_HEIGHT: f32 = 48.;
/// The panel's last tab: it opens Settings in the chat's place.
pub(super) const SETTINGS_TAB: &str = "Settings";
/// The panel's tabs, in order, by label.
pub(super) const OVERVIEW_TABS: [(OverviewTab, &str); 4] = [
    (OverviewTab::Pipeline, "Pipeline"),
    (OverviewTab::History, "History"),
    (OverviewTab::Docs, "Docs"),
    (OverviewTab::Schedule, "Schedule"),
];
/// The tabs `pilot` shows, and the tab actually shown for `tab`.
pub(super) fn tabs_for(pilot: &Pilot) -> &'static [(OverviewTab, &'static str)] {
    use super::reviewer_learning::REVIEWER_TABS;
    // A system Pilot is a reviewer: its own tabs.
    [&OVERVIEW_TABS[..], &REVIEWER_TABS[..]][usize::from(pilot.is_system())]
}
pub(super) fn shown_tab(pilot: &Pilot, tab: OverviewTab) -> OverviewTab {
    match tab {
        OverviewTab::Activity => OverviewTab::Activity,
        tab if tabs_for(pilot).iter().any(|(t, _)| *t == tab) => tab,
        _ => tabs_for(pilot)[0].0,
    }
}
pub(super) struct OpenPicker {
    pub(super) menu: Entity<Menu>,
    pub(super) anchor: Anchor,
    pub(super) width: f32,
    pub(super) align: crate::popover::Align,
    pub(super) _events: Vec<Subscription>,
}
pub(super) fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_1p5()
        .px_2p5()
        .py_1p5()
        .rounded_md()
        .text_size(px(12.))
        .text_color(content(0.8))
        .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
        .child(label)
}
/// Where a project lives, for its tag in Setup › Projects.
pub(super) fn project_machine(path: &str) -> String {
    if gespan_core::remote::parse_remote_path(path).is_some() {
        "Remote".into()
    } else if cfg!(target_os = "macos") {
        "This Mac".into()
    } else {
        "This PC".into()
    }
}
/// PilotOverview's search row above the Sessions, Habits and Documents lists.
/// Whether `haystack` contains `query`, ignoring case and surrounding spaces.
pub(super) fn matches_query(query: &str, haystack: &str) -> bool {
    haystack
        .to_lowercase()
        .contains(&query.trim().to_lowercase())
}
/// pilotPanelParts' EmptyState: an icon over a short, centred note.
pub(super) fn empty_state(glyph: &'static str, message: &str) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .px_6()
        .py_10()
        .text_center()
        .child(icon(glyph, 18.).text_color(content(0.55)))
        .child(
            div()
                .max_w(px(288.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(content(0.55))
                .child(message.to_string()),
        )
        .into_any_element()
}
fn empty(message: &str) -> AnyElement {
    div()
        .px_5()
        .py_8()
        .text_size(px(12.))
        .line_height(px(20.))
        .text_color(content(0.45))
        .child(message.to_string())
        .into_any_element()
}
struct LookChanged {
    pilot: Pilot,
}
/// Enter in the name field: PilotMenu commits the name and closes.
struct LookSubmitted;
struct LookEditor {
    pilot: Pilot,
    name: Entity<Input>,
    color: Entity<Input>,
    custom_open: bool,
    custom: Entity<super::color_picker::ColorPicker>,
    _events: Vec<Subscription>,
}
impl EventEmitter<LookChanged> for LookEditor {}
impl EventEmitter<LookSubmitted> for LookEditor {}
impl LookEditor {
    fn new(pilot: Pilot, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| {
            let mut f = Input::field("Pilot name", pilot.label(), content(0.45), cx);
            f.set_text(pilot.name.clone(), cx);
            f
        });
        let color = cx.new(|cx| {
            let mut f = Input::field("Custom Pilot color", "#rrggbb", content(0.4), cx);
            f.set_text(format!("#{:06x}", pilot.color), cx);
            f
        });
        let custom = cx.new(|cx| super::color_picker::ColorPicker::new(pilot.color, cx));
        let events = vec![
            cx.subscribe(
                &custom,
                |this, _, event: &super::color_picker::Picked, cx| {
                    this.pilot.color = event.0;
                    this.color.update(cx, |field, cx| {
                        field.set_text(format!("#{:06x}", event.0), cx)
                    });
                    cx.emit(LookChanged {
                        pilot: this.pilot.clone(),
                    });
                    cx.notify();
                },
            ),
            cx.subscribe(&name, |this, input, _: &input::Changed, cx| {
                this.pilot.name = input.read(cx).content.chars().take(40).collect();
                cx.emit(LookChanged {
                    pilot: this.pilot.clone(),
                });
            }),
            cx.subscribe(&name, |_, _, _: &input::Submitted, cx| {
                cx.emit(LookSubmitted)
            }),
            cx.subscribe(&color, |this, input, _: &input::Changed, cx| {
                let text = input.read(cx).content.trim();
                if text.len() == 7
                    && let Ok(color) = u32::from_str_radix(text.trim_start_matches('#'), 16)
                {
                    this.pilot.color = color;
                    this.custom
                        .update(cx, |picker, cx| picker.set_color(color, cx));
                    cx.emit(LookChanged {
                        pilot: this.pilot.clone(),
                    });
                    cx.notify();
                }
            }),
        ];
        Self {
            pilot,
            name,
            color,
            custom_open: false,
            custom,
            _events: events,
        }
    }
}
impl gpui::Render for LookEditor {
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // PilotMenu: the name, MascotPicker and the inline ColorPicker, each
        // ten columns wide.
        const COLOR_NAMES: [&str; 9] = [
            "Blue", "Coral", "Yellow", "Green", "Pink", "Purple", "Teal", "Orange", "Indigo",
        ];
        let preset = pilot::COLORS_PILOT.contains(&self.pilot.color);
        let swatch = |id: gpui::ElementId, label: SharedString, ring: bool, dot: AnyElement| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .aria_selected(ring)
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .size(px(20.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(ring, |d| d.border_2().border_color(content(0.8)))
                        .child(dot),
                )
        };
        div()
            .w_full()
            .child(
                div()
                    .debug_selector(|| "pilot-options-name".into())
                    .mb_2()
                    .px_2p5()
                    .py_1p5()
                    .rounded_lg()
                    .border_1()
                    .border_color(content(0.1))
                    .bg(content(0.05))
                    .text_size(px(13.))
                    .child(self.name.clone()),
            )
            .child(
                div()
                    .mb_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .id("pilot-mascot-options")
                            .role(Role::RadioGroup)
                            .aria_label("Mascot")
                            .px_1()
                            .flex()
                            .gap(px(2.))
                            .children(MASCOTS.iter().enumerate().map(|(ix, name)| {
                                let selected = self.pilot.mascot == *name;
                                div()
                                    .id(("pilot-mascot", ix))
                                    .debug_selector(move || format!("pilot-mascot-{ix}"))
                                    .role(Role::RadioButton)
                                    .aria_label(*name)
                                    .aria_selected(selected)
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(32.))
                                    .rounded_md()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(selected, |d| {
                                        d.bg(content(0.1)).border_1().border_color(content(0.2))
                                    })
                                    .when(!selected, |d| d.hover(|s| s.bg(content(0.06))))
                                    .child(avatar::avatar(
                                        name,
                                        self.pilot.color,
                                        "idle",
                                        20.,
                                        !selected,
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pilot.mascot = (*name).into();
                                        cx.emit(LookChanged {
                                            pilot: this.pilot.clone(),
                                        });
                                        cx.notify();
                                    }))
                            })),
                    )
                    .child(
                        div()
                            .id("pilot-color-options")
                            .role(Role::Group)
                            .aria_label("Color")
                            .child(
                                div()
                                    .px_1()
                                    .flex()
                                    .gap(px(2.))
                                    .children(pilot::COLORS_PILOT.into_iter().enumerate().map(
                                        |(ix, color)| {
                                            swatch(
                                                ("pilot-color", ix).into(),
                                                COLOR_NAMES[ix].into(),
                                                self.pilot.color == color,
                                                div()
                                                    .size(px(14.))
                                                    .rounded_full()
                                                    .bg(rgb(color))
                                                    .into_any_element(),
                                            )
                                            .debug_selector(move || format!("pilot-color-{ix}"))
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.pilot.color = color;
                                                    this.custom_open = false;
                                                    this.custom.update(cx, |picker, cx| {
                                                        picker.set_color(color, cx)
                                                    });
                                                    cx.emit(LookChanged {
                                                        pilot: this.pilot.clone(),
                                                    });
                                                    cx.notify();
                                                }),
                                            )
                                        },
                                    ))
                                    .child(
                                        swatch(
                                            "pilot-custom-color".into(),
                                            "Custom color".into(),
                                            !preset || self.custom_open,
                                            div()
                                                .relative()
                                                .size(px(14.))
                                                .rounded_full()
                                                .overflow_hidden()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .map(|d| {
                                                    if preset {
                                                        d.child(
                                                            div().absolute().inset_0().child(
                                                                super::color_picker::spectrum(),
                                                            ),
                                                        )
                                                        .child(
                                                            icon("pipette", 8.)
                                                                .relative()
                                                                .text_color(gpui::white()),
                                                        )
                                                    } else {
                                                        d.bg(rgb(self.pilot.color))
                                                    }
                                                })
                                                .into_any_element(),
                                        )
                                        .debug_selector(|| "pilot-custom-color".into())
                                        .aria_expanded(self.custom_open)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.custom_open = !this.custom_open;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .when(self.custom_open, |d| {
                                d.child(div().px_1().pt_2().child(self.custom.clone()))
                            }),
                    ),
            )
            .into_any_element()
    }
}
impl Pilots {
    pub(super) fn field(
        &mut self,
        key: &str,
        label: &str,
        text: String,
        multi: bool,
        cx: &mut Context<Self>,
    ) -> Entity<Input> {
        if let Some(field) = self.fields.get(key) {
            return field.clone();
        }
        let label = label.to_string();
        let field = cx.new(|cx| {
            let mut f = if multi {
                Input::markdown_editor(&label, cx)
            } else if key == "memory-fact" || key.starts_with("memory-edit:") {
                Input::memory_fact(&label, cx)
            } else {
                Input::field(label.clone(), label.clone(), content(0.35), cx)
            };
            f.set_font_size(if key == "memory-fact" || key.starts_with("memory-edit:") {
                12.
            } else {
                13.
            });
            f.set_placeholder(label, cx);
            f.set_text(text, cx);
            f
        });
        self.observations
            .push(cx.subscribe(&field, move |_, _, _: &input::Changed, cx| {
                cx.notify();
            }));
        self.fields.insert(key.into(), field.clone());
        field
    }
    pub(super) fn value(&self, key: &str, cx: &App) -> String {
        self.fields
            .get(key)
            .map(|f| f.read(cx).content.to_string())
            .unwrap_or_default()
    }
    pub(super) fn select_overview(&mut self, tab: OverviewTab, cx: &mut Context<Self>) {
        // A tab shows in the panel, which Setup hides.
        self.close_setup(cx);
        if self.route.is_some() {
            self.save_open_file(cx);
            self.route = None;
            cx.notify();
        }
        if self.overview_tab != tab {
            if tab != OverviewTab::Activity {
                self.overview_previous = tab;
            }
            self.overview_tab = tab;
            cx.notify();
        }
        if tab == OverviewTab::Pipeline {
            self.reload_roadmap(cx);
        }
    }
    /// The panel's head (`.shead`): Pipeline, History, Docs and Schedule as
    /// one quiet segmented control, then Settings, which opens in the
    /// chat's place.
    pub(super) fn panel_overview_header(
        &self,
        _expand_label: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("pilot-overview-header")
            .debug_selector(|| "pilot-overview-header".into())
            .flex_shrink_0()
            .h(px(PANEL_HEAD_HEIGHT))
            .pl(px(10.))
            .pr(px(8.))
            .border_b_1()
            .border_color(content(0.06))
            .flex()
            .items_center()
            .child(self.overview_controls(false, window, cx))
            .into_any_element()
    }
    /// The panel's tabs, then Settings.
    pub(crate) fn overview_controls(
        &self,
        _expand_label: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(pilot) = self.current() else {
            return div().into_any_element();
        };
        let selected_tab = match shown_tab(pilot, self.overview_tab) {
            // Activity is History's step view.
            OverviewTab::Activity => OverviewTab::History,
            tab => tab,
        };
        let id = pilot.id.clone();
        let setup = self.settings.is_some();
        let settings = cx.listener(move |this, _, window, cx| this.toggle_setup(&id, window, cx));
        let tab = |label: &'static str, lit: bool| {
            let id = SharedString::from(format!("pilot-tab-{label}"));
            crate::settings::quiet::option(id, label, lit)
                .debug_selector(move || format!("pilot-overview-tab-{label}"))
                .role(Role::Tab)
                // Equal shares; in a narrow panel a label clips rather
                // than overlaps.
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .px(px(8.))
        };
        crate::settings::quiet::segmented("pilot-overview-tabs", "Pilot panels")
            .debug_selector(|| "pilot-overview-tabs".into())
            .role(Role::TabList)
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .children(tabs_for(pilot).iter().copied().map(|(t, label)| {
                tab(label, selected_tab == t && !setup)
                    .children(self.reviewer_tab_count(pilot, t))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_overview(t, cx)))
            }))
            .child(tab(SETTINGS_TAB, setup).on_click(settings))
            .into_any_element()
    }
    /// Leaves Setup for the chat, saving an open file.
    pub(crate) fn close_setup(&mut self, cx: &mut Context<Self>) {
        if self.settings.take().is_some() {
            self.save_open_file(cx);
            cx.notify();
        }
    }
    /// Opens the pilot's Setup page in the chat's place, or goes back to
    /// the chat.
    pub(super) fn toggle_setup(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.close_setup(cx);
            return;
        } else {
            self.settings = Some(SettingsSection::General);
            window.focus(&self.settings_focus, cx);
            self.reload_files(id, cx);
        }
        cx.notify();
    }
    pub(super) fn overview_panel(
        &mut self,
        pilot: &Pilot,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = match shown_tab(pilot, self.overview_tab) {
            OverviewTab::Learned => self.learned_rules(pilot, cx),
            OverviewTab::Waiting => self.waiting_list(pilot, cx),
            OverviewTab::ReviewHistory => self.lessons_list(pilot, cx),
            OverviewTab::PullRequests => self.pull_requests_list(pilot, cx),
            OverviewTab::History => self.history_list(pilot, cx),
            OverviewTab::Schedule => self.habits_list(pilot, cx),
            OverviewTab::Docs => self.document_list(pilot, cx),
            OverviewTab::Pipeline => self.shown_roadmap(&pilot.id, cx).into_any_element(),
            OverviewTab::Activity => self.activity_view(pilot, cx),
        };
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(body)
            .into_any_element()
    }
    pub(super) fn page_header(&self, title: &str, cx: &mut Context<Self>) -> Div {
        div()
            .h(px(40.))
            .flex_shrink_0()
            .min_w_0()
            .overflow_hidden()
            .border_b_1()
            .border_color(content(0.1))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .child(
                icon_button("pilot-page-back", "Back", "chevron-left")
                    .debug_selector(|| "pilot-page-back".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.route = None;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.to_string()),
            )
    }
    pub(super) fn route_page(
        &mut self,
        pilot: &Pilot,
        route: Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let interactive = self.route.as_ref() == Some(&route);
        match route {
            Route::Session(id) => {
                let view = self
                    .owner
                    .update(cx, |owner, cx| owner.pilot_ensure_session(id, cx))
                    .flatten();
                if let Some(view) = &view {
                    view.update(cx, |v, cx| v.load(cx));
                }
                let title = view
                    .as_ref()
                    .map(|v| v.read(cx).summary.title.clone())
                    .unwrap_or_else(|| "Session unavailable".into());
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(
                        self.page_header(&title, cx).child(
                            icon_button(
                                "pilot-open-session",
                                "Open session in workspace",
                                "external-link",
                            )
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.open_workspace(id, w, cx)),
                            ),
                        ),
                    )
                    .when_some(view, |d, view| {
                        d.child(div().flex_1().min_h_0().child(view))
                    })
                    .into_any_element()
            }
            Route::Document(id) => {
                let Some(document) = self
                    .work
                    .documents
                    .get(&id)
                    .or_else(|| {
                        pilot
                            .documents
                            .iter()
                            .find(|d| d.id == id && !pilot.desktop_document_ids.contains(&id))
                    })
                    .cloned()
                else {
                    return empty(if self.work.loading_documents.contains(&id) {
                        "Loading document…"
                    } else {
                        "Document unavailable"
                    });
                };
                let view: AnyElement = if document.kind == "html"
                    && (self.settings.is_some()
                        || self.menu.is_some()
                        || self.picker.is_some()
                        || self.background.is_some())
                {
                    div().into_any_element()
                } else if document.kind == "html" {
                    let html = self
                        .html_documents
                        .entry(id.clone())
                        .or_insert_with(|| {
                            cx.new(|_| super::html::Html::new(document.body.clone()))
                        })
                        .clone();
                    html.update(cx, |html, _| html.set_interactive(interactive));
                    html.into_any_element()
                } else {
                    self.documents
                        .entry(id.clone())
                        .or_insert_with(|| {
                            cx.new(|cx| {
                                crate::transcript::TranscriptView::document(
                                    document.body.clone(),
                                    cx,
                                )
                            })
                        })
                        .clone()
                        .into_any_element()
                };
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(
                        self.page_header(&document.title, cx)
                            .child({
                                // Pinned documents stay on top of Docs.
                                let (pilot_id, doc_id) = (pilot.id.clone(), document.id.clone());
                                let pinned = document.pinned;
                                icon_button(
                                    "pilot-document-pin",
                                    if pinned {
                                        "Unpin document"
                                    } else {
                                        "Pin document"
                                    },
                                    if pinned { "pin-off" } else { "pin" },
                                )
                                .debug_selector(|| "pilot-document-pin".into())
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.set_pinned(&pilot_id, &doc_id, !pinned, cx)
                                    },
                                ))
                            })
                            .child(
                                icon_button(
                                    "pilot-document-copy",
                                    "Copy document",
                                    "response-copy",
                                )
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        document.body.clone(),
                                    ))
                                }),
                            ),
                    )
                    .child(div().flex_1().min_h_0().child(view))
                    .into_any_element()
            }
            Route::Habit(id) => self.habit_page(pilot, Some(&id), window, cx),
            Route::NewHabit => self.habit_page(pilot, None, window, cx),
        }
    }
    fn activity_view(&mut self, pilot: &Pilot, cx: &mut Context<Self>) -> AnyElement {
        let Some(chat) = self.chat() else {
            return empty("Loading…");
        };
        // Response actions number turns across every loaded page.
        let source = chat.read(cx).transcript.read(cx).history_rows();
        let Some(start) = self.activity_turn.filter(|i| *i < source.len()) else {
            return empty_state(
                "list-bullet",
                &format!(
                    "Select the activity on one of {}’s messages to see each step it took.",
                    pilot.label()
                ),
            );
        };
        let end = source
            .iter()
            .enumerate()
            .skip(start + 1)
            .find(|(_, r)| r.is_prompt() && r.first)
            .map(|(i, _)| i)
            .unwrap_or(source.len());
        // The full story of the turn: its steps and what it said between them.
        // A reaction is not a message.
        let rows = source[start..end]
            .iter()
            .filter(|r| {
                matches!(r.role.as_str(), "tool" | "reasoning")
                    || (r.role == "assistant"
                        && !r.text.trim().is_empty()
                        && !r.text.trim_start().starts_with("<reaction>"))
            })
            .cloned()
            .collect::<Vec<_>>();
        if rows.is_empty() {
            return empty_state("list-bullet", "No activity in this turn yet.");
        }
        let turn = (pilot.id.clone(), start);
        let content = pilot::files::content_hash(&format!("{rows:?}"));
        let count = rows.len();
        // The same turn keeps its view, so what's open and the scroll position
        // survive each new command.
        match &mut self.activity {
            Some(list) if list.turn == turn && count >= list.count => {
                if list.content != content {
                    list.content = content;
                    list.count = count;
                    list.view.update(cx, |view, cx| view.patch(0, rows, cx));
                }
            }
            _ => {
                self.activity = Some(ActivityList {
                    turn,
                    content,
                    count,
                    view: cx.new(|cx| crate::transcript::TranscriptView::activity(rows, cx)),
                });
            }
        }
        div()
            .size_full()
            .child(self.activity.as_ref().unwrap().view.clone())
            .into_any_element()
    }
    /// PilotMenu, beside the row's options button or at a right-click.
    pub(super) fn open_options(
        &mut self,
        id: &str,
        at: Option<gpui::Point<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pilot) = self.roster.get(id).cloned() else {
            return;
        };
        // A system Pilot has no look to edit, name to change or delete.
        if pilot.is_system() {
            return;
        }
        let editor = cx.new(|cx| LookEditor::new(pilot, cx));
        let focus = editor.read(cx).name.focus_handle(cx);
        let changed = cx.subscribe(&editor, |this, _, event: &LookChanged, cx| {
            if let Some(pilot) = this
                .roster
                .get_mut(&event.pilot.id)
                .filter(|pilot| !pilot.is_system())
            {
                pilot.name = event.pilot.name.clone();
                pilot.mascot = event.pilot.mascot.clone();
                pilot.color = event.pilot.color;
            }
            this.configure_chat(&event.pilot.id, cx);
            this.save(cx);
        });
        let submitted = cx.subscribe(&editor, |this, _, _: &LookSubmitted, cx| {
            this.menu = None;
            cx.notify();
        });
        let menu = cx.new(|cx| {
            Menu::new(
                "Pilot options",
                vec![
                    MenuItem::Custom(AnyView::from(editor), focus.clone()),
                    MenuItem::Separator,
                    MenuAction::new("background", "Background image")
                        .icon("image-add")
                        .into(),
                    MenuAction::new("reset", "Reset to defaults…")
                        .icon("rotate-ccw")
                        .into(),
                    MenuAction::new("delete", "Delete pilot…")
                        .icon("trash")
                        .danger()
                        .into(),
                ],
                window,
                cx,
            )
            .width(280.)
            .style(MenuStyle::Group)
        });
        let target = id.to_string();
        let picked = cx.subscribe_in(&menu, window, move |this, _, event: &MenuEvent, w, cx| {
            this.menu = None;
            if let MenuEvent::Picked(action, _) = event {
                match action.as_ref() {
                    "background" => this.open_background(&target, w, cx),
                    "reset" => this.reset_pilot(&target, w, cx),
                    "delete" => this.delete_pilot(&target, w, cx),
                    _ => {}
                }
            }
            cx.notify();
        });
        self.menu_anchor = match at {
            Some(at) => Anchor::Point(at),
            None => self
                .rail_bounds
                .get(id)
                .cloned()
                .map(Anchor::Slot)
                .unwrap_or_else(|| Anchor::Slot(self.settings_anchor.clone())),
        };
        self.menu = Some((id.into(), menu, vec![changed, submitted, picked]));
        window.focus(&focus, cx);
        cx.notify();
    }
    pub(super) fn options_surface(&self, cx: &App) -> Option<AnyElement> {
        self.menu.as_ref().map(|(_, menu, _)| {
            menu_popover(menu, self.menu_anchor.clone(), cx)
                .without_animation()
                .side(Side::Right)
                .priority(90)
                .gap(0.)
                .into_any_element()
        })
    }
    pub(super) fn picker_surface(&self, cx: &App) -> Option<AnyElement> {
        self.picker.as_ref().map(|p| {
            menu_popover(&p.menu, p.anchor.clone(), cx)
                .align(p.align)
                .without_animation()
                .priority(90)
                .width(p.width)
                .into_any_element()
        })
    }
    pub(super) fn open_model_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.chat() else {
            return;
        };
        // No CLI detected: the dropdown leads to where one is set up.
        if crate::installed_providers::none_detected(cx) {
            window.focus(&chat.read(cx).input.focus_handle(cx), cx);
            window.dispatch_action(Box::new(crate::conversation::OpenAgentSettings), cx);
            return;
        }
        let view = chat.read(cx);
        let provider = Kind::from_id(&view.summary.provider);
        let model = view.pilot_model();
        let project = view.summary.cwd.clone();
        let account = view.settings.account.clone();
        let list = cx.new(|cx| ModelList::new_for(provider, model, &project, account, cx));
        let focus = list.read(cx).search_focus(cx);
        let picked = cx.subscribe(&list, |this, _, picked: &ModelPicked, cx| {
            if let Some(view) = this.chat() {
                match view.update(cx, |v, cx| {
                    v.pilot_config(picked.0, picked.1.clone(), HashMap::new(), cx)
                }) {
                    Ok(()) => crate::pickers::remember_last_used(picked.0, picked.1.clone(), cx),
                    Err(e) => this.error = Some(e),
                }
            }
            this.picker = None;
            this.changed(cx);
        });
        let menu = cx.new(|cx| {
            Menu::new(
                "Model",
                vec![MenuItem::Custom(list.into(), focus)],
                window,
                cx,
            )
            .width(400.)
        });
        let closed = cx.subscribe(&menu, |this, _, _: &MenuEvent, cx| {
            this.picker = None;
            cx.notify();
        });
        self.picker = Some(OpenPicker {
            menu,
            anchor: Anchor::Slot(self.model_anchor.clone()),
            width: 400.,
            align: crate::popover::Align::Start,
            _events: vec![picked, closed],
        });
        cx.notify();
    }
    pub(super) fn open_model_option(
        &mut self,
        label: SharedString,
        choices: Vec<MenuAction>,
        anchor: AnchorSlot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let menu = cx.new(|cx| {
            Menu::new(
                label,
                choices.into_iter().map(Into::into).collect(),
                window,
                cx,
            )
        });
        let picked = cx.subscribe(&menu, |this, _, event: &MenuEvent, cx| {
            if let MenuEvent::Picked(id, _) = event
                && let Some(chat) = this.chat()
                && let Err(e) = chat.update(cx, |v, cx| v.pilot_pick_model_option(id, cx))
            {
                this.error = Some(e);
            }
            this.picker = None;
            this.changed(cx);
        });
        self.picker = Some(OpenPicker {
            menu,
            anchor: Anchor::Slot(anchor),
            width: 228.,
            align: crate::popover::Align::Start,
            _events: vec![picked],
        });
        cx.notify();
    }
    pub(super) fn pick_project(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let projects = self
            .owner
            .read(cx, |owner, _| owner.workspace.projects.clone())
            .unwrap_or_default();
        let pilot = id.to_string();
        let paths = projects.clone();
        let mut items: Vec<MenuItem> = projects
            .into_iter()
            .enumerate()
            .map(|(ix, path)| MenuAction::new(format!("project:{ix}"), path).into())
            .collect();
        items.push(MenuItem::Separator);
        items.push(MenuAction::new("browse", "Open project…").into());
        let menu = cx.new(|cx| Menu::new("Add project", items, window, cx).width(300.));
        let picked = cx.subscribe(&menu, move |this, _, event: &MenuEvent, cx| {
            this.picker = None;
            if let MenuEvent::Picked(action, _) = event {
                if action == "browse" {
                    this.browse_project(&pilot, cx);
                } else if let Some(path) = action
                    .strip_prefix("project:")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|ix| paths.get(ix))
                {
                    this.add_project(&pilot, path.clone(), cx);
                }
            }
            cx.notify();
        });
        self.picker = Some(OpenPicker {
            menu,
            anchor: Anchor::Slot(self.projects_anchor.clone()),
            width: 300.,
            align: crate::popover::Align::Start,
            _events: vec![picked],
        });
        cx.notify();
    }
    fn add_project(&mut self, id: &str, path: String, cx: &mut Context<Self>) {
        if let Some(m) = self.roster.get_mut(id) {
            m.projects.push(path);
            m.normalize();
        }
        self.configure_chat(id, cx);
        self.save(cx);
    }
    fn browse_project(&mut self, id: &str, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add project".into()),
        });
        let id = id.to_string();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.add_project(&id, path.to_string_lossy().into(), cx)
                });
            }
        })
        .detach();
    }
    fn open_background(&mut self, id: &str, window: &Window, cx: &mut Context<Self>) {
        let Some(pilot) = self.roster.get(id).cloned() else {
            return;
        };
        let view = cx.new(|cx| {
            BackgroundDialog::new(
                format!("pilot:{id}"),
                ProjectAppearance {
                    name: pilot.label(),
                    color: Some(pilot.color),
                    mascot: Some(pilot.mascot),
                    background: pilot.background,
                    ..Default::default()
                },
                cx,
            )
        });
        let id = id.to_string();
        let events = cx.subscribe(
            &view,
            move |this, _, event: &BackgroundEvent, cx| match event {
                BackgroundEvent::Changed(appearance) => {
                    if let Some(pilot) = this.roster.get_mut(&id) {
                        pilot.background = appearance.background.clone();
                    }
                    this.save(cx);
                }
                BackgroundEvent::Close => {
                    this.background = None;
                    cx.notify();
                }
            },
        );
        let width = window.viewport_size().width.as_f32();
        let at = gpui::point(px((width - 640.) / 2.), px(50.));
        self.background = Some((view, events, at));
        cx.notify();
    }
    pub(super) fn background_modal(&self) -> Option<AnyElement> {
        let (view, _, at) = self.background.as_ref()?;
        Some(
            popover("pilot-background", Anchor::Point(*at))
                .modal_surface(false)
                .without_animation()
                .priority(100)
                .width(640.)
                .child(view.clone())
                .into_any_element(),
        )
    }
    pub(crate) fn finish_reorder(&mut self, cx: &mut Context<Self>) {
        if let Some((id, _, Some(over))) = self.drag.take()
            && self.skip_click
        {
            let mut ids = self.rail_ids.clone();
            if let Some((from, to)) = ids
                .iter()
                .position(|s| s == &id)
                .zip(ids.iter().position(|s| s == &over))
            {
                let id = ids.remove(from);
                ids.insert(to, id);
                self.roster.reorder(&ids);
                self.save(cx);
            }
        }
    }
}
