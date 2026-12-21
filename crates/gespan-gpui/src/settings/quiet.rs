//! Quiet cards (V3): the page, card, header and row every settings surface
//! draws with, after the design's `.sa-page`, `.sa-card`, `.sa-ch` and
//! `.sa-row`. Settings and a Pilot's Settings share them, so a page reads
//! the same wherever it opens.
//!
//! A quiet card has no border: a faint fill and a top highlight set it off
//! the plane. Its title sits inside, as the card's first row, and rows part
//! on hairlines inset 16px from each side.
#![deny(clippy::indexing_slicing, clippy::unwrap_used, clippy::expect_used)]
use crate::glass::Tone;
use crate::theme::{content, icon, is_light, white};
use gpui::{
    BoxShadow, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
    px,
};

/// The page column's widest, as `.sa-page` sets it.
pub(crate) const PAGE_WIDTH: f32 = 736.;
/// A card's rounding.
pub(crate) const CARD_RADIUS: f32 = 14.;
/// A card header's height (`.sa-ch`).
pub(crate) const HEAD_HEIGHT: f32 = 44.;
/// The least a row stands (`.sa-row`).
pub(crate) const ROW_MIN_HEIGHT: f32 = 56.;
/// How far a row's hairline stops short of each side.
pub(crate) const HAIRLINE_INSET: f32 = 16.;
/// A control's height: pickers, buttons, icon buttons.
pub(crate) const CONTROL_HEIGHT: f32 = 28.;

fn wash(alpha: f32) -> Hsla {
    if is_light() {
        content(alpha * 1.2)
    } else {
        white(alpha)
    }
}

/// Muted copy: descriptions and the page's subtitle.
pub(crate) fn muted() -> Hsla {
    content(0.6)
}

/// The page's column: centred, at most [`PAGE_WIDTH`] wide.
pub(crate) fn page() -> Div {
    div()
        .w_full()
        .max_w(px(PAGE_WIDTH))
        .mx_auto()
        .flex()
        .flex_col()
}

/// The page's title (`.sa-h`) over the line saying what it holds.
pub(crate) fn title(title: impl Into<SharedString>, subtitle: impl Into<SharedString>) -> Div {
    div()
        .debug_selector(|| "quiet-title".into())
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(22.))
                .line_height(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(content(1.))
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(muted())
                .child(subtitle.into()),
        )
}

/// A quiet card. Put a [`head`] and [`row`]s inside.
pub(crate) fn card() -> Div {
    div()
        .rounded(px(CARD_RADIUS))
        .bg(wash(0.04))
        .shadow(vec![BoxShadow::new(px(0.), px(1.), wash(0.05)).inset()])
        .overflow_hidden()
        .flex()
        .flex_col()
}

/// A card's header row: its title, small and muted. Add an action after it
/// with [`trailing`].
pub(crate) fn head(title: impl Into<SharedString>) -> Div {
    div()
        .h(px(HEAD_HEIGHT))
        .flex_shrink_0()
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(content(0.64))
                .child(title.into()),
        )
}

/// Pushes what follows to the end of a header or row.
pub(crate) fn trailing() -> Div {
    div().ml_auto().flex().items_center().gap(px(6.))
}

/// A row. `first` is the card's first row, under its header or at its top:
/// it has no hairline above it.
pub(crate) fn row(first: bool) -> Div {
    div()
        .relative()
        .min_h(px(ROW_MIN_HEIGHT))
        .px(px(16.))
        .py(px(12.))
        .flex()
        .items_center()
        .gap(px(24.))
        .when(!first, |d| d.child(hairline()))
}

/// The 1px line above a row, inset from both sides.
pub(crate) fn hairline() -> Div {
    div()
        .absolute()
        .top_0()
        .left(px(HAIRLINE_INSET))
        .right(px(HAIRLINE_INSET))
        .h(px(1.))
        .bg(wash(0.055))
}

/// A 1px ring drawn inside a card, as a highlight: the card has no border,
/// so a border would shift its rows.
pub(crate) fn ring(color: Hsla) -> Vec<gpui::BoxShadow> {
    vec![
        gpui::BoxShadow::new(px(0.), px(0.), color)
            .spread_radius(px(1.))
            .inset(),
    ]
}

/// A row's name (`.sa-t`) over its description (`.sa-d`).
pub(crate) fn label(title: impl Into<SharedString>, description: Option<SharedString>) -> Div {
    label_with(title, description.map(wrap))
}

/// A row's name over any element under it, such as a [`path`] or a
/// truncated [`line`].
pub(crate) fn label_with(title: impl Into<SharedString>, under: Option<impl IntoElement>) -> Div {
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
                .child(title.into()),
        )
        .when_some(under, |d, under| d.child(div().mt(px(2.)).child(under)))
}

