//! A page's list in its own rounded card, left of the content card (V3):
//! Pull requests and Automations keep their queue there while the content
//! card, under the page head, shows what is selected.
//!
//! The list stays the page's own code and state. [`SideCard`] is a small
//! view the shell can place outside the content card; it draws whatever the
//! page's [`SideList::side`] returns, so the list's listeners still update
//! the page itself. Being outside the page, the card routes focus and keys
//! back to it: a press focuses the page (unless it lands in the card's own
//! field), and keys typed in that field reach the page.
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, Styled, Subscription,
    WeakEntity, Window, div,
};

pub(crate) trait SideList: Render {
    /// The list, drawn into the side card.
    fn side(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement;
    /// Hands the page the card the shell will draw, so it stops drawing the
    /// list inline. Until then the page draws its list itself.
    fn set_side_card(&mut self, card: AnyView);
    /// The card handed over by `set_side_card`, for the shell to draw.
    fn side_card(&self) -> Option<AnyView>;
    /// The page's focus, and the field in the card that keeps its own.
    fn side_focus(&self, cx: &App) -> (FocusHandle, FocusHandle);
    /// A key pressed in the card, as the page would hear it.
    fn side_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>);
    /// Focus is in the page or in the card's own field, which sits outside
    /// the page: either way Escape is the page's.
    fn side_holds_focus(&self, window: &Window, cx: &App) -> bool {
        let (page, field) = self.side_focus(cx);
        page.contains_focused(window, cx) || field.contains_focused(window, cx)
    }
}

pub(crate) struct SideCard<P: SideList> {
    page: WeakEntity<P>,
    _redraw: Subscription,
}

impl<P: SideList> SideCard<P> {
    /// The card for `page`, handed to it: from now on its list draws here.
    pub(crate) fn attach(page: &Entity<P>, cx: &mut App) {
        let card = cx.new(|cx| Self {
            page: page.downgrade(),
            // The list reads the page's state, so it redraws when that does.
            _redraw: cx.observe(page, |_, _, cx| cx.notify()),
        });
        page.update(cx, |page, _| page.set_side_card(card.into()));
    }
}

impl<P: SideList> Render for SideCard<P> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(page) = self.page.upgrade() else {
            return div().into_any_element();
        };
        let (focus, field) = page.read(cx).side_focus(cx);
        let keys = self.page.clone();
        let list = page.update(cx, |page, cx| page.side(window, cx));
        div()
            .h_full()
            .flex()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !field.is_focused(window) {
                    window.focus(&focus, cx);
                }
            })
            .on_key_down(move |event, window, cx| {
                let _ = keys.update(cx, |page, cx| page.side_key(event, window, cx));
            })
            .child(list)
            .into_any_element()
    }
}
