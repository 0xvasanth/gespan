use super::*;
use gpui::{Div, ElementId, Stateful};
use serde_json::{Value, json};
pub(crate) struct CardAction(pub Value);
impl EventEmitter<CardAction> for crate::transcript::TranscriptView {}
/// The chat's one-line cards: a 12px-round outline that brightens on hover.
fn line_card(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .flex()
        .max_w(px(384.))
        .min_w_0()
        .items_center()
        .gap_2p5()
        .rounded_xl()
        .border_1()
        .border_color(content(0.1))
        .line_height(px(20.))
        .hover(|s| s.border_color(content(0.2)).bg(content(0.05)))
}
/// ArtifactCard: the document's icon and title, opening it in the reader.
fn artifact(value: &Value, cx: &mut Context<crate::transcript::TranscriptView>) -> AnyElement {
    let html = value["kind"] == "html";
    let label = if html { "visual" } else { "document" };
    let title = value["title"].as_str().unwrap_or("Document").to_string();
    let card = value.clone();
    div()
        .flex()
        .child(
            line_card(SharedString::from(format!(
                "pilot-artifact-{}",
                value["id"].as_str().unwrap_or_default()
            )))
            .aria_label(format!("Open {label} {title}"))
            .debug_selector(|| "pilot-artifact-card".into())
            .min_h(px(38.))
            .py_2()
            .pl_3()
            .pr(px(14.))
            .child(icon(if html { "chart-square" } else { "file" }, 16.).text_color(content(0.55)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(content(1.))
                    .child(title),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(CardAction(card.clone())))),
        )
        .into_any_element()
}
/// LaunchedSessionCard: its status, title and the provider and project it
/// runs in. Without a known state it shows the plain chat mark.
pub(crate) fn launch(
    id: i64,
    view: Option<&crate::transcript::LaunchView>,
    cx: &mut Context<crate::transcript::TranscriptView>,
) -> AnyElement {
    let title = view.map_or("Agent session".to_string(), |v| v.title.clone());
    // PilotChat's step chip: a 30px glass line with the step's state, its
    // title and the project it ran in.
    let (label, glyph, color) = match view.map(|v| v.state) {
        Some("working") => ("Working", "loader-03", content(0.55)),
        Some("input") => ("Needs input", "clock", rgb(0xfbbf24).into()),
        Some("draft") => ("Draft", "circle-dashed-hi", content(0.45)),
        Some("failed") => ("Failed", "step-failed", rgb(0xfda4af).into()),
        Some("stopped") => ("Stopped", "circle-x", content(0.45)),
        Some("unavailable") => ("Unavailable", "chatting", content(0.45)),
        Some(_) => ("Done", "step-done", rgb(0x6ee7b7).into()),
        None => ("", "chatting", content(0.45)),
    };
    // A working session's loader turns on the shared clock, at 15fps since
    // each step repaints the transcript it sits in.
    let mark = if glyph == "loader-03" {
        crate::pulse::looping(
            gpui::SharedString::from(format!("launch-loader-{id}")),
            std::time::Duration::from_secs(1),
            crate::pulse::Rate::Half,
            move |turn| {
                icon(glyph, 12.)
                    .text_color(color)
                    .with_transformation(gpui::Transformation::rotate(gpui::percentage(turn)))
            },
        )
        .into_any_element()
    } else {
        icon(glyph, 12.).text_color(color).into_any_element()
    };
    let project = view
        .map(|v| {
            std::path::Path::new(&v.cwd)
                .file_name()
                .map_or(v.cwd.clone(), |n| n.to_string_lossy().to_string())
        })
        .unwrap_or_default();
    let harness = view.map(|v| v.harness.clone()).unwrap_or_default();
    div()
        .flex()
        .child(
            div()
                .id(("pilot-launched-session", id as usize))
                .role(Role::Button)
                .aria_label(if label.is_empty() {
                    format!("Open session {title}")
                } else {
                    format!("Open session {title}, {}", label.to_lowercase())
                })
                .debug_selector(move || format!("pilot-launch-card-{id}"))
                .flex()
                .max_w(px(384.))
                .min_w_0()
                .h(px(30.))
                .px(px(10.))
                .items_center()
                .gap_2()
                .rounded(px(9.))
                .border_1()
                .border_color(content(0.09))
                .bg(content(0.03))
                .hover(|s| s.border_color(content(0.16)).bg(content(0.06)))
                .child(mark)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(rgb(0xebebeb))
                        .child(title),
                )
                .when(view.is_some(), |d| {
                    // The board's `.mini` tag.
                    d.child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .max_w(px(160.))
                            .min_w_0()
                            .h(px(20.))
                            .items_center()
                            .gap(px(5.))
                            .rounded_full()
                            .border_1()
                            .border_color(content(0.09))
                            .bg(content(0.05))
                            .px(px(7.))
                            .text_size(px(11.))
                            .text_color(rgb(0xa3a3a3))
                            .child(provider_icon(&harness, 12.))
                            .child(div().min_w_0().truncate().child(project)),
                    )
                })
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(CardAction(json!({"type":"session","sessionId":id})))
                })),
        )
        .into_any_element()
}
/// `pilot.ask`'s decision card: what the Pilot needs decided and why. Its
/// one-tap answers wait above the composer until one is given.
fn decision(value: &Value) -> AnyElement {
    let answered = value["answered"] == true;
    let id = value["id"].as_str().unwrap_or_default().to_owned();
    div()
        .id(gpui::ElementId::Name(format!("pilot-ask-{id}").into()))
        .debug_selector(move || {
            if answered {
                "pilot-ask-answered".into()
            } else {
                "pilot-ask-open".into()
            }
        })
        .rounded_lg()
        .border_1()
        .border_color(if answered {
            content(0.12)
        } else {
            gpui::Hsla::from(rgb(crate::conversation::WATCH_WAITING)).opacity(0.45)
        })
        .bg(content(0.035))
        .p_3()
        .max_w(px(520.))
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(if answered {
                    content(0.45)
                } else {
                    rgb(crate::conversation::WATCH_WAITING).into()
                })
                .child(icon("message-square", 13.))
                .child(if answered { "Answered" } else { "Needs you" }),
        )
        .child(
            div()
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(content(0.9))
                .child(value["question"].as_str().unwrap_or_default().to_owned()),
        )
        .children(value["detail"].as_str().map(|detail| {
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(content(0.6))
                .whitespace_normal()
                .child(detail.to_owned())
        }))
        .when(!answered, |d| {
            d.child(
                div()
                    .text_size(px(11.))
                    .text_color(content(0.4))
                    .child("Pick an answer below, or reply in your own words."),
            )
        })
        .into_any_element()
}
pub(crate) fn render(
    value: &Value,
    cx: &mut Context<crate::transcript::TranscriptView>,
) -> AnyElement {
    let kind = value["type"].as_str().unwrap_or_default();
    match kind {
        "document" => return artifact(value, cx),
        "ask" => return decision(value),
        "session" => {
            let id = value["sessionId"].as_i64().unwrap_or_default();
            let view = value["state"]
                .as_str()
                .map(|state| crate::transcript::LaunchView {
                    title: value["title"].as_str().unwrap_or("Agent session").into(),
                    state: match state {
                        "working" => "working",
                        "input" => "input",
                        "draft" => "draft",
                        "failed" => "failed",
                        "stopped" => "stopped",
                        _ => "done",
                    },
                    harness: value["harness"].as_str().unwrap_or_default().into(),
                    cwd: value["cwd"].as_str().unwrap_or_default().into(),
                });
            return launch(id, view.as_ref(), cx);
        }
        _ => {}
    }
    let title = value["title"]
        .as_str()
        .or_else(|| value["name"].as_str())
        .unwrap_or(match kind {
            "pr" => "Pull request",
            "session" => "Session",
            "habit" => "Suggested habit",
            _ => "",
        })
        .to_string();
    let card = value.clone();
    let glyph = match kind {
        "pr" => "git-pull-request",
        "session" => "message-square",
        "habit" => "clock",
        _ => "file",
    };
    div()
        .rounded_lg()
        .border_1()
        .border_color(content(0.12))
        .bg(content(0.035))
        .p_3()
        .max_w(px(480.))
        .flex()
        .flex_col()
        .gap_2()
        .when(kind != "choices", |d| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(13.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(icon(glyph, 16.))
                    .child(title),
            )
        })
        .when_some(
            value["note"].as_str().or_else(|| value["summary"].as_str()),
            |d, n| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(content(0.55))
                        .child(n.to_string()),
                )
            },
        )
        .when(kind == "session", |d| {
            d.child(
                div()
                    .text_size(px(12.))
                    .text_color(content(0.5))
                    .child(value["state"].as_str().unwrap_or("Saved").to_string()),
            )
        })
        .when(kind == "pr", |d| {
            d.child(
                div()
                    .text_size(px(12.))
                    .text_color(content(0.5))
                    .child(format!(
                        "{} #{} · {}",
                        value["repo"].as_str().unwrap_or_default(),
                        value["number"],
                        value["state"].as_str().unwrap_or("GitHub")
                    )),
            )
        })
        .when(kind == "habit", |d| {
            d.child(
                div().text_size(px(12.)).text_color(content(0.5)).child(
                    serde_json::from_value::<habits::Schedule>(value["schedule"].clone())
                        .map(|s| s.label())
                        .unwrap_or_default(),
                ),
            )
        })
        .when(kind == "choices", |d| {
            d.children(
                value["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter_map(|(ix, v)| {
                        v.as_str().map(|label| {
                            let label = label.to_string();
                            let answer = label.clone();
                            panels::button(("pilot-choice", ix), label)
                                .bg(content(0.06))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(CardAction(json!({"type":"choice","text":answer})))
                                }))
                        })
                    }),
            )
        })
        .when(kind != "choices", |d| {
            d.child(
                panels::button(
                    "pilot-card-open",
                    if kind == "habit" && value["started"] != true {
                        "Start habit"
                    } else {
                        "Open"
                    },
                )
                .bg(content(0.08))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(CardAction(card.clone())))),
            )
        })
        .into_any_element()
}
/// launchedSessionState: where a session the Pilot started stands.
fn launched_state(session: &Conversation, cx: &App) -> &'static str {
    if session.needs_approval() {
        "input"
    } else if session.busy {
        "working"
    } else if !session.summary.has_messages {
        "draft"
    } else {
        outcome_state(&session.external_outcome(cx).0)
    }
}
/// The card state for how a launched session's last turn ended. A hold shows
/// as stopped: the card has no held state, and readers map unknown to done.
fn outcome_state(outcome: &crate::runtime::outcome::TurnOutcome) -> &'static str {
    use crate::runtime::outcome::TurnOutcome;
    match outcome {
        TurnOutcome::Succeeded => "done",
        TurnOutcome::Stopped | TurnOutcome::Held => "stopped",
        TurnOutcome::Failed(_) | TurnOutcome::Rejected(_) => "failed",
    }
}
impl Pilots {
    pub(super) fn refresh_cards(&mut self, cx: &mut Context<Self>) {
        let Some(pilot) = self.current().cloned() else {
            return;
        };
        let Some(chat) = self.chat() else {
            return;
        };
        let now = gespan_core::time::now_ms();
        // Saved summaries keep cards current without opening their providers.
        let summaries = self
            .owner
            .read(cx, |owner, cx| owner.pilot_session_views(cx))
            .unwrap_or_default();
        // LaunchedSessionCard: each launch's live state, for the chat's cards.
        let launches: HashMap<i64, crate::transcript::LaunchView> = pilot
            .launches
            .iter()
            .map(|launch| {
                let session = self
                    .owner
                    .read(cx, |o, _| o.pilot_session_entity(launch.session_id))
                    .flatten();
                let view = match session {
                    Some(session) => {
                        let session = session.read(cx);
                        crate::transcript::LaunchView {
                            title: session.summary.title.clone(),
                            state: launched_state(session, cx),
                            harness: session.summary.provider.clone(),
                            cwd: session.summary.cwd.clone(),
                        }
                    }
                    None => {
                        let summary = summaries.iter().find(|s| s.id == launch.session_id);
                        crate::transcript::LaunchView {
                            title: summary
                                .map(|s| s.title.clone())
                                .unwrap_or_else(|| launch.title.clone()),
                            state: summary.map_or("unavailable", |s| {
                                if s.needs_input {
                                    "input"
                                } else if s.busy {
                                    "working"
                                } else if !s.has_messages {
                                    "draft"
                                } else {
                                    "done"
                                }
                            }),
                            harness: launch.harness.clone(),
                            cwd: summary
                                .map(|s| s.cwd.clone())
                                .unwrap_or_else(|| launch.cwd.clone()),
                        }
                    }
                };
                (launch.session_id, view)
            })
            .collect();
        let chat_id = chat.read(cx).summary.id;
        let watches = gespan_core::watching::delegated(&pilot.launches, chat_id, |id| {
            launches.get(&id).map(|v| v.state)
        });
        chat.update(cx, |c, cx| c.set_delegated_watches(watches, cx));
        let transcript = chat.read(cx).transcript.clone();
        transcript.update(cx, |t, cx| t.set_launches(launches, cx));
        // Only mutable cards need a snapshot; never clone the conversation's
        // prose or tool output while refreshing a few card states.
        let cards = chat
            .read(cx)
            .pilot_rows(cx)
            .iter()
            .enumerate()
            .filter(|(_, r)| r.role == "pilot-card")
            .map(|(index, row)| (index, row.text.clone()))
            .collect::<Vec<_>>();
        for (index, text) in cards {
            let Ok(mut value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let original = value.clone();
            let Some(id) = value["id"].as_str().map(str::to_owned) else {
                continue;
            };
            if value["type"] == "session" {
                if let Some(session) = value["sessionId"].as_i64().and_then(|id| {
                    self.owner
                        .read(cx, |o, _| o.pilot_session_entity(id))
                        .flatten()
                }) {
                    let session = session.read(cx);
                    value["title"] = json!(session.summary.title);
                    value["state"] = json!(launched_state(session, cx));
                    value["harness"] = json!(session.summary.provider);
                    value["cwd"] = json!(session.summary.cwd);
                }
            } else if value["type"] == "habit" {
                value["started"] = json!(self.habits.iter().any(|h| h.id == format!("card-{id}")));
            } else if value["type"] == "document" {
                if let Some(document) = pilot
                    .documents
                    .iter()
                    .find(|d| Some(d.id.as_str()) == value["documentId"].as_str())
                {
                    value["title"] = json!(document.title);
                    value["kind"] = json!(document.kind);
                    value["summary"] = json!(document.summary);
                }
            } else if value["type"] == "pr" {
                if self
                    .card_refresh
                    .get(&id)
                    .is_some_and(|at| now.saturating_sub(*at) < 60000)
                {
                    continue;
                }
                self.card_refresh.insert(id.clone(), now);
                let cwd = pilot
                    .projects
                    .first()
                    .cloned()
                    .unwrap_or_else(|| ".".into());
                let repo = value["repo"].as_str().map(str::to_owned);
                let number = value["number"].as_u64().unwrap_or(0);
                let view = chat.clone();
                let work = cx.background_executor().spawn(async move {
                    pilot::cards::pull_request(&cwd, repo.as_deref(), number)
                });
                cx.spawn(async move |_, cx| {
                    if let Ok(metadata) = work.await {
                        for key in ["title", "state", "url", "isDraft", "additions", "deletions"] {
                            value[key] = metadata[key].clone();
                        }
                        let _ = view.update(cx, |v, cx| v.pilot_patch_card(index, &id, value, cx));
                    }
                })
                .detach();
                continue;
            }
            if value != original {
                let _ = chat.update(cx, |v, cx| v.pilot_patch_card(index, &id, value, cx));
            }
        }
    }

    pub(super) fn hold_card(&mut self, session: i64, pilot: &str, value: Value) {
        if let Some(run) = self.running.get_mut(&session) {
            run.cards.push(value);
        } else if let Some(pilot) = self.roster.get_mut(pilot) {
            pilot.pending_reports.push(format!("pilot-card:{value}"));
        }
    }

    pub(super) fn card_action(&mut self, pilot: &str, value: &Value, cx: &mut Context<Self>) {
        if value["type"] != "choice" {
            self.active = Some(pilot.into());
            self.reload_roadmap(cx);
            if let Some(handle) = self.parent_window {
                let app: &mut App = cx;
                app.defer(move |cx| {
                    let _ = handle.update(cx, |_, _, cx| crate::windows::show_primary(cx));
                });
            }
        }
        match value["type"].as_str().unwrap_or_default() {
            "choice" => {
                // The choice's text is agent-authored, though it goes as
                // the user's message: it must not forge the Roadmap marker.
                if let Some(text) = value["text"].as_str() {
                    let text = pilot::neutralize_roadmap_marker(text);
                    self.enqueue(pilot, text, Vec::new(), false, cx);
                }
            }
            "session" => {
                if let Some(id) = value["sessionId"].as_i64() {
                    self.route = Some(Route::Session(id));
                    self.show_overview(cx);
                    self.overview_tab = OverviewTab::History;
                    cx.notify();
                }
            }
            "document" => {
                if let Some(id) = value["documentId"].as_str() {
                    self.open_document(id, cx);
                    self.route = Some(Route::Document(id.into()));
                    self.show_overview(cx);
                    self.overview_tab = OverviewTab::Docs;
                    cx.notify();
                }
            }
            "habit" => {
                if value["started"] == true {
                    self.show_overview(cx);
                    self.overview_tab = OverviewTab::Schedule;
                    self.route = Some(Route::Habit(format!(
                        "card-{}",
                        value["id"].as_str().unwrap_or_default()
                    )));
                    cx.notify();
                    return;
                }
                let result = serde_json::from_value::<habits::Schedule>(value["schedule"].clone())
                    .map_err(|e| e.to_string())
                    .and_then(|schedule| {
                        Habit::new(
                            value["name"].as_str().unwrap_or_default().into(),
                            value["instructions"].as_str().unwrap_or_default().into(),
                            schedule,
                            gespan_core::time::now_ms(),
                        )
                    });
                match result {
                    Ok(mut habit) => {
                        habit.id = format!("card-{}", value["id"].as_str().unwrap_or_default());
                        let root = self.root.clone();
                        let id = pilot.to_string();
                        self.file_work(
                            id.clone(),
                            move || {
                                habits::update(&root, &id, |all| {
                                    if !all.iter().any(|h| h.id == habit.id) {
                                        all.push(habit.clone());
                                    }
                                    Ok(())
                                })
                            },
                            cx,
                        );
                        self.show_overview(cx);
                        self.overview_tab = OverviewTab::Schedule;
                        self.route = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            "pr" => {
                if let Some(url) = value["url"]
                    .as_str()
                    .filter(|s| s.starts_with("https://github.com/"))
                {
                    cx.open_url(url);
                } else if let (Some(repo), Some(number)) =
                    (value["repo"].as_str(), value["number"].as_u64())
                {
                    cx.open_url(&format!("https://github.com/{repo}/pull/{number}"));
                }
            }
            _ => (),
        }
        cx.notify();
    }
}

impl Pilots {
    /// The user picked `text` from a Pilot's choices card, from outside its chat.
    pub(crate) fn choose(&mut self, pilot: &str, text: &str, cx: &mut Context<Self>) {
        let value = json!({ "type": "choice", "text": text });
        self.card_action(pilot, &value, cx);
    }
}

#[cfg(test)]
mod outcome_state_tests {
    use super::outcome_state;
    use crate::runtime::outcome::TurnOutcome::*;

    #[test]
    fn each_ending_shows_one_card_state() {
        assert_eq!(outcome_state(&Succeeded), "done");
        assert_eq!(outcome_state(&Stopped), "stopped");
        assert_eq!(outcome_state(&Held), "stopped");
        assert_eq!(outcome_state(&Failed("x".into())), "failed");
        assert_eq!(outcome_state(&Rejected("x".into())), "failed");
    }
}
