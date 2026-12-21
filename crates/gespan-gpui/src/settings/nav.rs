//! SettingsNav (V3 `.setnav3`): the rail body while Settings is open. Back
//! and the search head it; each group of [`model::GROUPS`] is a zone card
//! of 28px rows; the build sits at the foot.
use super::{Section, model};
use crate::theme::*;
use gpui::{
    AnyElement, App, BoxShadow, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

/// A row's height, and the back link's.
pub(super) const ROW_HEIGHT: f32 = 28.;

/// One page's row: its glyph in its own tint, its name; the open page lit.
fn row(item: Section, active: bool) -> Stateful<gpui::Div> {
    let id: SharedString = format!("settings-nav-{}", item.id()).into();
    let glyph: gpui::Hsla = match item.tint() {
        Some((dark, light)) => gpui::rgb(if is_light() { light } else { dark }).into(),
        None => content(0.62),
    };
    div()
        .id(ElementId::Name(id.clone()))
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(item.label())
        .aria_selected(active)
        .w_full()
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(9.))
        .rounded(px(8.))
        .px(px(10.))
        .cursor_pointer()
        .map(|d| {
            if active {
                d.bg(content(0.11))
                    .text_color(content(1.))
                    .shadow(vec![BoxShadow::new(px(0.), px(1.), white(0.08)).inset()])
            } else {
                d.text_color(content(0.82))
                    .hover(|s| s.bg(content(0.06)).text_color(content(1.)))
            }
        })
        .child(
            gpui::svg()
                .path(item.icon())
                .size(px(15.))
                .flex_shrink_0()
                .text_color(glyph),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_size(px(12.5))
                .line_height(px(16.))
                .child(item.label()),
        )
}

/// A group's zone card (`.sn3-zone`): its label, then its rows.
fn zone(
    group: &'static str,
    sections: &'static [Section],
    open: Section,
    select: impl Fn(Section, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    div()
        .debug_selector(move || format!("settings-nav-zone-{group}"))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .p(px(4.))
        .rounded(px(12.))
        .bg(content(0.025))
        .shadow(super::quiet::ring(content(0.07)))
        .child(
            div()
                .px(px(10.))
                .pt(px(8.))
                .pb(px(4.))
                .text_size(px(11.))
                .line_height(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(content(0.55))
                .child(group),
        )
        .children(sections.iter().map(|&item| {
            let select = select.clone();
            row(item, item == open).on_click(move |_, window, cx| select(item, window, cx))
        }))
}

/// "← Back to app" (`.sn3-back`).
fn back_link(back: impl Fn(&mut Window, &mut App) + 'static) -> impl IntoElement {
    div()
        .id("settings-nav-back")
        .debug_selector(|| "settings-nav-back".into())
        .role(Role::Button)
        .aria_label("Back to app")
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .px(px(10.))
        .rounded(px(8.))
        .text_size(px(12.5))
        .text_color(content(0.64))
        .cursor_pointer()
        .hover(|s| s.bg(content(0.06)).text_color(content(1.)))
        .child(icon("chevron-left", 13.).text_color(content(0.55)))
        .child("Back to app")
        .on_click(move |_, window, cx| back(window, cx))
}

/// The nav: back and search, the zones (scrolling), the build at the foot.
pub(crate) fn nav(
    section: Section,
    search: AnyElement,
    select: impl Fn(Section, &mut Window, &mut App) + Clone + 'static,
    back: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id("settings-nav")
        .debug_selector(|| "settings-nav".into())
        .role(Role::Navigation)
        .aria_label("Settings")
        .size_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(10.))
        .pt(px(4.))
        .pb(px(10.))
        .child(back_link(back))
        .child(div().flex_shrink_0().child(search))
        .child(
            div()
                .id("settings-nav-scroll")
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(
                    model::GROUPS
                        .iter()
                        .map(|(group, sections)| zone(group, sections, section, select.clone())),
                ),
        )
        .child(
            div()
                .debug_selector(|| "settings-nav-foot".into())
                .flex_shrink_0()
                .h(px(ROW_HEIGHT))
                .px(px(10.))
                .flex()
                .items_center()
                .text_size(px(11.5))
                .text_color(content(0.48))
                .child(format!(
                    "Gespan {}",
                    crate::notifications::updater::version()
                )),
        )
        .into_any_element()
}
