//! The one list row the Pilot panel's lists share (History's sessions, Docs'
//! documents): a title over a muted detail, an optional icon tile before
//! them, and whatever the list puts after (a diff pill, a badge). A list
//! picks its [`Frame`] and each row's [`Wash`]; it adds its trailing
//! element and click itself.
use crate::theme::{content, icon, is_light};
use gpui::{
    Div, ElementId, Hsla, InteractiveElement, ParentElement, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px, rgb,
};

/// Where a row sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Frame {
    /// Inside a group's card: rows part on a hairline and keep square.
    Ruled,
    /// On the panel: each row is its own rounded tile.
    Free,
}

/// A row's background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wash {
    Plain,
    /// Kept at the top of its list (a pinned doc): a faint wash.
    Pinned,
    Selected,
}

/// The row's facts; [`ListRow::render`] lays them out.
pub(super) struct ListRow {
    pub title: SharedString,
    pub detail: SharedString,
    /// A glyph in a 26px tile before the text.
    pub icon: Option<&'static str>,
    pub wash: Wash,
    pub frame: Frame,
}

/// The panel's muted inks: content alpha in light themes, the board's grey
/// in dark ones.
pub(super) fn ink(light_alpha: f32, dark: u32) -> Hsla {
    if is_light() {
        content(light_alpha)
    } else {
        rgb(dark).into()
    }
}

impl ListRow {
    /// The row, with `id`, its test `selector` and what a screen reader
    /// says for it. Add the trailing element and the click after.
    pub(super) fn render(
        self,
        id: impl Into<ElementId>,
        selector: String,
        aria: impl Into<SharedString>,
    ) -> Stateful<Div> {
        let wash = match self.wash {
            Wash::Plain => None,
            Wash::Pinned => Some(content(0.04)),
            Wash::Selected => Some(content(0.10)),
        };
        div()
            .id(id)
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(aria.into())
            .cursor_pointer()
            .flex()
            .items_center()
            .py(px(4.))
            .map(|d| match self.frame {
                Frame::Ruled => d
                    .min_h(px(40.))
                    .gap(px(8.))
                    .px(px(12.))
                    .border_t_1()
                    .border_color(content(0.04)),
                Frame::Free => d.min_h(px(44.)).gap(px(10.)).px(px(10.)).rounded(px(10.)),
            })
            .when_some(wash, |d, wash| d.bg(wash))
            .when(self.wash != Wash::Selected, |d| {
                d.hover(|s| s.bg(content(0.06)))
            })
            .children(self.icon.map(|glyph| {
                div()
                    .size(px(26.))
                    .flex_shrink_0()
                    .rounded(px(7.))
                    .bg(content(0.06))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(glyph, 14.).text_color(ink(0.64, 0xa3a3a3)))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(content(0.92))
                            .child(self.title),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .text_color(ink(0.55, 0x8a8a8a))
                            .child(self.detail),
                    ),
            )
    }
}
