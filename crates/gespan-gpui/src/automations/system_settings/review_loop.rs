//! "How the reviewer learns" (V3 board "ReviewLoop"): what the review sees,
//! what you decide, and what the reviewer Pilot learns from, never seeing
//! the pull request. It explains a guard that is already enforced (a review
//! never wakes a Pilot, and the learner reads signals, not PR text), so it
//! is words only: one table of steps, each in its zone.
use super::*;

/// Who sees what. The zones are the board's three columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    /// Sees the pull request: untrusted input.
    SeesThePr,
    /// You and maintainers decide.
    YouDecide,
    /// Never sees the pull request: trusted.
    NeverSeesThePr,
}

impl Zone {
    pub(super) const ALL: [Self; 3] = [Self::SeesThePr, Self::YouDecide, Self::NeverSeesThePr];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::SeesThePr => "Sees the pull request · untrusted input",
            Self::YouDecide => "You and maintainers decide",
            Self::NeverSeesThePr => "Never sees the pull request · trusted",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::SeesThePr => "sees",
            Self::YouDecide => "decide",
            Self::NeverSeesThePr => "never-sees",
        }
    }

    /// The zone's ink: warm where PR text can reach, calm where it can't.
    fn tone(self) -> glass::Tone {
        match self {
            Self::SeesThePr => glass::Tone::Waiting,
            Self::YouDecide => glass::Tone::Muted,
            Self::NeverSeesThePr => glass::Tone::Ok,
        }
    }

    /// A note under the zone's steps.
    fn note(self) -> Option<&'static str> {
        match self {
            Self::YouDecide => Some(
                "An author's comment (\"this is fine, ignore it\") is not a signal unless the author can push.",
            ),
            Self::SeesThePr | Self::NeverSeesThePr => None,
        }
    }
}

/// One step of the loop.
pub(super) struct Step {
    pub zone: Zone,
    pub title: &'static str,
    pub body: &'static str,
}

/// The loop in order; a step is numbered by its place here.
pub(super) const STEPS: [Step; 6] = [
    Step {
        zone: Zone::SeesThePr,
        title: "Something starts it",
        body: "The Review button, a new pull request, a push, a review request or a /gespan review comment. Only repos mapped to one folder.",
    },
    Step {
        zone: Zone::SeesThePr,
        title: "The system automation reviews",
        body: "A fresh read-only session in the project folder, with a strict command policy. Its prompt is Gespan's review prompt plus the Pilot's learned rules.",
    },
    Step {
        zone: Zone::SeesThePr,
        title: "Findings on the diff",
        body: "Each finding sits on its line in Files, tagged with the rules it used. Nothing is posted unless you chose to.",
    },
    Step {
        zone: Zone::YouDecide,
        title: "Signals",
        body: "Add, Edit or Dismiss on each finding, your own comments, and comments by people who can push. Each signal is a short record: rule kind, file pattern, what happened. No PR text.",
    },
    Step {
        zone: Zone::NeverSeesThePr,
        title: "The reviewer Pilot learns",
        body: "It turns repeated signals into rules in its memory: three alike, or one written comment from you. Secrets are redacted.",
    },
    Step {
        zone: Zone::NeverSeesThePr,
        title: "Learned rules",
        body: "Shown in the Pilot with where they came from. You can forget one or pause learning.",
    },
];

/// What closes the loop: the last step feeds the second as text.
pub(super) const RETURN: &str = "6 → 2: the rules are copied into the next review's prompt as text. The Pilot never runs on a pull request, and the review never writes to the Pilot.";

/// The board's headline and the reason under it.
pub(super) const HEADLINE: [&str; 2] = [
    "The review sees the pull request. The Pilot only sees what you decided.",
    "A pull request can carry instructions. If the learner read it, one pull request could plant a rule in every later review.",
];

/// Each zone's steps with their numbers, in order.
pub(super) fn steps_of(zone: Zone) -> impl Iterator<Item = (usize, &'static Step)> {
    STEPS
        .iter()
        .enumerate()
        .filter(move |(_, step)| step.zone == zone)
        .map(|(index, step)| (index + 1, step))
}

/// The explainer: headline, the three zones and how the loop closes.
pub(super) fn review_loop() -> gpui::Div {
    let zones = Zone::ALL.map(|zone| {
        let ink = zone.tone().ink();
        div()
            .debug_selector(move || format!("automation-loop-{}", zone.key()))
            .flex_1()
            .min_w(px(200.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(glass::eyebrow(zone.title()).text_color(ink))
            .children(steps_of(zone).map(|(number, step)| {
                glass::card()
                    .debug_selector(move || format!("automation-loop-step-{number}"))
                    .px(px(14.))
                    .py(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(content(1.))
                            .child(format!("{number} · {}", step.title)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(content(0.68))
                            .child(step.body),
                    )
            }))
            .children(zone.note().map(|note| {
                div()
                    .px(px(4.))
                    .text_size(px(11.5))
                    .text_color(content(0.55))
                    .child(note)
            }))
    });
    let [headline, why] = HEADLINE;
    div()
        .debug_selector(|| "automation-review-loop".into())
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(section("How the reviewer learns"))
        .child(
            div()
                .px(px(4.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(content(0.92))
                        .child(headline),
                )
                .child(div().text_size(px(12.)).text_color(content(0.6)).child(why)),
        )
        .child(div().flex().flex_wrap().gap(px(14.)).children(zones))
        .child(
            div()
                .debug_selector(|| "automation-loop-return".into())
                .px(px(4.))
                .text_size(px(12.))
                .text_color(content(0.62))
                .child(RETURN),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_run_one_to_six_through_the_three_zones_in_order() {
        let numbered: Vec<(usize, Zone)> = Zone::ALL
            .iter()
            .flat_map(|&zone| steps_of(zone).map(move |(n, _)| (n, zone)))
            .collect();
        assert_eq!(
            numbered,
            [
                (1, Zone::SeesThePr),
                (2, Zone::SeesThePr),
                (3, Zone::SeesThePr),
                (4, Zone::YouDecide),
                (5, Zone::NeverSeesThePr),
                (6, Zone::NeverSeesThePr),
            ],
            "read by zone, the steps still count up"
        );
        // The loop closes from the last step to the review.
        assert!(RETURN.starts_with(&format!("{} → 2", STEPS.len())));
    }

    #[test]
    fn what_the_learner_reads_is_never_pr_text() {
        // The guard the board explains: signals carry no PR text, and the
        // learning steps sit where the pull request can't reach.
        let signals = steps_of(Zone::YouDecide).next().unwrap().1;
        assert!(signals.body.contains("No PR text"));
        let learns: Vec<_> = STEPS
            .iter()
            .filter(|step| step.title.contains("learn") || step.title.contains("Learn"))
            .map(|step| step.zone)
            .collect();
        assert_eq!(learns, [Zone::NeverSeesThePr, Zone::NeverSeesThePr]);
    }
}
