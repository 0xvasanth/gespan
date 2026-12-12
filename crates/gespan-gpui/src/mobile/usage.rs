//! Usage the phone shows: which agents report it, and how each window reads.
use crate::accounts::{Cached, Status, Tone};
use gespan_core::{
    accounts::{self, Account},
    provider::Kind,
    usage,
};
use serde_json::{Value, json};

/// The agent a phone asks usage for. Only an agent Gespan reads usage for;
/// an unknown id is refused, never taken as the fallback agent.
pub(crate) fn usage_kind(provider: Option<&str>) -> Result<Kind, String> {
    provider
        .and_then(Kind::parse)
        .filter(|kind| usage::has_usage(*kind))
        .ok_or_else(|| "This agent doesn't report usage".into())
}

/// The agent picker's row for `kind`, saying whether the phone can ask its
/// usage, and whether it must say the model when it does.
pub(crate) fn harness(kind: Kind) -> Value {
    json!({
        "id": kind.id(),
        "label": kind.label(),
        "hasUsage": usage::has_usage(kind),
        "usagePerModel": usage::usage_per_model(kind),
    })
}

/// The accounts the phone lists for `kind`, from its account book: every
/// one where accounts switch by profile; else, where it reports usage, the
/// one it signs in with; else none.
pub(crate) fn phone_accounts(kind: Kind, listed: Vec<Account>) -> Vec<Account> {
    if accounts::supports_profiles(kind) {
        return listed;
    }
    if !usage::has_usage(kind) {
        return Vec::new();
    }
    let signed_in = listed.into_iter().find(Account::is_default);
    vec![signed_in.unwrap_or_else(|| Account {
        id: accounts::DEFAULT.into(),
        provider: kind.id().into(),
        label: "Default account".into(),
    })]
}

/// A meter's title: the phone's names for the common windows, else the
/// window's length.
pub(crate) fn meter_title(window: &usage::Window) -> String {
    match window.minutes {
        300 => "5h".into(),
        1_440 => "Daily".into(),
        10_080 => "Weekly".into(),
        43_200 => "Monthly".into(),
        _ => window.label(),
    }
}

/// What the phone shows for one account, all read from `entry`, the usage
/// cache entry its refresh filled, so status and meters never disagree.
pub(crate) fn account_usage(entry: Option<&Cached>, now: i64, show_remaining: bool) -> Value {
    let status = entry.map_or_else(Status::checking, |state| state.status(now));
    let snapshot = entry.and_then(|state| state.snapshot.as_ref());
    let meters: Vec<Value> = snapshot
        .into_iter()
        .flat_map(|s| s.plan_windows())
        .map(|window| {
            let used = window.used_percent.clamp(0., 100.);
            let percent = if show_remaining { 100. - used } else { used };
            let reset = match window.resets_at {
                None => window.label(),
                Some(at) if at <= now => "reset due".into(),
                Some(at) => format!("Resets in {}", usage::duration(at - now)),
            };
            let side = if show_remaining { "left" } else { "used" };
            json!({
                "title": meter_title(window),
                "usedPercent": used,
                "percent": percent,
                "label": format!("{percent:.0}% {side}"),
                "reset": reset,
            })
        })
        .collect();
    json!({
        "status": {
            "tone": tone_id(status.tone),
            "label": status.label,
            "detail": status.detail,
        },
        "updatedAt": snapshot.map_or(0, |s| s.updated_at),
        "stale": entry.is_none_or(|s| s.fetching || s.error.is_some()),
        "meters": meters,
    })
}

