//! The V3 nav's Projects zone: one row per project, no dropdown. The
//! focused project is open: its live chats first, then recent ones, under
//! a hairline. Every other project is one closed row with its live count
//! or how long since its last chat. Measured from the design board
//! `Nav.dc.html` (V3, decided 2026-12-16).
//!
//! Which projects show is decided by [`shown`], apart from drawing.
use super::*;

/// Closed projects listed before "Show N more". The open one always shows.
pub(in crate::shell) const PREVIEW: usize = 6;
/// `.prow`: a closed project's row, and the open one's.
const ROW_HEIGHT: f32 = 30.;
const OPEN_HEIGHT: f32 = 32.;
/// `.grp`: the zone's heading.
const HEADING_HEIGHT: f32 = 30.;
/// The open project's chats sit under a hairline this far in, then pad.
const NEST_MARGIN: f32 = 15.;
const NEST_PAD: f32 = 14.;

/// The projects the zone lists, in the user's order, and how many "Show N
/// more" holds back. The first [`PREVIEW`] show, and `open` always does,
/// in its own place, or first when the list lacks it.
pub(in crate::shell) fn shown(projects: &[String], open: &str, all: bool) -> (Vec<String>, usize) {
    let mut kept = 0;
    let shown: Vec<String> = projects
        .iter()
        .filter(|project| {
            let keep = all || kept < PREVIEW || project.as_str() == open;
            if keep && project.as_str() != open {
                kept += 1;
            }
            keep
        })
        .cloned()
        .collect();
    let more = projects.len() - shown.len();
    let mut shown = shown;
    // The open project always shows, even one missing from the list.
    if !open.is_empty() && !shown.iter().any(|p| p == open) {
        shown.insert(0, open.to_owned());
    }
    (shown, more)
}

/// A closed project's trailing count: what needs you, else what runs.
pub(in crate::shell) fn live_count(info: &crate::pickers::ProjectInfo) -> Option<(Live, usize)> {
    if info.needs_you > 0 {
        Some((Live::NeedsYou, info.needs_you))
    } else if info.running > 0 {
        Some((Live::Running, info.running))
    } else {
        None
    }
}

/// A closed row's end: what needs you or runs, in its colour, else how long
/// since its last chat.
fn trailing(info: &crate::pickers::ProjectInfo) -> Option<AnyElement> {
    let Some((live, count)) = live_count(info) else {
        return (!info.age.is_empty()).then(|| {
            div()
                .text_size(px(11.))
                .text_color(faint_ink())
                .child(info.age.clone())
                .into_any()
        });
    };
    let ink = match live {
        Live::NeedsYou => wait_ink(),
        Live::Running => accent_color(),
    };
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(11.))
            .text_color(ink)
            .child(live_dot(Some(live)))
            .child(count.to_string())
            .into_any(),
    )
}

/// `.grp .r > span`: a 22px button on the zone's heading.
fn heading_button(
    id: &'static str,
    label: &'static str,
    glyph: &'static str,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .size(px(22.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(faint_ink())
        .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
        .child(icon(glyph, 13.))
}

