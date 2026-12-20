//! Where a pull request's review stands: a fact about the item, read from
//! the host's decision and the reviews given. The queue's "ready to merge"
//! and the page's review pill both read it.
use super::{review_requested_from_me, Item};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewState {
    Draft,
    ChangesRequested,
    Approved,
    Requested,
}

/// A draft first, then the host's decision, then the reviews given, then
/// whether anyone is asked. `None` when nothing has happened yet.
pub fn review_state(item: &Item) -> Option<ReviewState> {
    let given = |state: &str| item.reviews.iter().any(|review| review.state == state);
    if item.draft {
        return Some(ReviewState::Draft);
    }
    match item.review_decision.as_str() {
        "changes_requested" => return Some(ReviewState::ChangesRequested),
        "approved" => return Some(ReviewState::Approved),
        "" if given("changes_requested") => return Some(ReviewState::ChangesRequested),
        "" if given("approved") => return Some(ReviewState::Approved),
        _ => {}
    }
    (!item.requested_reviewers.is_empty() || review_requested_from_me(item))
        .then_some(ReviewState::Requested)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::Review;

    fn pr(repo: &str, number: i64, author: &str) -> Item {
        Item {
            provider: "github".into(),
            kind: "pr".into(),
            repo: repo.into(),
            number,
            state: "open".into(),
            author: author.into(),
            viewer: "me".into(),
            ..Default::default()
        }
    }
    fn asked(repo: &str, number: i64) -> Item {
        Item {
            requested_reviewers: vec!["me".into()],
            ..pr(repo, number, "devon")
        }
    }
    fn review(login: &str, state: &str) -> Review {
        Review {
            login: login.into(),
            state: state.into(),
        }
    }

    #[test]
    fn the_review_pill_reads_draft_then_decision_then_reviews_then_who_is_asked() {
        let state = |item: Item| review_state(&item);
        let base = pr("acme/web", 1, "devon");
        assert_eq!(state(base.clone()), None, "nothing has happened yet");
        assert_eq!(
            state(asked("acme/web", 1)),
            Some(ReviewState::Requested),
            "someone is asked"
        );
        assert_eq!(
            state(Item {
                attention_reason: "review_requested".into(),
                ..base.clone()
            }),
            Some(ReviewState::Requested),
            "the host flags it for you without naming reviewers"
        );
        // The host's decision outranks who is still asked.
        assert_eq!(
            state(Item {
                review_decision: "changes_requested".into(),
                ..asked("acme/web", 1)
            }),
            Some(ReviewState::ChangesRequested)
        );
        assert_eq!(
            state(Item {
                review_decision: "approved".into(),
                reviews: vec![review("mira", "changes_requested")],
                ..base.clone()
            }),
            Some(ReviewState::Approved),
            "a decision wins over an older review"
        );
        // Without a decision the reviews given say it, changes first.
        assert_eq!(
            state(Item {
                reviews: vec![
                    review("cubic", "approved"),
                    review("mira", "changes_requested")
                ],
                ..base.clone()
            }),
            Some(ReviewState::ChangesRequested)
        );
        assert_eq!(
            state(Item {
                reviews: vec![review("cubic", "approved")],
                ..base.clone()
            }),
            Some(ReviewState::Approved)
        );
        assert_eq!(
            state(Item {
                reviews: vec![review("cubic", "commented")],
                ..base.clone()
            }),
            None,
            "a comment decides nothing"
        );
        // A draft is a draft whatever its reviews say.
        assert_eq!(
            state(Item {
                draft: true,
                review_decision: "approved".into(),
                ..asked("acme/web", 1)
            }),
            Some(ReviewState::Draft)
        );
    }
}