fn tone_id(tone: Tone) -> &'static str {
    match tone {
        Tone::Ready => "ready",
        Tone::Low => "low",
        Tone::Exhausted => "exhausted",
        Tone::Checking => "checking",
        Tone::SignedOut | Tone::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_answers_for_every_agent_that_reports_it() {
        let reporting: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|kind| usage::has_usage(*kind))
            .collect();
        assert!(reporting.contains(&Kind::Cursor), "Cursor reports usage");
        assert!(reporting.len() > 2, "more than Claude and Codex");
        for kind in Kind::ALL {
            let answer = usage_kind(Some(kind.id()));
            assert_eq!(answer.is_ok(), reporting.contains(&kind), "{}", kind.id());
            assert_eq!(harness(kind)["hasUsage"], reporting.contains(&kind));
            assert_eq!(
                harness(kind)["usagePerModel"],
                kind == Kind::Pi,
                "{}",
                kind.id()
            );
        }
        let silent = Kind::ALL
            .into_iter()
            .find(|kind| !usage::has_usage(*kind))
            .expect("an agent without usage");
        assert_eq!(
            usage_kind(Some(silent.id())).unwrap_err(),
            "This agent doesn't report usage"
        );
        assert!(
            usage_kind(Some("bogus")).is_err(),
            "never the fallback agent"
        );
        assert!(usage_kind(None).is_err());
    }

    #[test]
    fn the_phone_lists_an_account_for_every_agent_with_usage() {
        let account = |id: &str, label: &str| Account {
            id: id.into(),
            provider: String::new(),
            label: label.into(),
        };
        let book = || vec![account(accounts::DEFAULT, "me"), account("work", "Work")];
        assert_eq!(
            phone_accounts(Kind::Claude, book()),
            book(),
            "switches by profile"
        );
        assert_eq!(
            phone_accounts(Kind::Devin, book()),
            vec![account(accounts::DEFAULT, "me")],
            "only the one it signs in with"
        );
        let opencode = phone_accounts(Kind::OpenCode, Vec::new());
        assert_eq!(
            (opencode[0].id.as_str(), opencode[0].provider.as_str()),
            (accounts::DEFAULT, "opencode"),
            "no account book: its default account"
        );
        assert!(
            phone_accounts(Kind::Grok, book()).is_empty(),
            "no usage, none"
        );
        for kind in Kind::ALL {
            assert_eq!(
                !phone_accounts(kind, Vec::new()).is_empty() || accounts::supports_profiles(kind),
                usage::has_usage(kind) || accounts::supports_profiles(kind),
                "{}",
                kind.id()
            );
        }
    }

    #[test]
    fn status_and_meters_come_from_the_same_entry() {
        // Pi's entry is keyed by its model: the status must be read from that
        // entry, not from a model-less one that never refreshes.
        let now = 1_000_000;
        let entry = Cached {
            snapshot: Some(usage::Snapshot {
                windows: vec![usage::Window {
                    used_percent: 30.,
                    minutes: 300,
                    resets_at: Some(now + 60_000),
                    scope: None,
                    amount: None,
                }],
                updated_at: now,
                ..Default::default()
            }),
            ..Default::default()
        };
        let read = account_usage(Some(&entry), now, false);
        assert_eq!(read["status"]["tone"], "ready");
        assert_eq!(read["stale"], false);
        assert_eq!(read["meters"][0]["title"], "5h");
        assert_eq!(read["meters"][0]["label"], "30% used");
        assert_eq!(
            account_usage(Some(&entry), now, true)["meters"][0]["label"],
            "70% left"
        );
        let missing = account_usage(None, now, false);
        assert_eq!(missing["status"]["tone"], "checking");
        assert_eq!(missing["stale"], true);
        assert_eq!(missing["meters"], json!([]));
    }

    #[test]
    fn every_window_gets_a_title() {
        let window = |minutes| usage::Window {
            used_percent: 0.,
            minutes,
            resets_at: None,
            scope: None,
            amount: None,
        };
        let titles: Vec<String> = [300, 1_440, 10_080, 43_200, 120, 45]
            .map(|m| meter_title(&window(m)))
            .to_vec();
        assert_eq!(titles, ["5h", "Daily", "Weekly", "Monthly", "2h", "45m"]);
    }
}
