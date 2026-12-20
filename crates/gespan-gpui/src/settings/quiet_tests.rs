//! Settings in quiet cards (V3 Settings A): each group is one card with its
//! title inside, rows stand 56px on inset hairlines in a 736px column, and
//! the nav is a stack of zone cards over the build.
use super::*;
use gpui::{
    Bounds, Pixels, TestAppContext, VisualTestContext, WindowBounds, WindowOptions, point, size,
};
use std::{cell::Cell, rc::Rc};

fn open(
    section: Section,
    cx: &mut TestAppContext,
) -> (gpui::WindowHandle<SettingsView>, VisualTestContext) {
    let window = cx.update(|cx| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(1200.), px(2400.)),
                ))),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx| {
                    let mut view = SettingsView::new(
                        section,
                        Preferences::default(),
                        SettingsContext::default(),
                        cx,
                    );
                    view.discovery_task = None;
                    view.discovery_loading = false;
                    view
                })
            },
        )
        .unwrap()
    });
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.refresh().unwrap();
    (window, visual)
}

fn bounds(visual: &mut VisualTestContext, selector: &str) -> Bounds<Pixels> {
    let selector: &'static str = selector.to_owned().leak();
    visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
}

#[gpui::test]
fn a_group_is_one_card_with_its_title_inside_and_rows_on_hairlines(cx: &mut TestAppContext) {
    let (_, mut visual) = open(Section::Chat, cx);
    let visual = &mut visual;
    let header = bounds(visual, "settings-page-header");
    let layout = bounds(visual, "settings-row-transcript-layout");
    let anchor = bounds(visual, "settings-row-anchor-prompts");
    let reveal = bounds(visual, "settings-row-paced-reveal");
    // The column is the design's 736px, and the page header spans it.
    assert_eq!(header.size.width, px(quiet::PAGE_WIDTH));
    // The Transcript title is the card's 44px header: its first row sits
    // the page's 24px gap plus that header below the page title.
    let above = layout.top() - header.bottom();
    assert!(
        (above - px(24. + quiet::HEAD_HEIGHT)).abs() < px(1.),
        "first row {above:?} below the title"
    );
    // Rows run edge to edge inside the card, touching, at least 56 tall.
    for row in [layout, anchor, reveal] {
        assert!(row.size.height >= px(quiet::ROW_MIN_HEIGHT), "{row:?}");
        assert_eq!(row.size.width, px(quiet::PAGE_WIDTH));
    }
    assert_eq!(anchor.top(), layout.bottom());
    assert_eq!(reveal.top(), anchor.bottom());
}

#[gpui::test]
fn segmented_choices_are_the_quiet_track_and_still_set_their_preference(cx: &mut TestAppContext) {
    let (view, mut visual) = open(Section::Chat, cx);
    let visual = &mut visual;
    let track = bounds(visual, "settings-segmented-follow-up");
    let queue = bounds(visual, "settings-follow-up-queue");
    let steer = bounds(visual, "settings-follow-up-steer");
    // 26px options on a 2px-padded track, side by side.
    assert_eq!(queue.size.height, px(26.));
    assert_eq!(track.size.height, px(30.));
    assert!(queue.right() <= steer.left());
    visual.simulate_click(steer.center(), Default::default());
    visual.run_until_parked();
    let steering = view
        .update(visual, |v, _, _| v.prefs.follow_up.clone())
        .unwrap();
    assert_eq!(steering, "steer");
}

/// The nav alone, as the shell's rail draws it.
struct Rail {
    open: Section,
    picked: Rc<Cell<Option<Section>>>,
    back: Rc<Cell<bool>>,
}

impl Render for Rail {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        let back = self.back.clone();
        nav(
            self.open,
            div().h(px(30.)).into_any_element(),
            move |section, _, _| picked.set(Some(section)),
            move |_, _| back.set(true),
        )
    }
}

#[gpui::test]
fn the_nav_is_a_zone_card_per_group_over_the_build(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(None));
    let back = Rc::new(Cell::new(false));
    let (picked_in, back_in) = (picked.clone(), back.clone());
    let (_, visual) = cx.add_window_view(move |_, _| Rail {
        open: Section::Chat,
        picked: picked_in,
        back: back_in,
    });
    visual.run_until_parked();
    let back_link = bounds(visual, "settings-nav-back");
    assert_eq!(back_link.size.height, px(nav::ROW_HEIGHT));
    let mut previous: Option<Bounds<Pixels>> = None;
    for (group, sections) in model::GROUPS {
        let zone = bounds(visual, &format!("settings-nav-zone-{group}"));
        assert!(zone.top() > back_link.bottom(), "{group} sits under back");
        // Zones stack 8px apart, in GROUPS' order.
        if let Some(above) = previous {
            assert_eq!(zone.top() - above.bottom(), px(8.), "{group}");
        }
        previous = Some(zone);
        for section in sections.iter() {
            let row = bounds(visual, &format!("settings-nav-{}", section.id()));
            assert!(zone.contains(&row.center()), "{} in {group}", section.id());
            assert_eq!(row.size.height, px(nav::ROW_HEIGHT));
        }
    }
    // The build sits at the foot, under every zone.
    let foot = bounds(visual, "settings-nav-foot");
    assert!(foot.top() >= previous.unwrap().bottom());
    // A row picks its page; back goes back.
    let providers = bounds(visual, "settings-nav-providers");
    visual.simulate_click(providers.center(), Default::default());
    assert_eq!(picked.get(), Some(Section::Providers));
    visual.simulate_click(back_link.center(), Default::default());
    assert!(back.get());
}

/// One quiet label in a narrow column.
struct Narrow;

impl Render for Narrow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(180.)).flex().child(
            quiet::label(
                "Permissions",
                Some(
                    "What the Pilot may do without asking you first, in every project it runs in."
                        .into(),
                ),
            )
            .debug_selector(|| "narrow-label".into()),
        )
    }
}

#[gpui::test]
fn a_long_description_wraps_and_grows_its_label(cx: &mut TestAppContext) {
    let (_, visual) = cx.add_window_view(|_, _| Narrow);
    visual.run_until_parked();
    let label = bounds(visual, "narrow-label");
    // An 18px title, 2px gap and at least two 18px description lines: cut
    // to one line with "…", it would stand 38px.
    assert!(label.size.height >= px(18. + 2. + 36.), "{label:?}");
}
