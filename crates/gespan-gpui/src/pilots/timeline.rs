//! The Pipeline tab's steps as a timeline (V3 `.steps`): one line per row,
//! a dot that says where the step stands, its name with a short note at the
//! end, and a parallel step's branches as chips under its name.
use gespan_core::flow::RunStatus;
use gespan_core::flow::graph::CardStatus;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, FontWeight, Hsla, IntoElement, ParentElement, Styled, div, px};

use crate::glass::Tone;
use crate::theme::{black, content};

/// A dot's size; the line between dots runs through their centres.
pub(super) const DOT: f32 = 17.;

/// How a step reads, in the shared status tones: done, waiting on you,
/// running, failed, or not reached (stopped, skipped, next, idle) muted.
pub(super) fn tone(status: CardStatus, waits: bool) -> Tone {
    match status {
        CardStatus::Done => Tone::Ok,
        CardStatus::Running if waits => Tone::Waiting,
        CardStatus::Running => Tone::Running,
        CardStatus::Failed => Tone::Bad,
        CardStatus::Idle | CardStatus::Next | CardStatus::Stopped | CardStatus::Skipped => {
            Tone::Muted
        }
    }
}

/// The glyph a dot or branch chip carries for `tone`.
pub(super) fn glyph(tone: Tone) -> &'static str {
    match tone {
        Tone::Ok => "✓",
        Tone::Waiting | Tone::Running => "●",
        Tone::Bad => "✕",
        Tone::Muted => "",
    }
}

/// A dot's fill and ink: a tint of the tone, solid for one that waits on
/// you, so it is the first thing seen.
fn dot_colors(tone: Tone) -> (Hsla, Hsla) {
    let ink = tone.ink();
    match tone {
        Tone::Waiting => (ink, black(0.85)),
        Tone::Ok | Tone::Running | Tone::Bad => (ink.opacity(0.16), ink),
        Tone::Muted => (content(0.06), content(0.5)),
    }
}

/// A parallel step's status from its branches': a failure shows first, then
/// anything still running; it is done once every branch that ran is done.
pub(super) fn row_status(branches: &[CardStatus]) -> CardStatus {
    let any = |s: CardStatus| branches.contains(&s);
    if any(CardStatus::Failed) {
        CardStatus::Failed
    } else if any(CardStatus::Running) {
        CardStatus::Running
    } else if any(CardStatus::Done)
        && branches
            .iter()
            .all(|s| matches!(s, CardStatus::Done | CardStatus::Skipped))
    {
        CardStatus::Done
    } else if any(CardStatus::Next) {
        CardStatus::Next
    } else if any(CardStatus::Stopped) {
        CardStatus::Stopped
    } else if !branches.is_empty() && branches.iter().all(|s| *s == CardStatus::Skipped) {
        CardStatus::Skipped
    } else {
        CardStatus::Idle
    }
}

/// The note at the end of a step's name: how long it took, that it waits
/// on you, that it comes next, or the condition it runs under.
pub(super) fn note(status: CardStatus, waits: bool, took: &str, condition: Option<&str>) -> String {
    match status {
        CardStatus::Done => took.into(),
        CardStatus::Running if waits => "waiting on you".into(),
        CardStatus::Running => format!("running · {took}"),
        CardStatus::Failed => "failed".into(),
        CardStatus::Stopped => "stopped".into(),
        CardStatus::Skipped => "skipped".into(),
        CardStatus::Next => "next".into(),
        CardStatus::Idle => condition.unwrap_or_default().into(),
    }
}

/// The dot that leads a step.
pub(super) fn dot(tone: Tone) -> AnyElement {
    let (fill, ink) = dot_colors(tone);
    div()
        .size(px(DOT))
        .mt(px(1.))
        .flex_shrink_0()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.))
        .bg(fill)
        .text_color(ink)
        .child(glyph(tone))
        .into_any_element()
}

/// The line that joins a step's dot to the next one.
pub(super) fn spine() -> AnyElement {
    div()
        .absolute()
        .left(px(DOT / 2. - 0.5))
        .top(px(DOT + 3.))
        .bottom_0()
        .w(px(1.))
        .bg(content(0.09))
        .into_any_element()
}

