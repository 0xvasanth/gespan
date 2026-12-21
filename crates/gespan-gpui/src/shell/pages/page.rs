//! What a page does on screen. Each page states what leaving it does, so a
//! new page cannot forget the step that saves its work; Escape goes to a
//! page while it holds focus. The shell treats them all alike through
//! `PageHandle`. A page emits events; it never updates the shell.
use crate::ui::side_card::SideList;
use crate::{
    automations::Automations, board::BoardView, flows::FlowsView, home::Home, inbox::Inbox,
    my_tasks::MyTasks, notes::Notes,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, Focusable, IntoElement, Render, StyleRefinement,
    Styled, Window,
};

pub(crate) trait Page: Render + Focusable {
    /// The page left the screen. Required: forgetting it loses a note.
    fn hidden(&mut self, cx: &mut Context<Self>);
    /// True when Escape should reach the page's own layers (a picker, a
    /// menu, an editor) instead of closing it.
    fn holds_focus(&self, _window: &Window, _cx: &App) -> bool {
        false
    }
    /// The list the page keeps in its own card left of the content card
    /// (`ui::side_card`), once it has one.
    fn side_card(&self) -> Option<AnyView> {
        None
    }
}

/// GPUI entities are typed; this erased view of one lets the shell treat
/// every page alike.
pub(crate) trait PageHandle {
    fn hidden(&self, cx: &mut App);
    fn focus(&self, window: &mut Window, cx: &mut App);
    fn holds_focus(&self, window: &Window, cx: &App) -> bool;
    fn body(&self, cached: bool) -> AnyElement;
    fn side_card(&self, cx: &App) -> Option<AnyView>;
}

impl<P: Page> PageHandle for Entity<P> {
    fn hidden(&self, cx: &mut App) {
        self.update(cx, |page, cx| page.hidden(cx));
    }
    fn focus(&self, window: &mut Window, cx: &mut App) {
        let handle = self.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }
    fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        self.read(cx).holds_focus(window, cx)
    }
    fn side_card(&self, cx: &App) -> Option<AnyView> {
        self.read(cx).side_card()
    }
    fn body(&self, cached: bool) -> AnyElement {
        if cached {
            self.clone()
                .cached(StyleRefinement::default().size_full())
                .into_any_element()
        } else {
            self.clone().into_any_element()
        }
    }
}

impl Page for Notes {
    fn hidden(&mut self, cx: &mut Context<Self>) {
        self.flush(cx);
    }
}

impl Page for BoardView {
    fn hidden(&mut self, cx: &mut Context<Self>) {
        BoardView::hidden(self, cx);
    }
    /// The board's own layers close one at a time, so Escape always goes
    /// to it.
    fn holds_focus(&self, _window: &Window, _cx: &App) -> bool {
        true
    }
}

impl Page for Automations {
    fn hidden(&mut self, cx: &mut Context<Self>) {
        Automations::hidden(self, cx);
    }
    /// Its pickers, menus and editor close one at a time, and it closes
    /// itself once nothing else is open.
    fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        SideList::side_holds_focus(self, window, cx)
    }
    fn side_card(&self) -> Option<AnyView> {
        SideList::side_card(self)
    }
}

impl Page for Home {
    fn hidden(&mut self, _cx: &mut Context<Self>) {
        Home::hidden(self);
    }
}

impl Page for Inbox {
    /// Leaving needs nothing more: the shell's `set_active`, sent on every
    /// change of page, already tells it whether it is on screen.
    fn hidden(&mut self, _cx: &mut Context<Self>) {}
    fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        SideList::side_holds_focus(self, window, cx)
    }
    fn side_card(&self) -> Option<AnyView> {
        SideList::side_card(self)
    }
}

impl Page for FlowsView {
    /// Leaving needs nothing: it runs no timer of its own.
    fn hidden(&mut self, _cx: &mut Context<Self>) {}
}

impl Page for MyTasks {
    /// Leaving needs nothing: the shell refreshes it when it opens.
    fn hidden(&mut self, _cx: &mut Context<Self>) {}
}
