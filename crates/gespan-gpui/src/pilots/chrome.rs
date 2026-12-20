//! What the shell's chrome reads from the Pilots: the page head's words
//! after a Pilot's name, and the panel state the cached head and tabs are
//! redrawn on.
use super::panels::{OverviewTab, project_machine};
use super::*;

#[derive(Clone, PartialEq)]
pub(crate) struct OverviewChrome {
    active: Option<String>,
    tab: OverviewTab,
    routed: bool,
    /// Setup is open: it takes the full width, so the panel steps aside.
    setup: bool,
    /// The page head's words after the name: they change with the model.
    head: Option<SharedString>,
    counts: (usize, usize, usize),
}

/// What the page head says after a Pilot's name: "/ Settings" while its
/// Settings is open, otherwise where it runs and with which model.
pub(super) fn head_sub(setup: bool, machine: &str, model: Option<&str>) -> String {
    match (setup, model) {
        (true, _) => "/ Settings".into(),
        (false, Some(model)) if !model.is_empty() => format!("{machine} · {model}"),
        (false, _) => machine.into(),
    }
}

impl Pilots {
    pub(crate) fn overview_chrome(&self, cx: &App) -> OverviewChrome {
        let counts = self.current().map_or((0, 0, 0), |pilot| {
            (
                pilot.launches.len(),
                pilot.documents.len(),
                self.habits.len(),
            )
        });
        OverviewChrome {
            head: self
                .active
                .as_ref()
                .and_then(|id| self.page_head_sub(id, cx)),
            active: self.active.clone(),
            tab: self.overview_tab,
            routed: self.route.is_some(),
            setup: self.settings.is_some(),
            counts,
        }
    }
    /// The page head's words after Pilot `id`'s name.
    pub(crate) fn page_head_sub(&self, id: &str, cx: &App) -> Option<SharedString> {
        let pilot = self.roster.get(id)?;
        let machine = pilot
            .projects
            .first()
            .map_or_else(|| project_machine(""), |p| project_machine(p));
        let model = self
            .open_chat(id)
            .map(|chat| chat.read(cx).pilot_model_label().to_string());
        let setup = self.settings.is_some() && self.active.as_deref() == Some(id);
        Some(head_sub(setup, &machine, model.as_deref()).into())
    }
}
