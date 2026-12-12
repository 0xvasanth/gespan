//! The phone's requests, as the shell answers them.
use super::*;

#[gpui::test]
fn phone_sends_report_that_no_coding_agent_is_detected(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        // Before detection finishes, phone sends go through.
        assert_eq!(phone_send_allowed(false, cx), Ok(()));
        cx.set_global(crate::installed_providers::InstalledProviders::probed([]));
        assert_eq!(
            phone_send_allowed(false, cx),
            Err("No coding agent detected. Set one up in Settings → Agent CLIs.".into())
        );
        // A remote session runs on the other machine's CLIs.
        assert_eq!(phone_send_allowed(true, cx), Ok(()));
        cx.set_global(crate::installed_providers::InstalledProviders::probed([
            Kind::Kiro,
        ]));
        assert_eq!(phone_send_allowed(false, cx), Ok(()));
    });
}

#[gpui::test]
fn mobile_catalog_matches_sidebar_visibility_for_saved_and_open_sessions(
    cx: &mut gpui::TestAppContext,
) {
    let (window, saved, blank) = super::super::tests::window(cx);
    window
        .update(cx, |shell, _, cx| {
            let paths = shell.mobile_projects(cx);
            let ids = |shell: &Shell, cx: &App| {
                shell
                    .mobile_catalog_sessions(&paths, cx)
                    .into_iter()
                    .map(|entry| entry.id)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                ids(shell, cx),
                vec![saved],
                "empty tabs must stay out of the phone's history"
            );
            let view = shell.sessions.remove(&saved).unwrap();
            let entries = shell.mobile_catalog_sessions(&paths, cx);
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].id, saved);
            assert!(
                entries[0].live.is_none(),
                "history must not need an open desktop view"
            );
            shell.sessions.insert(saved, view.clone());
            shell.sidebar_hidden_sessions.insert(saved);
            assert!(ids(shell, cx).is_empty());
            shell.sidebar_hidden_sessions.remove(&saved);
            view.update(cx, |chat, _| chat.summary.archived = true);
            assert!(ids(shell, cx).is_empty());
            shell.sessions[&blank].update(cx, |chat, _| chat.summary.has_messages = true);
            assert_eq!(
                ids(shell, cx),
                vec![blank],
                "a real conversation with a default title is still history"
            );
        })
        .unwrap();
}

#[test]
fn model_choices_use_the_same_ids_as_session_cards_and_normalize_back_for_the_cli() {
    let model = gespan_core::catalog::Model {
        alias_target: None,
        id: "claude-opus-5-5".into(),
        name: "Claude Opus 5.5".into(),
        efforts: vec!["high".into()],
        default_effort: Some("high".into()),
        fast: true,
        thinking: false,
        default: true,
        tiers: vec![],
        controls: vec![],
    };
    assert_eq!(
        mobile_catalog::current_model_id(Kind::Claude, None, std::slice::from_ref(&model)),
        "claude:opus-5-5"
    );
    assert_eq!(
        mobile_catalog::current_model_id(Kind::Claude, Some("opus"), std::slice::from_ref(&model)),
        "claude:opus"
    );
    let choice = catalog_model(Kind::Claude, model);
    assert_eq!(choice["id"], "claude:opus-5-5");
    assert_eq!(choice["name"], "Claude Opus 5.5");
    assert_eq!(choice["settings"][0]["value"], "high");
    assert_eq!(
        gespan_core::store::native_model(choice["id"].as_str().unwrap(), "claude").as_deref(),
        Some("claude-opus-5-5")
    );
}

#[test]
fn project_ids_match_the_earlier_desktop_encoding() {
    assert_eq!(project_id("/Users/me/My App"), "%2FUsers%2Fme%2FMy%20App");
    assert_eq!(project_id("C:\\code\\é"), "C%3A%5Ccode%5C%C3%A9");
    assert_eq!(project_id("a-b_c.d!~*'()"), "a-b_c.d!~*'()");
}

#[test]
fn messages_need_text_or_files_and_settings_drop_malformed_values() {
    assert!(message_text(&json!({"text": "  "})).is_err());
    assert_eq!(message_text(&json!({"text": " hi "})).unwrap(), "hi");
    assert!(message_text(&json!({"text": "", "attachments": [{}]})).is_ok());
    let settings = model_settings(&json!({"modelSettings": {"effort": "high", "bad": 3}}));
    assert_eq!(settings.len(), 1);
    assert_eq!(settings["effort"], "high");
}

#[test]
fn every_accepted_method_is_dispatched() {
    // The host lets through exactly APP_METHODS; each must reach a handler
    // here rather than fall through to "Unsupported".
    let mut accepted = gespan_core::mobile::host::APP_METHODS.to_vec();
    let mut dispatched = DISPATCHED.to_vec();
    accepted.sort_unstable();
    dispatched.sort_unstable();
    assert_eq!(dispatched, accepted);
}
