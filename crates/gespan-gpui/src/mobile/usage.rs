//! Usage the phone shows: which agents report it, and how each window reads.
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
