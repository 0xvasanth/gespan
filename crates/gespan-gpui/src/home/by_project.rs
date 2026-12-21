//! Home's "Working now, by project" (V3, variant B): one list grouped by
//! project. Each project heads its live chats with where it runs and what
//! its Pilot is doing; projects with nothing going on follow, quieter.
use super::*;

/// Projects the list shows before it says how many more there are. A
/// project with something going on always shows.
pub(super) const PROJECT_ROWS: usize = 4;

/// One project's group: its live chats and its Pilot's share of the work.
#[derive(Debug, PartialEq)]
pub(crate) struct Group<'a> {
    pub project: Project,
    pub working: Vec<&'a Working>,
    /// Tasks from this project's Pilot that wait on you.
    pub pilot_waiting: usize,
    /// This project's chats its Pilot started that are working.
    pub pilot_working: usize,
}

impl Group<'_> {
    pub(super) fn busy(&self) -> bool {
        !self.working.is_empty() || self.pilot_waiting > 0
    }
}

/// Whether `path` is the project folder or inside it, compared the way
/// Pilots and the Agents panel compare paths.
pub(crate) fn in_project(path: &str, project: &str) -> bool {
    gespan_core::files::is_equal_or_inside(path, project)
}

/// The most specific of `candidates` (indexes into `projects`) holding `path`.
fn closest(projects: &[Project], candidates: &[usize], path: &str) -> Option<usize> {
    candidates
        .iter()
        .copied()
        .filter(|&ix| in_project(path, &projects[ix].path))
        .max_by_key(|&ix| projects[ix].path.len())
}

/// The listed project a folder belongs to: the most specific one holding it.
pub(super) fn holder(projects: &[Project], path: &str) -> Option<usize> {
    let all: Vec<usize> = (0..projects.len()).collect();
    closest(projects, &all, path)
}

/// The projects a Pilot works on, by index.
pub(super) fn pilot_projects(projects: &[Project], pilot: &str) -> Vec<usize> {
    (0..projects.len())
        .filter(|&ix| projects[ix].pilots.iter().any(|(id, _)| id == pilot))
        .collect()
}

/// Where a Pilot's work at `path` belongs: the closest of its projects
/// holding the folder; else, for a Pilot chat in the home folder, every
/// project it works on.
fn pilot_places(projects: &[Project], pilot: &str, path: &str) -> Vec<usize> {
    let own = pilot_projects(projects, pilot);
    match closest(projects, &own, path) {
        Some(ix) => vec![ix],
        None => own,
    }
}

/// The groups to draw, busy projects first in the shell's order, then idle
/// ones while there is room; and how many projects there are in all.
///
/// Each agent is listed once. A Pilot's chat goes under its Pilot's
/// project (its own chat runs in the home folder, which may itself be a
/// listed project); any other chat under the most specific project holding
/// its folder, else in a group of its own for that folder.
pub(crate) fn groups<'a>(data: &'a Data) -> (Vec<Group<'a>>, usize) {
    let mut projects = data.projects.clone();
    let mut placed: Vec<Vec<&'a Working>> = vec![Vec::new(); projects.len()];
    let mut pilot_working = vec![0; projects.len()];
    for agent in &data.working {
        let by_pilot = agent.pilot.as_deref().and_then(|pilot| {
            pilot_places(&projects, pilot, &agent.project)
                .first()
                .copied()
        });
        // Only a Pilot's own projects are returned: this is its work.
        if let Some(ix) = by_pilot {
            pilot_working[ix] += 1;
        }
        let at = by_pilot
            .or_else(|| holder(&projects, &agent.project))
            .unwrap_or_else(|| {
                projects.push(Project::bare(&agent.project));
                placed.push(Vec::new());
                pilot_working.push(0);
                projects.len() - 1
            });
        placed[at].push(agent);
    }
    let mut pilot_waiting = vec![0; projects.len()];
    for task in &data.waiting {
        if let Some(pilot) = &task.pilot {
            for ix in pilot_places(&projects, pilot, &task.project) {
                pilot_waiting[ix] += 1;
            }
        }
    }
    let total = projects.len();
    let mut all: Vec<Group<'a>> = projects
        .into_iter()
        .zip(placed)
        .zip(pilot_working.into_iter().zip(pilot_waiting))
        .map(
            |((project, working), (pilot_working, pilot_waiting))| Group {
                project,
                working,
                pilot_waiting,
                pilot_working,
            },
        )
        .collect();
    // Stable: busy first, each half in the shell's order.
    all.sort_by_key(|group| !group.busy());
    let busy = all.iter().filter(|g| g.busy()).count();
    all.truncate(busy.max(PROJECT_ROWS).min(total));
    (all, total)
}

