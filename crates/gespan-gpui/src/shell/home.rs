//! The shell's side of Home: opening it, the snapshot it draws from (Tasks,
//! the open agents, the Inbox and the projects) and where its
//! clicks go.
use super::agents_panel::AgentState;
use super::*;
use crate::conversation::approval_card::Card;
use crate::home::{self, Data, Home, OneClick, Page, Waiting, Working};
use crate::my_tasks::{Body, Source};

impl Shell {
    pub(crate) fn open_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_app_view(window, cx);
        if self.home.is_none() {
            let view = cx.new(Home::new);
            self.app_view_events.push(cx.subscribe_in(
                &view,
                window,
                |this, _, event: &home::Event, window, cx| this.route_home(event, window, cx),
            ));
            self.home = Some(view);
        }
        // The tiles count what these pages hold, so make sure they exist.
        self.ensure_my_tasks(cx);
        self.refresh_my_tasks(cx);
        if !cfg!(test) {
            self.ensure_background_inbox(window, cx);
        }
        self.show_app_view(app_views::AppView::Home, window, cx);
        self.refresh_home(cx);
        if let Some(home) = &self.home {
            home.update(cx, |home, cx| home.shown(cx));
        }
    }

    /// Hands Home what the shell knows now, and the automation service once
    /// it is open.
    pub(super) fn refresh_home(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.home.clone() else {
            return;
        };
        match self.automation_state.service.clone() {
            Some(service) => home.update(cx, |home, cx| home.set_service(service, cx)),
            None if !self.secondary => self.initialize_automations(cx),
            None => {}
        }
        let data = self.home_data(cx);
        home.update(cx, |home, cx| home.set_data(data, cx));
    }

    pub(super) fn home_data(&self, cx: &App) -> Data {
        let waiting = self
            .my_tasks
            .as_ref()
            .map(|view| {
                view.read(cx)
                    .tasks()
                    .iter()
                    .map(|task| Waiting {
                        key: task.key.clone(),
                        kind: task.kind,
                        headline: task.headline.clone(),
                        source_label: task.source_label.clone(),
                        project: task.project.clone(),
                        since_ms: task.since_ms,
                        source: task.source.clone(),
                        allow: match (&task.body, &task.source) {
                            (Body::Approval { approval, cwd }, Source::Session(id)) => {
                                let card = Card::new(approval, cwd.as_deref());
                                home::one_click(card.lone_command()).map(|command| OneClick {
                                    session: *id,
                                    request: approval.id.clone(),
                                    command,
                                })
                            }
                            _ => None,
                        },
                        pilot: match &task.source {
                            Source::Pilot { pilot, .. } => Some(pilot.clone()),
                            Source::Session(id) => crate::board::turns::pilot_of_session(*id, cx),
                            Source::FlowRun(_) | Source::DraftReview { .. } | Source::Log => None,
                        },
                    })
                    .collect()
            })
            .unwrap_or_default();
        let working = self
            .open_agents(cx)
            .into_iter()
            .filter(|agent| agent.state == AgentState::Running)
            .map(|agent| Working {
                id: agent.id,
                title: agent.title,
                origin: agent.origin,
                project: agent.cwd,
                started_at: agent.started_at,
                // Its own chat, a habit it runs, or a chat it launched.
                pilot: agent
                    .pilot
                    .or_else(|| crate::board::turns::pilot_of_session(agent.id, cx)),
            })
            .collect();
        let inbox = self
            .inbox
            .as_ref()
            .and_then(|inbox| inbox.read(cx).home_counts());
        Data {
            waiting,
            working,
            inbox,
            projects: self.home_projects(cx),
            pilots_on: self.workspace.preferences.pilots && self.pilots.is_some(),
        }
    }

    /// The open projects in the sidebar's order, with their look and the
    /// Pilot that works on each.
    fn home_projects(&self, cx: &App) -> Vec<home::Project> {
        let pilots = self.pilots.as_ref().map(|pilots| pilots.read(cx));
        self.workspace
            .projects
            .iter()
            .map(|path| home::Project {
                path: path.clone(),
                label: self.project_label(path),
                color: Some(self.appearance(path).color(path)),
                pilots: pilots.map_or_else(Vec::new, |pilots| {
                    pilots
                        .roster
                        .listed()
                        .filter(|pilot| pilot.works_on(path))
                        .map(|pilot| (pilot.id.clone(), pilot.label()))
                        .collect()
                }),
            })
            .collect()
    }

    fn route_home(&mut self, event: &home::Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            home::Event::Refresh => self.refresh_home(cx),
            home::Event::Task(event) => {
                self.route_my_task(event, window, cx);
                self.refresh_home(cx);
            }
            home::Event::OpenTask(key) => {
                self.open_my_tasks(window, cx);
                if let Some(view) = &self.my_tasks {
                    view.update(cx, |view, cx| view.select(key, cx));
                }
            }
            home::Event::Open(page) => self.open_home_page(*page, window, cx),
            home::Event::SetUpPilot(project) => {
                // The Pilots page's own create: it opens the new Pilot on
                // its Setup, which leaves Home.
                if let Some(pilots) = self.pilots.clone() {
                    pilots.update(cx, |pilots, cx| {
                        pilots.create(vec![project.clone()], window, cx)
                    });
                }
            }
            home::Event::OpenAgent(id) => {
                if let Some(agent) = self.open_agents(cx).into_iter().find(|a| a.id == *id) {
                    self.open_agent(&agent, window, cx);
                }
            }
        }
    }

    pub(super) fn open_home_page(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match page {
            Page::MyTasks => self.open_my_tasks(window, cx),
            Page::Runs => self.show_runs(window, cx),
            Page::Inbox => self.open_inbox(window, cx),
            Page::Agents => {
                self.agents_open = true;
                self.repaint_sidebar(cx);
            }
        }
    }
}