/// A muted description (`.sa-d`) that wraps: a long one grows its row
/// instead of ending in "…".
pub(crate) fn wrap(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(muted())
        .child(text.into())
}

/// A muted one-line description (`.sa-d`), cut short when it runs long.
pub(crate) fn line(text: impl Into<SharedString>) -> Div {
    div()
        .truncate()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(muted())
        .child(text.into())
}

/// A 30×18 switch with a 14px knob that casts a small shadow (`.toggle`).
/// The caller adds its id's selector and the click.
pub(crate) fn switch(
    id: impl Into<ElementId>,
    aria: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(aria.into())
        .aria_toggled(if on {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .relative()
        .flex_shrink_0()
        .rounded_full()
        .h(px(18.))
        .w(px(30.))
        .bg(if on {
            crate::theme::accent_color()
        } else {
            content(0.16)
        })
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(if on { 14. } else { 2. }))
                .size(px(14.))
                .rounded_full()
                .bg(gpui::rgb(0xffffff))
                .shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(1.), gpui::black().opacity(0.4))
                        .blur_radius(px(3.)),
                ]),
        )
}

/// A picker (`.sa-pick`): the value and a caret.
pub(crate) fn pick(id: impl Into<ElementId>, aria: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(aria.into())
        .cursor_pointer()
        .flex_none()
        .h(px(CONTROL_HEIGHT))
        .max_w(px(260.))
        .pl(px(10.))
        .pr(px(8.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.5))
        .text_color(content(0.86))
        .bg(wash(0.05))
        .shadow(vec![
            BoxShadow::new(px(0.), px(0.), wash(0.06))
                .spread_radius(px(1.))
                .inset(),
        ])
        .hover(|s| s.bg(wash(0.08)))
}

/// The caret a [`pick`] ends with.
pub(crate) fn caret() -> impl IntoElement {
    icon("chevron-down", 10.).text_color(content(0.42))
}

/// A segmented control's track (`.sa-seg`). Put [`option`]s inside.
pub(crate) fn segmented(id: impl Into<ElementId>, aria: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(aria.into())
        .flex_none()
        .flex()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(10.))
        .bg(wash(0.045))
}

/// One option on a [`segmented`] track; the chosen one is lit.
pub(crate) fn option(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .aria_selected(on)
        .cursor_pointer()
        .h(px(26.))
        .px(px(10.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .whitespace_nowrap()
        .text_size(px(12.))
        .map(|d| {
            if on {
                d.bg(wash(0.10))
                    .text_color(content(1.))
                    .shadow(vec![BoxShadow::new(px(0.), px(1.), wash(0.08)).inset()])
            } else {
                d.text_color(content(0.6))
                    .hover(|s| s.text_color(content(0.92)))
            }
        })
        .child(label)
}

/// A state chip (`.sa-chip`): a dot and a word on a faint tint.
pub(crate) fn chip(label: impl Into<SharedString>, tone: Tone) -> Div {
    let ink = tone.ink();
    let fill = match tone {
        Tone::Muted => wash(0.06),
        Tone::Ok | Tone::Bad | Tone::Running | Tone::Waiting => ink.opacity(0.09),
    };
    div()
        .flex_none()
        .h(px(20.))
        .px(px(7.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(5.))
        .whitespace_nowrap()
        .text_size(px(11.))
        .bg(fill)
        .text_color(ink)
        .child(div().size(px(6.)).rounded_full().bg(ink))
        .child(label.into())
}

/// The weights of a quiet button (`.sa-btn`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Weight {
    /// Text only.
    Ghost,
    /// Red text on a red wash: it destroys something.
    Danger,
}

/// A 28px quiet button.
pub(crate) fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    weight: Weight,
) -> Stateful<Div> {
    let label = label.into();
    let danger = Tone::Bad.ink();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .cursor_pointer()
        .flex_none()
        .h(px(CONTROL_HEIGHT))
        .px(px(11.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(7.))
        .whitespace_nowrap()
        .text_size(px(12.5))
        .map(|d| match weight {
            Weight::Ghost => d
                .text_color(content(0.64))
                .hover(|s| s.bg(wash(0.06)).text_color(content(1.))),
            Weight::Danger => d
                .bg(danger.opacity(0.08))
                .text_color(danger)
                .hover(|s| s.bg(danger.opacity(0.14))),
        })
        .child(label)
}

/// A 28px square action (`.sa-ib`) whose glyph says enough.
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    aria: impl Into<SharedString>,
    glyph: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(aria.into())
        .cursor_pointer()
        .flex_none()
        .size(px(CONTROL_HEIGHT))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(content(0.6))
        .hover(|s| s.bg(wash(0.06)).text_color(content(1.)))
        .child(icon(glyph, 13.))
}

/// A path in a description: monospace, a little smaller.
pub(crate) fn path(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(crate::fonts::monospace())
        .text_size(px(11.5))
        .text_color(muted())
        .child(text.into())
}
