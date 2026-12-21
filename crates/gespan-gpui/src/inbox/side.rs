//! The list's place on screen: its own card left of the content card when
//! the shell draws one (V3), inline otherwise; and what both the card and
//! the page hear: Escape, focus and dragging the list's edge.
use super::*;
use crate::ui::side_card::SideList;
use gpui::{AnyElement, AnyView, div, prelude::*};

impl SideList for Inbox {
    fn side(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let list = self.list_view(window, cx);
        self.resize_listeners(div().h_full().flex(), cx)
            .child(list)
            .into_any_element()
    }
    fn set_side_card(&mut self, card: AnyView) {
        self.side_card = Some(card);
    }
    fn side_focus(&self, cx: &App) -> (FocusHandle, FocusHandle) {
        (self.focus.clone(), self.search.focus_handle(cx))
    }
    fn side_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.escape_key(event, window, cx);
    }
}

impl Inbox {
    /// Escape closes the page's innermost layer, else the page. The list's
    /// card hears it too, since its field holds focus outside the page.
    pub(super) fn escape_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key != "escape" {
            return;
        }
        if self.connect_provider.is_some() && !self.connecting {
            self.connect_provider = None;
        } else if self.confirm_action.is_some() && !self.acting {
            self.confirm_action = None;
        } else if self.filters_open
            || self.add_repo_open
            || self.connections_open
            || self.project_picker
            || self.action_menu
        {
            self.filters_open = false;
            self.add_repo_open = false;
            self.connections_open = false;
            self.project_picker = false;
            self.action_menu = false;
        } else {
            cx.emit(Event::Close);
        }
        cx.stop_propagation();
        cx.notify();
    }
    /// Escape belongs to the page while focus is in it or in its list's
    /// card, whose search field sits outside the page.
    pub(crate) fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
            || self.search.focus_handle(cx).contains_focused(window, cx)
    }
    /// Dragging the list's edge: the page and the list's card both follow
    /// the pointer, since the drag starts in one and may end over the other.
    pub(super) fn resize_listeners<E: InteractiveElement>(
        &self,
        d: E,
        cx: &mut Context<Self>,
    ) -> E {
        let end = |this: &mut Self, cx: &mut Context<Self>| {
            if this.resize_start.take().is_some() {
                this.save();
                cx.notify();
            }
        };
        d.on_mouse_move(
            cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                if let Some((start, width)) = this.resize_start {
                    let max = (f32::from(window.viewport_size().width) * 0.5)
                        .clamp(super::git_list::LIST_MIN, super::git_list::LIST_MAX);
                    this.state.feed.list_width = (width + f32::from(event.position.x) - start)
                        .clamp(super::git_list::LIST_MIN, max);
                    cx.notify();
                }
            }),
        )
        .on_mouse_up(
            gpui::MouseButton::Left,
            cx.listener(move |this, _, _, cx| end(this, cx)),
        )
        .on_mouse_up_out(
            gpui::MouseButton::Left,
            cx.listener(move |this, _, _, cx| end(this, cx)),
        )
    }
    #[cfg(test)]
    pub(crate) fn search_focus_for_test(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
    pub(crate) fn side_card(&self) -> Option<AnyView> {
        self.side_card.clone()
    }
    /// The list when no side card draws it.
    pub(super) fn inline_list(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.side_card.is_none().then(|| self.list_view(window, cx))
    }
}
