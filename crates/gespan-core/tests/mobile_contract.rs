//! The phone and the desktop agree on the methods between them. The phone's
//! list is `mobile/src/features/connection/methods.ts`; the desktop's is
//! [`APP_METHODS`] and [`HOST_METHODS`].
use gespan_core::mobile::host::{advertised_methods, APP_METHODS, HOST_METHODS};
use std::collections::BTreeSet;

/// Methods the phone calls that the desktop doesn't take yet. This list only
/// shrinks: build the method on the desktop, then take it off here.
const NOT_YET: &[&str] = &[
    // Push notifications need a push sender; the phone only registers when
    // the catalog says `push`, which the desktop never does today.
    "device.push",
];

/// The string literals of `export const <name> = [ ... ] as const;`.
fn phone_list(source: &str, name: &str) -> Vec<String> {
    let start = format!("export const {name} = [");
    let from = source
        .find(&start)
        .unwrap_or_else(|| panic!("{name} not found"))
        + start.len();
    let body = &source[from..from + source[from..].find("] as const").expect("list end")];
    body.split(',')
        .map(|item| item.trim().trim_matches('"'))
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

fn phone_methods() -> (Vec<String>, Vec<String>) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mobile/src/features/connection/methods.ts"
    );
    let source = std::fs::read_to_string(path).expect("the phone's method list");
    (
        phone_list(&source, "MOBILE_METHODS"),
        phone_list(&source, "ADVERTISED_METHODS"),
    )
}

fn accepted() -> BTreeSet<&'static str> {
    APP_METHODS.iter().chain(HOST_METHODS).copied().collect()
}

#[test]
fn every_phone_method_is_accepted() {
    let (always, _) = phone_methods();
    assert!(always.len() > 20, "the list was read: {always:?}");
    let accepted = accepted();
    let missing: Vec<&str> = always
        .iter()
        .map(String::as_str)
        .filter(|method| !accepted.contains(method))
        .collect();
    assert_eq!(
        missing, NOT_YET,
        "the phone calls methods the desktop rejects; build them on the desktop, \
         or call them only when the desktop advertises them (ADVERTISED_METHODS)"
    );
}

#[test]
fn not_yet_only_lists_what_is_still_missing() {
    let accepted = accepted();
    for method in NOT_YET {
        assert!(
            !accepted.contains(method),
            "{method} is accepted now: take it off NOT_YET"
        );
    }
}

#[test]
fn the_desktop_advertises_exactly_what_it_accepts() {
    let advertised: BTreeSet<&str> = advertised_methods().into_iter().collect();
    assert_eq!(advertised, accepted());
}

#[test]
fn a_method_the_phone_waits_for_is_only_used_once_advertised() {
    let (always, waits) = phone_methods();
    assert_eq!(waits.len(), 12, "{waits:?}");
    for method in &waits {
        assert!(
            !always.contains(method),
            "{method} is in both of the phone's lists"
        );
    }
}
