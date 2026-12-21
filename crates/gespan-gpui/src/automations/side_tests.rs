//! The list in its own card (V3): drawn by the shell outside the page, it
//! still drives the page, and the page keeps Escape and focus.
use super::layout_tests::{Drawn, Page, click, page};
use super::*;
use crate::ui::side_card::{SideCard, SideList};
use gpui::{AnyView, TestAppContext, VisualTestContext};

fn save(page: &Page, name: &str) -> Automation {
    let mut draft = AutomationUpsert::new("/work/app".into(), "codex".into(), "gpt-5.5".into());
    draft.name = name.into();
    draft.prompt = format!("{name}: do the work");
    draft.triggers = Some(vec![AutomationTrigger::new("time", "daily")]);
    draft.sync_triggers(gespan_core::time::now_ms() as i64);
    page.service.lock().unwrap().upsert(draft).unwrap()
}

/// The shell's two cards, reduced: the side card, then the page.
struct Frame {
    side: AnyView,
    page: Entity<Automations>,
}
impl Render for Frame {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(self.side.clone())
            .child(self.page.clone())
    }
}

fn framed(page: &Page, cx: &mut TestAppContext) -> (Entity<Automations>, VisualTestContext) {
    let service = page.service.clone();
    let view =
        cx.new(|cx| Automations::new(service, "/work/app".into(), vec!["/work/app".into()], cx));
    cx.update(|cx| SideCard::attach(&view, cx));
    let side = view.read_with(cx, |view, _| view.side_card()).unwrap();
    let page = view.clone();
    let window = cx.add_window(move |_, _| Frame { side, page });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.refresh().unwrap();
    (view, visual)
}

#[gpui::test]
fn the_list_in_its_card_opens_automations_and_new_in_the_page(cx: &mut TestAppContext) {
    let page = page();
    let automation = save(&page, "Nightly triage");
    let (view, mut visual) = framed(&page, cx);
    // Drawn once, at the card's place before the page.
    let card = visual
        .drawn(&format!("automation-card-{}", automation.id))
        .expect("the card lists it");
    assert!(
        f32::from(card.right()) <= 340.,
        "{card:?} is not in the side card"
    );
    assert!(
        visual.drawn("runs-panel").is_some(),
        "the page shows All runs"
    );
    click(&mut visual, &format!("automation-card-{}", automation.id));
    assert_eq!(
        view.read_with(&visual, |view, _| view.selected.clone()),
        Some(automation.id.clone())
    );
    assert!(!view.read_with(&visual, |view, _| view.showing_runs()));
    click(&mut visual, "new-automation");
    assert!(
        visual.drawn("automation-scratch").is_some(),
        "New opens the gallery"
    );
}

#[gpui::test]
fn escape_after_a_press_in_the_card_goes_back_to_all_runs(cx: &mut TestAppContext) {
    let page = page();
    let automation = save(&page, "Nightly triage");
    let (view, mut visual) = framed(&page, cx);
    click(&mut visual, &format!("automation-card-{}", automation.id));
    let held = visual.update(|window, cx| view.read(cx).side_holds_focus(window, cx));
    assert!(held, "a press in the card focuses the page");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(view.read_with(&visual, |view, _| view.showing_runs()));
    // The filter sits in the card, outside the page, and still counts.
    visual.update(|window, cx| {
        let filter = view.read(cx).filter.focus_handle(cx);
        window.focus(&filter, cx);
    });
    let held = visual.update(|window, cx| view.read(cx).side_holds_focus(window, cx));
    assert!(held, "the filter outside the page holds the page's focus");
    // Escape typed in that filter still reaches the page, through the card.
    click(&mut visual, &format!("automation-card-{}", automation.id));
    visual.update(|window, cx| {
        let filter = view.read(cx).filter.focus_handle(cx);
        window.focus(&filter, cx);
    });
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(view.read_with(&visual, |view, _| view.showing_runs()));
}
