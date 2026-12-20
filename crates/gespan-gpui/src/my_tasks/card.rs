//! The answer card pinned under the history: one strong glass card with what
//! is asked, the request itself, and the answers in three weights.
use super::answers::{answer_row, answers, answers_hint};
use super::*;
use crate::conversation::approval_card::Card;
use crate::glass::{self, Button};
use gpui::{AnyElement, Div, ElementId, FontWeight, SharedString, Stateful, px};

/// The card's headline for a shell command, in place of the request's own
/// question: "Claude Code wants to run a command".
pub(super) fn command_line(agent: Option<&str>) -> String {
    format!("{} wants to run a command", agent.unwrap_or("The agent"))
}

/// The command as the design's code well: monospace, one line per line,
/// never wrapped; a line too long for the card scrolls sideways.
fn code_well(command: &str, text: &crate::selectable::SelectionScope) -> Stateful<Div> {
    div()
        .id("my-tasks-command")
        .debug_selector(|| "my-tasks-command".into())
        .overflow_x_scroll()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(10.))
        .bg(if is_light() {
            content(0.05)
        } else {
            black(0.35)
        })
        .border_1()
        .border_color(glass::edge())
        .font_family(crate::fonts::monospace())
        .text_size(px(12.))
        .line_height(px(19.))
        .text_color(if is_light() {
            content(0.85)
        } else {
            gpui::rgb(0xd6d6d6).into()
        })
        .children(
            command
                .lines()
                .map(|line| div().whitespace_nowrap().child(text.text(line.to_owned()))),
        )
}

/// The ↵ chip on the answer Enter gives, in the number chip's inks.
fn enter_chip() -> Div {
    div()
        .flex_shrink_0()
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(glass::edge())
        .font_family(crate::fonts::monospace())
        .text_size(px(10.5))
        .text_color(content(0.7))
        .child("\u{21b5}")
}

/// An answer button in one of the glass weights.
pub(super) fn answer(
    id: impl Into<ElementId>,
    selector: String,
    label: impl Into<SharedString>,
    weight: Button,
) -> Stateful<Div> {
    glass::button(id, label, weight).debug_selector(move || selector.clone())
}

impl MyTasks {
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    pub(super) fn card(&mut self, task: &TaskItem, cx: &mut Context<Self>) -> AnyElement {
        let mut buttons: Vec<AnyElement> = Vec::new();
        let mut body: Vec<AnyElement> = Vec::new();
        let mut title = task.headline.clone();
        let mut aside = task.who.clone();
        match &task.body {
            Body::Approval { approval, cwd } => {
                let Source::Session(_) = task.source else {
                    return div().into_any_element();
                };
                let card = Card::new(approval, cwd.as_deref());
                if let Some(command) = card.lone_command() {
                    title = command_line(task.agent.as_deref());
                    if let Some(tool) = &approval.tool {
                        aside = tool.name.clone();
                    }
                    body.push(code_well(command, &self.text).into_any_element());
                } else if !card.is_empty() {
                    body.push(card.render(true));
                }
            }
            // The session's own card: its controls answer the session directly.
            // Its chat is never on screen with this page: opening the page
            // closes an open Pilot, and opening a chat replaces the page.
            Body::Question(card) => body.push(card.clone().into_any_element()),
            Body::Flow { prompt } => {
                let Source::FlowRun(_) = &task.source else {
                    return div().into_any_element();
                };
                if !prompt.trim().is_empty() {
                    body.push(
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(content(0.8))
                            .child(self.text.text(prompt.clone()))
                            .into_any_element(),
                    );
                }
                body.push(
                    glass::field()
                        .debug_selector(|| "my-tasks-flow-note".into())
                        .h(px(36.))
                        .child(div().flex_1().min_w_0().child(self.note.clone()))
                        .into_any_element(),
                );
            }
            Body::DraftReview {
                body: text,
                comments,
                outside,
            } => {
                let Source::DraftReview { .. } = &task.source else {
                    return div().into_any_element();
                };
                let scope = self.text.clone();
                let line = |id: String, text: String, strong: bool| {
                    div()
                        .debug_selector(move || id.clone())
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(content(if strong { 0.85 } else { 0.7 }))
                        .child(scope.text(text))
                        .into_any_element()
                };
                if !text.trim().is_empty() {
                    body.push(line("my-tasks-draft-body".into(), text.clone(), true));
                }
                for (ix, comment) in comments.iter().enumerate() {
                    let side = match comment.side {
                        gespan_core::review_draft::diff_map::Side::Old => " (old)",
                        gespan_core::review_draft::diff_map::Side::New => "",
                    };
                    body.push(line(
                        format!("my-tasks-draft-comment-{ix}"),
                        format!(
                            "{}:{}{side} \u{2014} {}",
                            comment.path, comment.line, comment.body
                        ),
                        false,
                    ));
                }
                if *outside > 0 {
                    body.push(line(
                        "my-tasks-draft-outside".into(),
                        format!(
                            "{outside} finding{} on lines outside the diff {} in the summary.",
                            if *outside == 1 { "" } else { "s" },
                            if *outside == 1 { "is" } else { "are" }
                        ),
                        false,
                    ));
                }
            }
            Body::Decision { .. } => self.decision_card(task, &mut body, &mut buttons, cx),
            // The options are the answers below.
            Body::Choice { .. } => {}
        }
        let answers = answers(task);
        let hint = answers_hint(&answers);
        glass::card_strong()
            .id("my-tasks-card")
            .debug_selector(|| "my-tasks-card".into())
            .w_full()
            .max_w(px(720.))
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .child(super::list::tile(task.kind, 28.))
                    .child(
                        div()
                            .debug_selector(|| "my-tasks-card-title".into())
                            .flex_1()
                            .min_w_0()
                            .text_size(px(17.))
                            .line_height(px(28.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.text.text(title)),
                    )
                    .child(
                        div()
                            .debug_selector(|| "my-tasks-card-aside".into())
                            .flex_shrink_0()
                            .pt(px(6.))
                            .text_size(px(11.5))
                            .text_color(super::list::faint())
                            .child(aside),
                    ),
            )
            .children(body)
            .when(!answers.is_empty(), |d| {
                d.child(
                    div()
                        .debug_selector(|| "my-tasks-answers".into())
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(answers.iter().map(|answer| {
                            let reply = answer.reply.clone();
                            answer_row(answer)
                                // Enter gives the first answer of a tool request.
                                .when(answer.enter, |d| d.child(enter_chip()))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.reply(reply.clone(), cx)
                                    }),
                                )
                        })),
                )
                .child(
                    div()
                        .debug_selector(|| "my-tasks-card-hint".into())
                        .text_size(px(11.5))
                        .text_color(super::list::faint())
                        .child(hint),
                )
            })
            .when(!buttons.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .children(buttons),
                )
            })
            .into_any_element()
    }
}