/// "in 2 projects": how many projects have agents working, counted as the
/// projects list groups them.
pub(crate) fn projects_line(data: &Data) -> String {
    let (groups, _) = groups(data);
    match groups.iter().filter(|g| !g.working.is_empty()).count() {
        0 => "No agents running".into(),
        n => format!("in {}", plural(n, "project", "projects")),
    }
}

/// How Needs you names a task's project: the listed project holding it
/// (with its own name, if renamed), else its folder's name.
pub(crate) fn project_label(data: &Data, path: &str) -> String {
    holder(&data.projects, path).map_or_else(
        || crate::my_tasks::project_display(path),
        |ix| data.projects[ix].label.clone(),
    )
}

/// "gespan Pilot · 1 waiting · 2 working", "gespan Pilot · idle" or
/// "No Pilot"; two Pilots on a project are named together.
pub(crate) fn pilot_line(group: &Group) -> String {
    if group.project.pilots.is_empty() {
        return "No Pilot".into();
    }
    let names: Vec<&str> = group
        .project
        .pilots
        .iter()
        .map(|(_, name)| name.as_str())
        .collect();
    let mut parts = vec![names.join(", ")];
    if group.pilot_waiting > 0 {
        parts.push(format!("{} waiting", group.pilot_waiting));
    }
    if group.pilot_working > 0 {
        parts.push(format!("{} working", group.pilot_working));
    }
    if parts.len() == 1 {
        parts.push("idle".into());
    }
    parts.join(" · ")
}

impl Home {
    pub(super) fn by_project_panel(&self, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let (groups, total) = groups(&self.data);
        let since = day_start(now, self.range.days() - 1);
        let runs: HashMap<&str, RunCounts> = self
            .data
            .projects
            .iter()
            .map(|project| project.path.as_str())
            .zip(project_runs(
                &self.data.projects,
                &self.runs,
                &self.automations,
                since,
            ))
            .collect();
        let agents = self.data.working.len();
        let busy = groups.iter().filter(|g| !g.working.is_empty()).count();
        glass::card()
            .debug_selector(|| "home-working".into())
            .overflow_hidden()
            .child(
                panel_head("Working now, by project")
                    .when(agents > 0, |d| {
                        d.child(note(format!(
                            "{} · {}",
                            plural(agents, "agent", "agents"),
                            plural(busy, "project", "projects")
                        )))
                    })
                    .when(groups.len() < total, |d| {
                        d.child(
                            note(format!("{} of {total} projects", groups.len()))
                                .debug_selector(|| "home-projects-shown".into())
                                .ml_auto(),
                        )
                    }),
            )
            .when(groups.is_empty(), |d| {
                d.child(empty_box("home-working-empty").child(glass::empty_state(
                    "bot",
                    "No agents are working",
                    "Agents show here, by project, while they run a turn.",
                )))
            })
            .children(groups.iter().map(|group| {
                let runs = runs.get(group.project.path.as_str()).copied();
                self.group(group, runs, now, cx)
            }))
            .into_any_element()
    }

