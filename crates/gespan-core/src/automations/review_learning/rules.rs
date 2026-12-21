//! The one reading of a review topic's rule lines: what Pilot pages count
//! and Forget removes, and what [`super::settle`] diffs.
//!
//! A rule is a `- <day> · <rule> (#N, @who)` entry, as `memory::add` writes
//! it. A replaced one is struck through (`- ~~old~~ · superseded <day>`,
//! as `memory::replace` writes it) and is no longer a rule.

/// One live rule of a review topic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedRule {
    /// The topic line as written, which Forget removes.
    pub line: String,
    /// The rule, with where it came from.
    pub rule: String,
    /// The day it was learned, when the line says.
    pub day: Option<String>,
}

/// The entry of a live rule line, without its `- `; `None` for a struck,
/// blank or non-list line.
pub(super) fn live_entry(line: &str) -> Option<&str> {
    let entry = line.trim().strip_prefix("- ")?;
    (!entry.starts_with("~~") && !entry.trim().is_empty()).then_some(entry)
}

/// Whether a live line's fact holds a mark memory writes itself anywhere
/// but the ` · until YYYY-MM-DD` that memory.add ends it with: a line a
/// learner forged to read as another.
pub(super) fn forged(line: &str) -> bool {
    let Some(entry) = live_entry(line) else {
        return false;
    };
    let fact = match entry.split_once(" · ") {
        Some((day, rest)) if day.len() == 10 && day.as_bytes()[4] == b'-' => rest,
        _ => entry,
    };
    let fact = match fact.rsplit_once(" · until ") {
        Some((fact, day)) if chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok() => fact,
        _ => fact,
    };
    crate::pilot::memory::reserved(fact)
}

/// The rule line a struck line was, exactly as `before` had it, if `line`
/// is a struck line and its rule was live before.
pub(super) fn struck_from<'a>(line: &str, before: &[&'a str]) -> Option<&'a str> {
    let inner = line.trim().strip_prefix("- ~~")?.split("~~").next()?;
    let was = format!("- {inner}");
    before.iter().copied().find(|b| b.trim() == was)
}

/// The rules in a review topic's text, in order.
pub fn rules(topic: &str) -> Vec<LearnedRule> {
    topic
        .lines()
        .filter_map(|line| Some((line, live_entry(line)?)))
        .map(|(line, entry)| {
            let (rule, day) = match entry.split_once(" · ") {
                Some((day, rule)) if day.len() == 10 && day.as_bytes()[4] == b'-' => {
                    (rule.trim().to_string(), Some(day.to_string()))
                }
                _ => (entry.trim().to_string(), None),
            };
            LearnedRule {
                line: line.to_string(),
                rule,
                day,
            }
        })
        .filter(|rule| !rule.rule.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_struck_line_is_not_a_rule_but_strikethrough_inside_one_is() {
        let topic = "# review\n\
            - 2026-11-20 · Skip: unwrap() in tests (#540, @me)\n\
            - ~~2026-11-01 · Tone: blunt (#500, @me)~~ · superseded 2026-11-20\n\
            - Prefer: ~~old~~ new names (#9, @maint)\n\
            -\n\
            text that is not a rule\n";
        let read = rules(topic);
        assert_eq!(
            read.iter()
                .map(|r| (r.rule.as_str(), r.day.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("Skip: unwrap() in tests (#540, @me)", Some("2026-11-20")),
                ("Prefer: ~~old~~ new names (#9, @maint)", None),
            ]
        );
        assert_eq!(
            read[0].line,
            "- 2026-11-20 · Skip: unwrap() in tests (#540, @me)"
        );
        assert!(rules("").is_empty());
    }
}