/// A step's name and its note, in the tone's weight.
pub(super) fn name(title: String, note: String, tone: Tone) -> AnyElement {
    let (weight, ink) = match tone {
        Tone::Waiting => (FontWeight::SEMIBOLD, content(1.)),
        Tone::Muted => (FontWeight::NORMAL, content(0.55)),
        Tone::Ok | Tone::Running | Tone::Bad => (FontWeight::NORMAL, content(0.9)),
    };
    let note_ink = match tone {
        Tone::Waiting | Tone::Bad => tone.ink(),
        Tone::Ok | Tone::Running | Tone::Muted => content(0.55),
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.5))
        .line_height(px(18.))
        .font_weight(weight)
        .text_color(ink)
        .child(div().min_w_0().truncate().child(title))
        .when(!note.is_empty(), |d| {
            d.child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(note_ink)
                    .child(note),
            )
        })
        .into_any_element()
}

/// The muted line under a step's name.
pub(super) fn brief(text: String) -> AnyElement {
    div()
        .mt(px(2.))
        .truncate()
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(content(0.55))
        .child(text)
        .into_any_element()
}

/// The run's line: the step it is on of how many, or how it ended, and
/// how long it has taken.
pub(super) fn run_line(status: RunStatus, step: usize, steps: usize, took: &str) -> String {
    match status {
        RunStatus::Succeeded => format!("Done · {took}"),
        RunStatus::Failed => format!("Failed at step {step} of {steps} · {took}"),
        RunStatus::Cancelled => format!("Stopped at step {step} of {steps} · {took}"),
        RunStatus::Running | RunStatus::WaitingApproval => {
            format!("Step {step} of {steps} · {took}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CardStatus::*;

    #[test]
    fn a_parallel_step_shows_a_failure_first_then_work_still_running() {
        assert_eq!(row_status(&[Done, Failed, Running]), Failed);
        assert_eq!(row_status(&[Done, Running, Idle]), Running);
        // Done once every branch that ran is done; a skipped one doesn't hold
        // it back, and all skipped reads as skipped.
        assert_eq!(row_status(&[Done, Skipped, Done]), Done);
        assert_eq!(row_status(&[Skipped, Skipped]), Skipped);
        // Some done and some not started is not done.
        assert_eq!(row_status(&[Done, Idle]), Idle);
        assert_eq!(row_status(&[Next, Next]), Next);
        assert_eq!(row_status(&[Stopped, Done]), Stopped);
        assert_eq!(row_status(&[]), Idle);
    }

    #[test]
    fn a_steps_note_says_how_long_it_took_or_what_it_waits_for() {
        assert_eq!(note(Done, false, "4m", None), "4m");
        assert_eq!(note(Running, true, "2m", None), "waiting on you");
        assert_eq!(note(Running, false, "2m", None), "running · 2m");
        assert_eq!(note(Next, false, "", None), "next");
        assert_eq!(
            note(Idle, false, "", Some("if mobile/ changed")),
            "if mobile/ changed"
        );
        assert_eq!(note(Idle, false, "", None), "");
        assert_eq!(note(Failed, false, "1m", None), "failed");
    }

    #[test]
    fn only_a_running_step_whose_session_waits_reads_as_waiting() {
        assert_eq!(tone(Running, true), Tone::Waiting);
        assert_eq!(tone(Running, false), Tone::Running);
        // A wait flag on a step that isn't running changes nothing.
        assert_eq!(tone(Done, true), Tone::Ok);
        assert_eq!(tone(Failed, true), Tone::Bad);
        for quiet in [Idle, Next, Stopped, Skipped] {
            assert_eq!(tone(quiet, false), Tone::Muted);
            assert_eq!(glyph(tone(quiet, false)), "", "a quiet dot is empty");
        }
    }

    #[test]
    fn the_run_line_names_the_step_or_how_the_run_ended() {
        assert_eq!(
            run_line(RunStatus::Running, 3, 5, "41m"),
            "Step 3 of 5 · 41m"
        );
        assert_eq!(
            run_line(RunStatus::WaitingApproval, 2, 5, "12m"),
            "Step 2 of 5 · 12m",
            "waiting on an approval is still on its step"
        );
        assert_eq!(run_line(RunStatus::Succeeded, 5, 5, "52m"), "Done · 52m");
        assert_eq!(
            run_line(RunStatus::Failed, 2, 5, "9m"),
            "Failed at step 2 of 5 · 9m"
        );
        assert_eq!(
            run_line(RunStatus::Cancelled, 4, 5, "30m"),
            "Stopped at step 4 of 5 · 30m"
        );
    }
}