    /// A project's head row and its live chats. `runs` is `None` for a
    /// folder no listed project holds.
    pub(super) fn group(
        &self,
        group: &Group,
        runs: Option<RunCounts>,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let project = &group.project;
        let label = &project.label;
        let prs = self.data.inbox.as_ref().and_then(|inbox| {
            let key = gespan_core::files::path_key(&project.path);
            inbox.projects.get(&key).copied()
        });
        let figures = [
            pr_figure(prs).map(|f| figure(f, format!("home-project-prs-{label}"))),
            runs.and_then(run_figure)
                .map(|f| figure(f, format!("home-project-runs-{label}"))),
        ];
        let color: Hsla = project
            .color
            .map_or_else(|| content(0.5), |c| gpui::rgb(c).into());
        let idle = !group.busy();
        let selector = format!("home-project-{}", project.label);
        div()
            .debug_selector(move || selector.clone())
            .border_t_1()
            .border_color(glass::hairline())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .px(px(16.))
                    .py(px(10.))
                    .when(idle, |d| d.opacity(0.75))
                    .when(!idle, |d| d.bg(color.opacity(0.06)))
                    .child(div().w(px(3.)).h(px(16.)).rounded_full().bg(color))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(project.label.clone()),
                    )
                    .child(crate::pickers::machine_chip(
                        &crate::pickers::project_place(&project.path),
                        format!("home-project-machine-{}", project.label),
                    ))
                    .child(self.pilot_cell(group, cx))
                    .child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .flex()
                            .gap(px(14.))
                            .children(figures.into_iter().flatten()),
                    ),
            )
            .children(
                group
                    .working
                    .iter()
                    .map(|agent| self.live_chat(agent, now, cx)),
            )
            .into_any_element()
    }

    /// The Pilot line; a listed project without a Pilot offers to set one
    /// up while Pilots are on.
    fn pilot_cell(&self, group: &Group, cx: &mut Context<Self>) -> gpui::Div {
        let listed = self
            .data
            .projects
            .iter()
            .any(|p| p.path == group.project.path);
        let line = note(pilot_line(group)).min_w_0().truncate();
        let cell = div().min_w_0().flex().items_center().gap(px(5.)).ml(px(6.));
        if !(listed && self.data.pilots_on && group.project.pilots.is_empty()) {
            return cell.child(line);
        }
        let path = group.project.path.clone();
        let id = format!("home-pilot-setup-{}", group.project.label);
        cell.child(line).child(note("·")).child(
            note("Set one up")
                .id(SharedString::from(id.clone()))
                .debug_selector(move || id.clone())
                .role(Role::Link)
                .aria_label("Set up a Pilot")
                .flex_none()
                .cursor_pointer()
                .text_color(content(0.8))
                .hover(|s| s.text_color(content(1.)))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::SetUpPilot(path.clone())))),
        )
    }

    pub(super) fn live_chat(
        &self,
        agent: &Working,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = agent.id;
        let started = agent
            .started_at
            .map(|at| crate::shell::running_elapsed((now as u64).saturating_sub(at)));
        row()
            .id(SharedString::from(format!("home-agent-{id}")))
            .debug_selector(move || format!("home-agent-{id}"))
            .role(Role::Button)
            .aria_label(agent.title.clone())
            .cursor_pointer()
            .pl(px(44.))
            .py(px(8.))
            .hover(|s| s.bg(glass::hover_fill()))
            .child(
                div()
                    .size(px(8.))
                    .flex_none()
                    .rounded_full()
                    .bg(Tone::Running.ink()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(content(1.))
                            .child(agent.title.clone()),
                    )
                    .child(note(agent.origin.clone()).truncate()),
            )
            .child(
                glass::status(started.unwrap_or_else(|| "running".into()), Tone::Running)
                    .h(px(20.)),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::OpenAgent(id))))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(path: &str, pilot: Option<&str>) -> Project {
        Project {
            pilots: pilot
                .map(|id| (id.to_owned(), format!("{id} Pilot")))
                .into_iter()
                .collect(),
            ..Project::bare(path)
        }
    }

    fn agent(id: i64, project: &str, pilot: Option<&str>) -> Working {
        Working {
            id,
            title: format!("Agent {id}"),
            origin: "Claude Code".into(),
            project: project.into(),
            started_at: None,
            pilot: pilot.map(Into::into),
        }
    }

    fn asks(key: &str, project: &str, pilot: &str) -> Waiting {
        Waiting {
            key: key.into(),
            kind: Kind::PilotChoice,
            headline: "Which release branch?".into(),
            source_label: format!("{pilot} Pilot"),
            project: project.into(),
            since_ms: 0,
            source: Source::Pilot {
                pilot: pilot.into(),
                session: 1,
            },
            allow: None,
            pilot: Some(pilot.into()),
        }
    }

    #[test]
    fn a_path_is_in_its_project_and_not_in_a_sibling_with_the_same_prefix() {
        assert!(in_project("/w/gespan", "/w/gespan"));
        assert!(in_project("/w/gespan/.worktrees/glass", "/w/gespan/"));
        assert!(!in_project("/w/gespan-lane-a", "/w/gespan"));
        assert!(!in_project("/w", "/w/gespan"));
    }

    #[test]
    fn busy_projects_lead_in_sidebar_order_and_carry_their_pilot_counts() {
        let data = Data {
            projects: vec![
                project("/w/website", None),
                project("/w/gespan", Some("gp")),
                project("/w/engines", Some("en")),
                project("/w/ae", Some("ae")),
            ],
            working: vec![
                // A chat gespan's Pilot launched, in the project.
                agent(1, "/w/gespan", Some("gp")),
                agent(2, "/w/gespan/.worktrees/home", None),
                // ae Pilot's own chat runs in the home folder.
                agent(3, "/home/me", Some("ae")),
            ],
            // gespan Pilot asks from the home folder; it counts for gespan.
            waiting: vec![asks("q", "/home/me", "gp")],
            ..Data::default()
        };
        let (groups, total) = groups(&data);
        assert_eq!(total, 4, "no group for the home folder");
        let order: Vec<&str> = groups.iter().map(|g| g.project.label.as_str()).collect();
        assert_eq!(order, ["gespan", "ae", "website", "engines"]);
        let gespan = &groups[0];
        assert_eq!(
            gespan.working.len(),
            2,
            "a worktree's chat counts for its project"
        );
        assert_eq!((gespan.pilot_waiting, gespan.pilot_working), (1, 1));
        assert_eq!(pilot_line(gespan), "gp Pilot · 1 waiting · 1 working");
        assert_eq!(pilot_line(&groups[1]), "ae Pilot · 1 working");
        assert_eq!(pilot_line(&groups[2]), "No Pilot");
        assert_eq!(pilot_line(&groups[3]), "en Pilot · idle");
        assert_eq!(projects_line(&data), "in 2 projects");
    }

    #[test]
    fn a_chat_in_nested_projects_is_listed_once_under_the_closest() {
        let data = Data {
            projects: vec![project("/w", None), project("/w/gespan", None)],
            working: vec![agent(1, "/w/gespan/src", None), agent(2, "/w/notes", None)],
            ..Data::default()
        };
        let (groups, _) = groups(&data);
        let ids = |label: &str| -> Vec<i64> {
            let group = groups.iter().find(|g| g.project.label == label).unwrap();
            group.working.iter().map(|w| w.id).collect()
        };
        assert_eq!(ids("gespan"), [1]);
        assert_eq!(ids("w"), [2]);
        assert_eq!(projects_line(&data), "in 2 projects");
        // Needs you names a task by the closest project, renamed or not.
        let mut renamed = data.clone();
        renamed.projects[1].label = "Gespan app".into();
        assert_eq!(project_label(&renamed, "/w/gespan/src"), "Gespan app");
        assert_eq!(project_label(&renamed, "/tmp/scratch"), "scratch");
    }

    #[test]
    fn a_pilot_blocked_on_an_approval_is_not_idle_even_with_the_home_folder_open() {
        let mut approval = asks("a", "/home/me", "gp");
        approval.kind = Kind::Approval;
        approval.source = Source::Session(7);
        let data = Data {
            // The home folder is itself an open project, above gespan.
            projects: vec![
                project("/home/me", None),
                Project {
                    pilots: vec![
                        ("gp".into(), "gp Pilot".into()),
                        ("rel".into(), "rel Pilot".into()),
                    ],
                    ..Project::bare("/home/me/gespan")
                },
            ],
            working: vec![agent(3, "/home/me", Some("rel"))],
            waiting: vec![approval],
            ..Data::default()
        };
        let (groups, _) = groups(&data);
        let gespan = groups.iter().find(|g| g.project.label == "gespan").unwrap();
        assert_eq!(
            gespan.working.len(),
            1,
            "the Pilot's chat sits under its project"
        );
        assert_eq!(
            pilot_line(gespan),
            "gp Pilot, rel Pilot · 1 waiting · 1 working"
        );
        let home = groups.iter().find(|g| g.project.label == "me").unwrap();
        assert!(!home.busy());
    }

    #[test]
    fn a_preference_decision_reads_as_your_preferences() {
        assert_eq!(
            project_label(&Data::default(), "global"),
            "Your preferences"
        );
    }

    #[test]
    fn idle_projects_fill_up_to_the_cap_but_busy_ones_always_show() {
        let paths: Vec<String> = (0..6).map(|i| format!("/w/p{i}")).collect();
        let mut data = Data {
            projects: paths.iter().map(|p| project(p, None)).collect(),
            ..Data::default()
        };
        let (groups_idle, total) = groups(&data);
        assert_eq!((groups_idle.len(), total), (PROJECT_ROWS, 6));
        data.working = paths
            .iter()
            .enumerate()
            .map(|(i, p)| agent(i as i64, p, None))
            .collect();
        assert_eq!(groups(&data).0.len(), 6, "every busy project shows");
        // An agent outside every project gets a group of its own.
        data.working.push(agent(9, "/tmp/scratch", None));
        let (all, total) = groups(&data);
        assert_eq!(total, 7);
        assert_eq!(all.last().unwrap().project.label, "scratch");
    }
}