/// `.grp`: a zone's heading, "Pilots" or "Projects", with its buttons.
pub(in crate::shell) fn group_heading(label: &'static str) -> gpui::Div {
    div()
        .debug_selector(move || format!("rail-section-{label}"))
        .w_full()
        .h(px(HEADING_HEIGHT))
        .pl(px(10.))
        .pr(px(3.))
        .flex()
        .items_center()
        .gap(px(2.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(faint_ink())
        .child(div().flex_1().child(label))
}

/// Wraps one of the open project's rows in its hairline indent, so the
/// rows read as the project's own.
pub(in crate::shell) fn nested(row: AnyElement) -> AnyElement {
    // A list item's own margin is not laid out: pad an outer box instead.
    div()
        .pl(px(NEST_MARGIN))
        .child(
            div()
                .pl(px(NEST_PAD))
                .border_l_1()
                .border_color(content(0.08))
                .pb_px()
                .child(row),
        )
        .into_any()
}

impl Shell {
    /// "Projects", then the session filter and Add project.
    pub(in crate::shell) fn rail_projects_heading(&mut self, cx: &mut Context<Self>) -> AnyElement {
        group_heading("Projects")
            .child(self.sidebar_filter_button(cx))
            .child(
                heading_button("rail-add-project", "Add project", "plus")
                    .on_click(cx.listener(|this, _, _, cx| this.open_project(cx))),
            )
            .into_any()
    }

    /// One project: chevron, tile, name, machine chip when it is on another
    /// machine, then its live count or age. The open one is tinted with
    /// the project's colour and ends in New chat; a click closes it. A
    /// click on any other opens it. A right click opens the project menu.
    pub(in crate::shell) fn rail_project_row(
        &mut self,
        project: &str,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let appearance = self.appearance(project);
        let tint: Hsla = rgb(appearance.color(project)).into();
        let label = self.project_label(project);
        let place = crate::pickers::project_place(project);
        let current = project == self.workspace.project;
        let expanded = open && current;
        let info = self
            .sidebar_list
            .projects
            .get(project)
            .cloned()
            .unwrap_or_default();
        let blank = current && self.active_session_is_blank(cx);
        let trailing = (!current).then(|| trailing(&info)).flatten();
        let path = project.to_owned();
        let menu = project.to_owned();
        let selector = format!("rail-project-{label}");
        div()
            .id(SharedString::from(format!("rail-project-{project}")))
            .debug_selector(move || selector.clone())
            .group("rail-project")
            .relative()
            .role(Role::Button)
            .aria_label(if current {
                format!("{label}, open")
            } else {
                label.to_string()
            })
            .aria_description(project.to_owned())
            .aria_expanded(expanded)
            .cursor_pointer()
            .w_full()
            .h(px(if current { OPEN_HEIGHT } else { ROW_HEIGHT }))
            .px(px(10.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .text_color(content(0.86))
            .when(current, |d| {
                d.bg(tint.opacity(0.1))
                    .border_1()
                    .border_color(tint.opacity(0.28))
            })
            .when(!current, |d| d.hover(|s| s.bg(content(0.06))))
            .child(
                icon(
                    if expanded {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    12.,
                )
                .flex_shrink_0()
                .text_color(faint_ink()),
            )
            .child(project_tile(&appearance, project, 20., 7., 12.))
            .child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .font_weight(if current {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if current { content(1.) } else { content(0.86) })
                    .child(label.clone()),
            )
            .when(place.other_machine, |d| {
                d.child(crate::pickers::machine_chip(
                    &place,
                    format!("rail-project-machine-{project}"),
                ))
            })
            .child(div().flex_1())
            .children(trailing)
            .when(current, |d| {
                d.child(
                    div()
                        .id("rail-new-chat")
                        .debug_selector(|| "sidebar-new-thread".into())
                        .role(Role::Button)
                        .aria_label(format!("New chat in {label}"))
                        .tooltip(|_, cx| {
                            let hint = vec![format!("New chat  {MOD}T").into()];
                            cx.new(|_| crate::conversation::LinesTooltip(hint)).into()
                        })
                        .cursor_pointer()
                        .size(px(20.))
                        .rounded(px(6.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(content(if blank { 0.16 } else { 0.08 }))
                        .border_1()
                        .border_color(content(0.12))
                        .text_color(content(1.))
                        .hover(|s| s.bg(content(0.14)))
                        .child(icon("plus", 12.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.new_chat(cx);
                        })),
                )
                .child(self.project_anchor.probe())
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if path == this.workspace.project {
                    this.toggle_rail_project(cx);
                } else {
                    this.select_project(path.clone(), window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let target = MenuTarget::Project { path: menu.clone() };
                    this.open_menu(target, Anchor::Point(event.position), window, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any()
    }

    /// "Show N more" under the projects: lists every project, until the
    /// app quits.
    pub(in crate::shell) fn rail_more_projects_row(
        &mut self,
        more: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("rail-more-projects")
            .debug_selector(|| "rail-more-projects".into())
            .role(Role::Button)
            .aria_label(format!("Show {more} more projects"))
            .cursor_pointer()
            .w_full()
            .h(px(24.))
            .px(px(10.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .text_size(px(11.5))
            .text_color(faint_ink())
            .hover(|s| s.bg(content(0.06)).text_color(content(1.)))
            .child(format!("Show {more} more"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.sidebar_list.all_projects = true;
                this.sidebar_list.invalidate_structure();
                this.notify_sidebar(cx);
            }))
            .into_any()
    }

    /// Closes the open project's list, or opens it again.
    pub(in crate::shell) fn toggle_rail_project(&mut self, cx: &mut Context<Self>) {
        let project = self.workspace.project.clone();
        if !self.sidebar_list.closed.remove(&project) {
            self.sidebar_list.closed.insert(project);
        }
        self.sidebar_list.invalidate_structure();
        self.notify_sidebar(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projects(n: usize) -> Vec<String> {
        (0..n).map(|ix| format!("/p{ix}")).collect()
    }

    #[test]
    fn a_short_list_shows_every_project() {
        let all = projects(3);
        assert_eq!(shown(&all, "/p1", false), (all.clone(), 0));
    }

    #[test]
    fn past_the_preview_the_rest_wait_behind_show_more() {
        let all = projects(PREVIEW + 4);
        let (list, more) = shown(&all, "/p0", false);
        assert_eq!(
            list,
            all[..PREVIEW + 1].to_vec(),
            "the open one plus six closed"
        );
        assert_eq!(more, 3);
        assert_eq!(shown(&all, "/p0", true), (all.clone(), 0));
    }

    #[test]
    fn the_open_project_shows_in_its_place_even_past_the_preview() {
        let all = projects(PREVIEW + 4);
        let open = all[PREVIEW + 2].clone();
        let (list, more) = shown(&all, &open, false);
        assert_eq!(list.len(), PREVIEW + 1);
        assert_eq!(list.last(), Some(&open));
        assert_eq!(more, 3);
    }

    #[test]
    fn an_open_project_missing_from_the_list_still_leads_it() {
        let all = projects(2);
        let (list, more) = shown(&all, "/elsewhere", false);
        assert_eq!(list, ["/elsewhere", "/p0", "/p1"]);
        assert_eq!(more, 0);
    }

    #[test]
    fn a_closed_row_counts_what_needs_you_before_what_runs() {
        let info = |needs_you, running| crate::pickers::ProjectInfo {
            needs_you,
            running,
            ..Default::default()
        };
        assert_eq!(live_count(&info(2, 3)), Some((Live::NeedsYou, 2)));
        assert_eq!(live_count(&info(0, 1)), Some((Live::Running, 1)));
        assert_eq!(live_count(&info(0, 0)), None);
    }

    /// The rail as the fixture opens it: "gespan" open, "another-project"
    /// closed above it.
    fn rail(cx: &mut gpui::TestAppContext) -> (gpui::WindowHandle<Shell>, gpui::VisualTestContext) {
        let (window, _, _) = super::super::super::tests::window(cx);
        let visual = gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        (window, visual)
    }

    /// The projects whose chats the rail lists.
    fn listed(window: gpui::WindowHandle<Shell>, cx: &mut gpui::VisualTestContext) -> Vec<String> {
        window
            .update(cx, |shell, _, _| shell.sidebar_list.open_projects())
            .unwrap()
    }

    #[gpui::test]
    fn the_open_project_heads_its_chats_and_ends_in_new_chat(cx: &mut gpui::TestAppContext) {
        let (_window, mut visual) = rail(cx);
        let card = visual.debug_bounds("rail-project-card").unwrap();
        let heading = visual.debug_bounds("rail-section-Projects").unwrap();
        let open = visual.debug_bounds("rail-project-gespan").unwrap();
        let closed = visual.debug_bounds("rail-project-another-project").unwrap();
        let new = visual.debug_bounds("sidebar-new-thread").unwrap();
        // The board: a 30px heading, then rows in the user's order, the open
        // one 32px tall and the closed one 30px.
        assert!(card.contains(&heading.center()));
        assert_eq!(heading.size.height, px(30.));
        assert!(heading.bottom() <= closed.top() && closed.bottom() <= open.top());
        assert_eq!((open.size.height, closed.size.height), (px(32.), px(30.)));
        // New chat is the open row's last 20px button, on its line.
        assert_eq!(new.size, gpui::size(px(20.), px(20.)));
        assert!(open.contains(&new.center()));
        assert!(open.right() - new.right() <= px(12.));
        // No switcher, no Search field and no New thread row are left.
        for gone in [
            "sidebar-project-button",
            "sidebar-navigation-Search",
            "rail-zone-Everywhere",
        ] {
            assert!(visual.debug_bounds(gone).is_none(), "{gone}");
        }
    }

    #[gpui::test]
    fn a_click_opens_another_project_and_the_open_one_folds(cx: &mut gpui::TestAppContext) {
        let (window, mut visual) = rail(cx);
        assert_eq!(
            listed(window, &mut visual),
            ["/work/gespan"],
            "its chats are listed"
        );
        let open = visual.debug_bounds("rail-project-gespan").unwrap();
        visual.simulate_click(open.center(), Default::default());
        visual.run_until_parked();
        assert!(listed(window, &mut visual).is_empty(), "a click folds it");
        let open = visual.debug_bounds("rail-project-gespan").unwrap();
        visual.simulate_click(open.center(), Default::default());
        visual.run_until_parked();
        assert_eq!(
            listed(window, &mut visual),
            ["/work/gespan"],
            "and opens it again"
        );
        let other = visual.debug_bounds("rail-project-another-project").unwrap();
        visual.simulate_click(other.center(), Default::default());
        visual.run_until_parked();
        let project = window
            .update(&mut visual, |shell, _, _| shell.workspace.project.clone())
            .unwrap();
        assert_eq!(project, "/work/another-project");
    }

    #[gpui::test]
    fn only_a_project_on_another_machine_wears_a_chip(cx: &mut gpui::TestAppContext) {
        let (window, mut visual) = rail(cx);
        let remote = gespan_core::remote::remote_path("box", "/home/dev/gespan");
        assert!(
            visual
                .debug_bounds("rail-project-machine-/work/gespan")
                .is_none(),
            "this machine needs no chip"
        );
        window
            .update(&mut visual, |shell, _, cx| {
                shell.workspace.projects.push(remote.clone());
                shell.sidebar_list.invalidate_structure();
                shell.notify_sidebar(cx);
            })
            .unwrap();
        visual.run_until_parked();
        visual.refresh().unwrap();
        let selector: &'static str =
            Box::leak(format!("rail-project-machine-{remote}").into_boxed_str());
        assert_eq!(visual.debug_bounds(selector).unwrap().size.height, px(18.));
    }
}
