//! The figures at the end of a Home project row: its open pull requests,
//! from the Pull requests page, and its automation runs in the range, from
//! the run records ("4 PRs · 1 failing", "runs 4/5 · 1 failed").
use super::by_project::{holder, pilot_projects};
use super::*;
use gespan_core::automations::Automation;

/// Whom an automation's runs count for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RunOwner {
    /// A session automation: the project holding the folder it runs in.
    Folder(String),
    /// A Pilot action, which queues on the Pilot's chat: every project
    /// that Pilot works on.
    Pilot(String),
}

impl RunOwner {
    pub(crate) fn of(automation: &Automation) -> Self {
        match automation.action.pilot_id() {
            Some(pilot) => Self::Pilot(pilot.to_owned()),
            None => Self::Folder(automation.cwd.clone()),
        }
    }
}

/// What Home knows of an automation, by its id: the name the timeline
/// gives its runs and whom the project rows count them for. The next fact
/// Home shows per automation is one more field here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AutomationFacts {
    pub name: String,
    pub owner: RunOwner,
}

impl AutomationFacts {
    pub(crate) fn of(automation: Automation) -> Self {
        Self {
            owner: RunOwner::of(&automation),
            name: automation.name,
        }
    }
}

/// The runs started since `since`, counted for each of `projects` (by
/// index) through their automation's owner. A run whose automation is
/// gone, or runs outside every project, counts for none.
pub(crate) fn project_runs(
    projects: &[Project],
    runs: &[AutomationRun],
    automations: &HashMap<String, AutomationFacts>,
    since: i64,
) -> Vec<RunCounts> {
    let mut counts = vec![RunCounts::default(); projects.len()];
    for run in runs.iter().filter(|run| run.created_at >= since) {
        let places = match automations.get(&run.automation_id).map(|a| &a.owner) {
            Some(RunOwner::Folder(cwd)) => holder(projects, cwd).into_iter().collect(),
            Some(RunOwner::Pilot(pilot)) => pilot_projects(projects, pilot),
            None => Vec::new(),
        };
        for ix in places {
            counts[ix].add(run);
        }
    }
    counts
}

/// One figure: its quiet text and, when something is wrong, the part
/// drawn in the failing red.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Figure {
    pub text: String,
    pub alert: Option<String>,
}

/// "4 PRs", with "1 failing" when some fail their checks. `None` when the
/// Pull requests page does not follow the project, so a project is never
/// said to have no pull requests when nobody looked.
pub(crate) fn pr_figure(prs: Option<PrTally>) -> Option<Figure> {
    let prs = prs?;
    Some(Figure {
        text: plural(prs.open, "PR", "PRs"),
        alert: (prs.failing > 0).then(|| format!("{} failing", prs.failing)),
    })
}

/// "runs 5/5": the runs that passed of those started in the range, with
/// "1 failed" when some failed. `None` when none ran.
pub(crate) fn run_figure(runs: RunCounts) -> Option<Figure> {
    (runs.total > 0).then(|| Figure {
        text: format!("runs {}/{}", runs.succeeded, runs.total),
        alert: (runs.failed > 0).then(|| format!("{} failed", runs.failed)),
    })
}

/// A figure as the row draws it: quiet text, then " · " and the alert in
/// the failing red.
pub(super) fn figure(figure: Figure, id: String) -> gpui::Div {
    let text = match &figure.alert {
        Some(alert) => format!("{} · {alert}", figure.text),
        None => figure.text.clone(),
    };
    let lead = figure.text.len();
    let styled = gpui::StyledText::new(text.clone()).with_highlights(
        figure
            .alert
            .map(|_| {
                (
                    lead..text.len(),
                    gpui::HighlightStyle {
                        color: Some(Tone::Bad.ink()),
                        font_weight: Some(FontWeight::MEDIUM),
                        ..Default::default()
                    },
                )
            })
            .into_iter()
            .collect::<Vec<_>>(),
    );
    div()
        .debug_selector(move || id.clone())
        .flex_none()
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(content(0.55))
        .child(styled)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(automation: &str, status: &str, created_at: i64) -> AutomationRun {
        AutomationRun {
            id: format!("{automation}-{created_at}"),
            automation_id: automation.into(),
            trigger: "manual".into(),
            scheduled_for: created_at,
            created_at,
            started_at: Some(created_at),
            completed_at: None,
            status: status.into(),
            session_id: None,
            error: None,
            event_key: None,
            event_kind: None,
            event: None,
            event_title: None,
            prompt: None,
            pilot_message_id: None,
        }
    }

    fn project(path: &str, pilot: Option<&str>) -> Project {
        Project {
            pilots: pilot
                .map(|id| (id.to_owned(), format!("{id} Pilot")))
                .into_iter()
                .collect(),
            ..Project::bare(path)
        }
    }

    fn facts(owner: RunOwner) -> AutomationFacts {
        AutomationFacts {
            name: "An automation".into(),
            owner,
        }
    }

    #[test]
    fn runs_count_for_the_closest_project_or_every_project_of_their_pilot() {
        let projects = [
            project("/w", None),
            project("/w/gespan", Some("gp")),
            project("/w/ae", Some("gp")),
        ];
        let automations = HashMap::from([
            (
                "nightly".into(),
                facts(RunOwner::Folder("/w/gespan/.worktrees/x".into())),
            ),
            ("notes".into(), facts(RunOwner::Folder("/w/notes".into()))),
            ("triage".into(), facts(RunOwner::Pilot("gp".into()))),
            ("stray".into(), facts(RunOwner::Folder("/tmp".into()))),
        ]);
        let runs = [
            run("nightly", "succeeded", 10),
            run("nightly", "failed", 11),
            run("nightly", "running", 12),
            run("notes", "succeeded", 13),
            run("triage", "succeeded", 14),
            run("stray", "failed", 15),
            run("deleted", "failed", 16),
            // Before the range.
            run("nightly", "failed", 1),
        ];
        let counts = project_runs(&projects, &runs, &automations, 10);
        let line = |c: RunCounts| (c.total, c.succeeded, c.failed);
        assert_eq!(line(counts[0]), (1, 1, 0), "only the folder no other holds");
        assert_eq!(
            line(counts[1]),
            (4, 2, 1),
            "its worktree's runs and its Pilot's"
        );
        assert_eq!(line(counts[2]), (1, 1, 0), "the Pilot works on both");
    }

    #[test]
    fn figures_read_like_the_mock_and_stay_away_when_there_is_nothing_to_say() {
        let prs = |open, failing| pr_figure(Some(PrTally { open, failing }));
        assert_eq!(
            prs(4, 1),
            Some(Figure {
                text: "4 PRs".into(),
                alert: Some("1 failing".into())
            })
        );
        assert_eq!(prs(1, 0).unwrap().text, "1 PR");
        assert_eq!(prs(0, 0).unwrap().text, "0 PRs", "followed, nothing open");
        assert_eq!(pr_figure(None), None, "not followed");
        let runs = |total, succeeded, failed| {
            run_figure(RunCounts {
                total,
                succeeded,
                failed,
            })
        };
        assert_eq!(
            runs(5, 5, 0),
            Some(Figure {
                text: "runs 5/5".into(),
                alert: None
            })
        );
        assert_eq!(runs(5, 4, 1).unwrap().alert.as_deref(), Some("1 failed"));
        assert_eq!(runs(2, 1, 0).unwrap().text, "runs 1/2", "one still running");
        assert_eq!(runs(0, 0, 0), None);
    }
}
