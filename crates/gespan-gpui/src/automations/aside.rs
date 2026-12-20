//! The page's list column: its title, filter and New, then the
//! automations. The shell draws it in its own card left of the content card
//! (V3, `ui::side_card`); a page drawn on its own keeps it inline. Escape and
//! focus are the page's whichever side holds them.
use super::*;
use crate::ui::side_card::SideList;
use gpui::{AnyView, FocusHandle, KeyDownEvent};

/// The list column's width, as the board draws it.
const SIDE_WIDTH: f32 = 320.;

impl SideList for Automations {
    fn side(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.aside(cx).into_any_element()
    }
    fn set_side_card(&mut self, card: AnyView) {
        self.side_card = Some(card);
    }
    fn side_card(&self) -> Option<AnyView> {
        self.side_card.clone()
    }
    fn side_focus(&self, cx: &App) -> (FocusHandle, FocusHandle) {
        (self.focus.clone(), self.filter.focus_handle(cx))
    }
    fn side_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.escape_key(event, window, cx);
    }
}

impl Automations {
    /// The automations the filter matches, and the filter's words.
    fn visible(&self, cx: &App) -> (Vec<Automation>, String) {
        let query = self.filter.read(cx).content.to_lowercase();
        let visible = self
            .automations
            .iter()
            .filter(|a| {
                format!("{} {} {}", a.name, a.prompt, a.cwd)
                    .to_lowercase()
                    .contains(query.trim())
            })
            .cloned()
            .collect();
        (visible, query)
    }

    /// The list column; the filter is applied here, so a page whose list
    /// the side card draws does none of this work.
    pub(super) fn aside(&self, cx: &mut Context<Self>) -> gpui::Div {
        let (visible, query) = self.visible(cx);
        let list = self.render_list(&visible, &query, cx);
        div()
            .w(px(SIDE_WIDTH))
            .flex_shrink_0()
            .when(self.side_card.is_none(), |d| {
                d.border_r_1().border_color(glass::hairline())
            })
            .bg(if is_light() {
                content(0.03)
            } else {
                black(0.12)
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(18.))
                    .pt(px(22.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(glass::page_header(
                        "Automations",
                        "What starts on its own, and every run it made.",
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                glass::field()
                                    .flex_1()
                                    .min_w_0()
                                    .child(icon("search", 14.).text_color(content(0.55)))
                                    .child(div().flex_1().min_w_0().child(self.filter.clone())),
                            )
                            .child(
                                // Reversed so the plus leads the word.
                                glass::button("new-automation", "New", glass::Button::Primary)
                                    .debug_selector(|| "new-automation".into())
                                    .role(Role::Button)
                                    .aria_label("New automation")
                                    .px(px(12.))
                                    .gap(px(6.))
                                    .flex_row_reverse()
                                    .child(icon("plus", 13.).text_color(background_base()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_gallery(cx);
                                    })),
                            ),
                    ),
            )
            .child(list)
    }

    /// Escape closes the innermost layer: a menu, a picker, the editor or
    /// gallery (back to All runs), and last the page.
    pub(super) fn escape_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key != "escape" {
            return;
        }
        // Let the trigger menu close its active submenu first.
        if self.trigger_menu.is_some() {
            cx.propagate();
            return;
        }
        if self.confirm_delete {
            self.confirm_delete = false;
        } else if self.choice.is_some()
            || self.trigger_menu.is_some()
            || self.models.is_some()
            || self.project_picker.is_some()
        {
            if self.project_picker.is_some() {
                window.focus(&self.project_focus, cx);
            }
            self.choice = None;
            self.trigger_menu = None;
            self.models = None;
            self.project_picker = None;
        } else if self.feed.read(cx).menu_open() {
            cx.propagate();
            return;
        } else if !self.showing_runs() && !self.automations.is_empty() {
            // An editor, the gallery or the review sheet gives
            // way to All runs; All runs closes the page.
            self.show_every_run(cx);
        } else if self.review_setup.is_some() || (self.editor.is_some() && !self.gallery) {
            self.show_gallery(cx);
        } else {
            cx.emit(Event::Close);
        }
        cx.stop_propagation();
        cx.notify();
    }
}
