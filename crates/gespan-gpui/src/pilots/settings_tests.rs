//! A Pilot's Settings (V3) against PilotSetupA: a page in the chat's place,
//! its title with General / Soul / Memory beside it, quiet cards, and the
//! page head saying "/ Settings" with the close that brings the chat back.
use super::super::chrome::head_sub;
use super::super::panels::{OverviewTab, SettingsSection};
use super::super::tests::{Setup, setup};
use super::*;
use crate::settings::quiet;
use gespan_core::agent::AccessMode;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext};

fn bounds(visual: &mut VisualTestContext, selector: &str) -> Option<Bounds<Pixels>> {
    visual.debug_bounds(Box::leak(selector.to_owned().into_boxed_str()))
}

fn click(visual: &mut VisualTestContext, selector: &str) {
    let at = bounds(visual, selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
        .center();
    visual.simulate_click(at, Default::default());
    visual.run_until_parked();
}

/// A new Pilot, its Settings open at 1440×900.
fn opened(cx: &mut TestAppContext) -> (Setup, &mut VisualTestContext) {
    let s = setup(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let visual = VisualTestContext::from_window(s.window.into(), cx).into_mut();
    visual.simulate_resize(gpui::size(px(1440.), px(900.)));
    visual.run_until_parked();
    (s, visual)
}

fn access(s: &Setup, visual: &mut VisualTestContext) -> AccessMode {
    s.manager
        .read_with(visual, |m, cx| m.chat().unwrap().read(cx).settings.access)
}

#[test]
fn the_page_offers_ask_auto_and_full_and_names_any_other_mode() {
    let words: Vec<_> = OFFERED.iter().map(|(_, word)| *word).collect();
    assert_eq!(words, ["Ask", "Auto", "Full"]);
    assert!(offered(AccessMode::Supervised) && offered(AccessMode::Auto));
    assert!(offered(AccessMode::FullAccess));
    // Set from the chat's own picker: lit as themselves, never as one of
    // the three.
    assert!(!offered(AccessMode::ReadOnly));
    assert!(!offered(AccessMode::AutoAcceptEdits));
}

#[test]
fn the_permission_row_says_what_the_chats_picker_says_for_the_checked_mode() {
    use crate::popover::{MenuAction, MenuItem};
    let items = vec![
        MenuAction::new("access:read-only", "Read-only")
            .description("Inspect without changing files.")
            .into(),
        MenuItem::Note("Changes apply to the next turn.".into()),
        MenuAction::new("access:supervised", "Supervised")
            .description("Confirm commands using Cursor's permission policy.")
            .checked(true)
            .into(),
    ];
    assert_eq!(
        checked_description(items).as_deref(),
        Some("Confirm commands using Cursor's permission policy."),
        "a provider's own hint reaches the row"
    );
    let unchecked: Vec<MenuItem> = vec![
        MenuAction::new("access:auto", "Auto")
            .description("An AI reviewer can approve or deny actions.")
            .into(),
    ];
    assert_eq!(checked_description(unchecked), None);
}

#[test]
fn the_page_head_says_where_it_runs_or_that_settings_is_open() {
    assert_eq!(head_sub(false, "This Mac", Some("Opus")), "This Mac · Opus");
    // Before its chat has loaded a model, only the machine.
    assert_eq!(head_sub(false, "This Mac", None), "This Mac");
    assert_eq!(head_sub(false, "Remote", Some("")), "Remote");
    assert_eq!(head_sub(true, "This Mac", Some("Opus")), "/ Settings");
    assert_eq!(
        project_line("~/work/gespan", "This Mac"),
        "~/work/gespan · This Mac"
    );
}

#[gpui::test]
fn settings_is_a_titled_page_with_its_sections_as_tabs(cx: &mut TestAppContext) {
    let (s, visual) = opened(cx);
    // A new Pilot opens on its Settings, in the chat's place.
    assert!(s.manager.read_with(visual, |m, _| m.setup_open()));
    assert!(
        bounds(visual, "pilot-settings-dialog").is_some()
            || bounds(visual, "pilot-setup").is_some()
    );
    let title = bounds(visual, "quiet-title").unwrap();
    let nav = bounds(visual, "pilot-settings-navigation").unwrap();
    // The tabs end the title row, level with its bottom.
    assert!(nav.left() > title.right() - px(1.));
    assert_eq!(nav.bottom(), title.bottom());
    let tabs = ["General", "Soul", "Memory"]
        .map(|t| bounds(visual, &format!("pilot-settings-{t}")).unwrap());
    for pair in tabs.windows(2) {
        assert_eq!(pair[1].top(), pair[0].top(), "one row");
        assert_eq!(pair[1].left() - pair[0].right(), px(2.));
    }
    // The cards sit below in one column no wider than the page's.
    let cards = [
        "pilot-setup-identity",
        "pilot-setup-model",
        "pilot-setup-projects",
        "pilot-setup-conversation",
    ]
    .map(|c| bounds(visual, c).expect(c));
    assert!(cards[0].top() > title.bottom());
    assert!(cards[0].size.width <= px(quiet::PAGE_WIDTH - 56.));
    for pair in cards.windows(2) {
        assert_eq!(pair[1].left(), pair[0].left());
        assert_eq!(pair[1].top() - pair[0].bottom(), px(14.));
    }
    // Soul swaps the body; the title row and its tabs stay.
    click(visual, "pilot-settings-Soul");
    assert_eq!(
        s.manager.read_with(visual, |m, _| m.settings),
        Some(SettingsSection::Soul)
    );
    assert!(bounds(visual, "pilot-setup-identity").is_none());
    assert!(bounds(visual, "pilot-settings-navigation").is_some());
}

#[gpui::test]
fn permissions_are_one_click_and_the_choice_sticks(cx: &mut TestAppContext) {
    let (s, visual) = opened(cx);
    let model = bounds(visual, "pilot-setup-model").unwrap();
    let segmented = bounds(visual, "pilot-settings-access").unwrap();
    assert!(model.contains(&segmented.center()));
    click(visual, "pilot-access-Ask");
    assert_eq!(access(&s, visual), AccessMode::Supervised);
    click(visual, "pilot-access-Full");
    assert_eq!(access(&s, visual), AccessMode::FullAccess);
    assert!(bounds(visual, "pilot-access-other").is_none());
    // A mode set elsewhere shows lit after the three.
    s.manager.update(visual, |m, cx| {
        m.chat()
            .unwrap()
            .update(cx, |v, cx| v.pilot_access(AccessMode::ReadOnly, cx));
        cx.notify();
    });
    visual.run_until_parked();
    assert!(bounds(visual, "pilot-access-other").is_some());
    click(visual, "pilot-access-Auto");
    assert_eq!(access(&s, visual), AccessMode::Auto);
    assert!(bounds(visual, "pilot-access-other").is_none());
}

#[gpui::test]
fn any_project_can_go_while_another_is_left_and_the_next_becomes_default(cx: &mut TestAppContext) {
    let (s, visual) = opened(cx);
    // The only project stays: there would be nowhere left to work.
    assert!(bounds(visual, "pilot-project-default").is_some());
    assert!(bounds(visual, "pilot-remove-project-0").is_none());
    let website = format!("{}-website", s.project);
    let docs = format!("{}-docs", s.project);
    s.manager.update(visual, |m, cx| {
        if let Some(p) = m.roster.get_mut(&s.id) {
            p.projects.extend([website.clone(), docs.clone()]);
        }
        cx.notify();
    });
    visual.run_until_parked();
    // Add project sits in the card's header, not under its rows.
    let head = bounds(visual, "pilot-add-project").unwrap();
    let first = bounds(visual, "pilot-project-0").unwrap();
    assert!(head.bottom() <= first.top());
    let projects = |visual: &mut VisualTestContext| {
        s.manager
            .read_with(visual, |m, _| m.roster.get(&s.id).unwrap().projects.clone())
    };
    click(visual, "pilot-remove-project-2");
    assert_eq!(projects(visual), vec![s.project.clone(), website.clone()]);
    // A default added by mistake can go too; the next one takes its place.
    click(visual, "pilot-remove-project-0");
    assert_eq!(projects(visual), vec![website.clone()]);
    assert!(bounds(visual, "pilot-project-default").is_some());
    assert!(bounds(visual, "pilot-remove-project-0").is_none());
    let saved = Roster::load(&locked(&s.store).unwrap()).unwrap();
    assert_eq!(saved.get(&s.id).unwrap().projects, vec![website]);
}

#[gpui::test]
fn name_and_mascot_opens_the_pilots_look(cx: &mut TestAppContext) {
    let (s, visual) = opened(cx);
    assert!(s.manager.read_with(visual, |m, _| m.menu.is_none()));
    click(visual, "pilot-settings-look");
    assert!(s.manager.read_with(visual, |m, _| m.menu.is_some()));
    // Picking a mascot there is the Pilot's at once, and saved.
    let before = s
        .manager
        .read_with(visual, |m, _| m.current().unwrap().mascot.clone());
    let pick = gespan_core::project_appearance::MASCOTS
        .iter()
        .position(|m| *m != before)
        .unwrap();
    click(visual, &format!("pilot-mascot-{pick}"));
    let after = Roster::load(&locked(&s.store).unwrap())
        .unwrap()
        .get(&s.id)
        .unwrap()
        .mascot
        .clone();
    assert_eq!(after, gespan_core::project_appearance::MASCOTS[pick]);
}

#[gpui::test]
fn the_panels_settings_tab_opens_it_and_the_heads_close_brings_the_panel_back(
    cx: &mut TestAppContext,
) {
    let (s, visual) = opened(cx);
    // Open: no panel beside it, the head says "/ Settings" and offers only
    // the close.
    assert!(bounds(visual, "right-panel-frame").is_none());
    let sub = s
        .window
        .read_with(visual, |shell, cx| shell.pilot_head_sub(&s.id, cx))
        .unwrap();
    assert_eq!(sub.as_deref(), Some("/ Settings"));
    assert!(bounds(visual, "page-head-more").is_none());
    click(visual, "pilot-setup-back");
    assert!(!s.manager.read_with(visual, |m, _| m.setup_open()));
    let panel = bounds(visual, "right-panel-frame").expect("the chat brings the panel back");
    // The panel's head is as tall as the page head, its tabs then Settings.
    let head = bounds(visual, "pilot-overview-header").unwrap();
    assert_eq!(head.size.height, px(48.));
    let pipeline = bounds(visual, "pilot-overview-tab-Pipeline").unwrap();
    let settings = bounds(visual, "pilot-overview-tab-Settings").unwrap();
    assert!(panel.contains(&settings.center()));
    assert_eq!(settings.top(), pipeline.top());
    assert!(settings.left() > pipeline.right());
    let sub = s
        .window
        .read_with(visual, |shell, cx| shell.pilot_head_sub(&s.id, cx))
        .unwrap()
        .unwrap();
    assert!(!sub.contains("Settings") && !sub.is_empty(), "{sub}");
    click(visual, "pilot-overview-tab-Settings");
    assert_eq!(
        s.manager.read_with(visual, |m, _| m.settings),
        Some(SettingsSection::General)
    );
    assert!(bounds(visual, "right-panel-frame").is_none());
    // Escape leaves it too, and a tab sent to the panel leaves it.
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!s.manager.read_with(visual, |m, _| m.setup_open()));
    click(visual, "pilot-overview-tab-Settings");
    s.manager
        .update(visual, |m, cx| m.select_overview(OverviewTab::Docs, cx));
    visual.run_until_parked();
    assert!(!s.manager.read_with(visual, |m, _| m.setup_open()));
    assert!(bounds(visual, "right-panel-frame").is_some());
}
