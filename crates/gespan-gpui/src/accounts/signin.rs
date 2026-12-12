use super::*;
use crate::theme::*;
use gpui::{AnyElement, FontWeight, Role, SharedString, div, px};

impl Accounts {
    pub(crate) fn has_modal_auth(&self) -> bool {
        self.signin
            .as_ref()
            .is_some_and(|s| s.surface == Surface::Settings)
    }
    pub(crate) fn has_footer_auth(&self, kind: Kind, id: &str) -> bool {
        self.footer_signin(kind, id).is_some()
    }
    fn footer_signin(&self, kind: Kind, id: &str) -> Option<&SignIn> {
        self.signin.as_ref().filter(|s| {
            s.surface == Surface::Footer
                && s.kind == kind
                && s.profile.id == id
                && s.action == AuthAction::SignIn
                && s.adding.is_none()
        })
    }
    /// The provider sign-in panel, embedded in the usage popover.
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    pub(crate) fn footer_auth_panel(
        &self,
        kind: Kind,
        id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let signin = self.footer_signin(kind, id);
        let complete = signin.is_some_and(|s| s.complete);
        let error = signin.and_then(|s| s.error.clone());
        let running = signin.is_some_and(|s| !s.complete && s.error.is_none());
        let auth_running = self
            .signin
            .as_ref()
            .is_some_and(|s| !s.complete && s.error.is_none());
        let disabled = auth_running || complete || self.working;
        let label: SharedString = if running {
            "Waiting for browser…".into()
        } else if complete {
            "Signed in".into()
        } else {
            format!("Sign in to {}", kind.label()).into()
        };
        let click_id = id.to_owned();
        let keyboard_id = id.to_owned();
        let mut button_text = shell_fill();
        button_text.a = 1.;
        div()
            .id("footer-provider-signin-panel")
            .role(Role::Status)
            .aria_label(if complete {
                "Signed in"
            } else {
                "Authentication required"
            })
            .min_h(px(272.))
            .px(px(20.))
            .py(px(24.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_color(content(1.))
            .child(
                div()
                    .size(px(64.))
                    .flex_shrink_0()
                    .rounded(px(16.))
                    .bg(content(0.06))
                    .border_1()
                    .border_color(content(0.08))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(provider_icon(kind.id(), 36.)),
            )
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(15.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_center()
                    .child(if complete {
                        format!("Signed in to {}", kind.label())
                    } else {
                        "Authentication required".into()
                    }),
            )
            .child(
                div()
                    .mt_1()
                    .max_w(px(224.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(content(0.45))
                    .text_center()
                    .child(if complete {
                        "You can retry your last message now.".into()
                    } else {
                        format!("Sign in to continue using {}.", kind.label())
                    }),
            )
            .child(
                div()
                    .id("footer-provider-auth-action")
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .track_focus(&self.dialog_focus)
                    .tab_index(0)
                    .mt_4()
                    .h(px(32.))
                    .px(px(14.))
                    .rounded_lg()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .bg(content(1.))
                    .text_color(button_text)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .when(disabled, |d| d.opacity(0.55))
                    .when(!disabled, |d| {
                        d.cursor_pointer().hover(|s| s.bg(content(0.85)))
                    })
                    .when(running, |d| {
                        d.child(crate::pulse::looping(
                            "footer-provider-auth-spinner",
                            std::time::Duration::from_secs(1),
                            crate::pulse::Rate::Smooth,
                            move |delta| {
                                icon("refresh-cw", 14.)
                                    .text_color(button_text)
                                    .with_transformation(gpui::Transformation::rotate(
                                        gpui::percentage(delta),
                                    ))
                            },
                        ))
                    })
                    .when(complete, |d| {
                        d.child(icon("check", 14.).text_color(button_text))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !disabled {
                            this.begin_footer_auth(kind, &click_id, cx);
                        }
                    }))
                    .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                        if !disabled && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            this.begin_footer_auth(kind, &keyboard_id, cx);
                            cx.stop_propagation();
                        }
                    })),
            )
            // The CLI cannot see a closed browser tab; let the user give up
            // on a waiting sign-in (from any surface) and start again.
            .when(auth_running && !complete, |d| {
                d.child(
                    div()
                        .id("footer-provider-auth-cancel")
                        .role(Role::Button)
                        .aria_label("Cancel sign-in")
                        .mt(px(8.))
                        .px(px(8.))
                        .py(px(2.))
                        .rounded(px(4.))
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(content(0.5))
                        .cursor_pointer()
                        .hover(|s| s.text_color(content(0.8)))
                        .child("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_auth(cx))),
                )
            })
            .children(error.map(|error| {
                div()
                    .id("footer-provider-signin-error")
                    .role(Role::Alert)
                    .mt(px(10.))
                    .max_w(px(240.))
                    .text_size(px(10.))
                    .line_height(px(16.))
                    .text_color(gpui::rgb(0xf87171))
                    .text_center()
                    .child(error)
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn settings_add_signin_stays_inline_after_completion(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let view =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(SignIn {
                kind: Kind::Codex,
                profile: Profile::default(),
                action: AuthAction::SignIn,
                surface: Surface::InlineSettings,
                cancel: Arc::new(AtomicBool::new(false)),
                complete: false,
                error: None,
                adding: None,
                prompt: Default::default(),
                codes: None,
                started: std::time::Instant::now(),
            });
            assert!(!accounts.has_modal_auth());
            accounts.signin.as_mut().unwrap().complete = true;
            assert!(!accounts.has_modal_auth());
            assert!(!accounts.has_footer_auth(Kind::Codex, accounts::DEFAULT));
            let _ = cx;
        });
    }
    #[gpui::test]
    fn footer_signin_never_opens_a_modal_or_steals_window_focus(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx))
            })
            .unwrap()
        });
        let previous = window
            .update(cx, |accounts, window, cx| {
                let previous = cx.focus_handle();
                window.focus(&previous, cx);
                accounts.signin = Some(SignIn {
                    kind: Kind::Codex,
                    profile: Profile::default(),
                    action: AuthAction::SignIn,
                    surface: Surface::Footer,
                    cancel: Arc::new(AtomicBool::new(false)),
                    complete: false,
                    error: None,
                    adding: None,
                    prompt: Default::default(),
                    codes: None,
                    started: std::time::Instant::now(),
                });
                cx.notify();
                previous
            })
            .unwrap();
        for (complete, error) in [(false, None), (false, Some("Retry sign-in")), (true, None)] {
            window
                .update(cx, |accounts, _, cx| {
                    let signin = accounts.signin.as_mut().unwrap();
                    signin.complete = complete;
                    signin.error = error.map(str::to_owned);
                    cx.notify();
                })
                .unwrap();
            cx.refresh().unwrap();
            window
                .update(cx, |accounts, window, cx| {
                    assert!(previous.is_focused(window));
                    assert!(!accounts.dialog_presented);
                    assert!(!accounts.has_modal_auth());
                    assert!(accounts.has_footer_auth(Kind::Codex, accounts::DEFAULT));
                    assert!(!accounts.has_footer_auth(Kind::Claude, accounts::DEFAULT));
                    assert!(!accounts.has_footer_auth(Kind::Codex, "another-account"));
                    let _ = accounts.footer_auth_panel(Kind::Codex, accounts::DEFAULT, cx);
                })
                .unwrap();
        }
        // The existing Settings presentation still owns its dialog focus.
        window
            .update(cx, |accounts, _, cx| {
                accounts.signin.as_mut().unwrap().surface = Surface::Settings;
                cx.notify();
            })
            .unwrap();
        cx.refresh().unwrap();
        window
            .update(cx, |accounts, window, _| {
                assert!(accounts.dialog_presented);
                assert!(accounts.dialog_focus.is_focused(window));
            })
            .unwrap();
    }
    #[gpui::test]
    fn returning_to_the_app_resets_a_sign_in_the_browser_abandoned(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let view =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        let waiting = |complete| SignIn {
            kind: Kind::Claude,
            profile: Profile::default(),
            action: AuthAction::SignIn,
            surface: Surface::Footer,
            cancel: Arc::new(AtomicBool::new(false)),
            complete,
            error: None,
            adding: None,
            prompt: Default::default(),
            codes: None,
            started: std::time::Instant::now() - std::time::Duration::from_secs(30),
        };
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(waiting(false));
            accounts.app_reactivated(cx);
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        view.update(cx, |accounts, _| {
            assert!(accounts.signin.is_none(), "an abandoned sign-in resets");
            assert!(!accounts.has_footer_auth(Kind::Claude, accounts::DEFAULT));
        });
        // A sign-in that finished while the user was away is left alone.
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(waiting(true));
            accounts.app_reactivated(cx);
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        view.update(cx, |accounts, _| assert!(accounts.signin.is_some()));
        // A chat sign-in waiting for a pasted code is left alone: the user
        // comes back from the browser to paste it.
        let (codes, _code_rx) = std::sync::mpsc::channel();
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(SignIn {
                surface: Surface::Chat,
                codes: Some(codes),
                ..waiting(false)
            });
            accounts.app_reactivated(cx);
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        view.update(cx, |accounts, _| {
            assert!(accounts.signin.is_some(), "a code paste keeps its sign-in")
        });
        // A sign-in that has only just opened the browser is left alone too.
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(SignIn {
                started: std::time::Instant::now(),
                ..waiting(false)
            });
            accounts.app_reactivated(cx);
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        view.update(cx, |accounts, _| assert!(accounts.signin.is_some()));
    }
    /// A footer sign-in that opened the browser 30 seconds ago and is still
    /// waiting on it.
    fn stale_signin() -> SignIn {
        SignIn {
            kind: Kind::Claude,
            profile: Profile::default(),
            action: AuthAction::SignIn,
            surface: Surface::Footer,
            cancel: Arc::new(AtomicBool::new(false)),
            complete: false,
            error: None,
            adding: None,
            prompt: Default::default(),
            codes: None,
            started: std::time::Instant::now() - std::time::Duration::from_secs(30),
        }
    }
    #[gpui::test]
    fn the_reactivation_grace_spares_a_sign_in_that_moves_on(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let view =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        let grace = |cx: &mut gpui::TestAppContext, secs| {
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(secs));
            cx.run_until_parked();
        };

        // The login lands while the grace runs: the success is kept.
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(stale_signin());
            accounts.app_reactivated(cx);
        });
        grace(cx, 2);
        view.update(cx, |accounts, _| {
            accounts.signin.as_mut().unwrap().complete = true
        });
        grace(cx, 6);
        view.update(cx, |accounts, _| {
            assert!(accounts.signin.as_ref().is_some_and(|s| s.complete))
        });

        // The CLI reports an error while the grace runs: the error stays shown.
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(stale_signin());
            accounts.app_reactivated(cx);
            accounts.signin.as_mut().unwrap().error = Some("denied".into());
        });
        grace(cx, 6);
        view.update(cx, |accounts, _| {
            assert!(accounts.signin.as_ref().is_some_and(|s| s.error.is_some()))
        });

        // The user cancels and starts over before the grace ends: the old
        // timer must not cancel the new attempt.
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(stale_signin());
            accounts.app_reactivated(cx);
        });
        grace(cx, 2);
        let retry = view.update(cx, |accounts, cx| {
            accounts.cancel_auth(cx);
            let retry = stale_signin();
            let flag = retry.cancel.clone();
            accounts.signin = Some(retry);
            flag
        });
        grace(cx, 6);
        view.update(cx, |accounts, _| {
            assert!(accounts.signin.is_some(), "the new attempt keeps running");
            assert!(!retry.load(Ordering::Relaxed));
        });

        // Coming back twice schedules two checks; both stop the same attempt
        // once, and the second finds nothing left to cancel.
        let first = view.update(cx, |accounts, cx| {
            let signin = stale_signin();
            let flag = signin.cancel.clone();
            accounts.signin = Some(signin);
            accounts.app_reactivated(cx);
            accounts.app_reactivated(cx);
            flag
        });
        grace(cx, 6);
        view.update(cx, |accounts, _| assert!(accounts.signin.is_none()));
        assert!(first.load(Ordering::Relaxed), "the CLI is told to stop");

        // A sign-out is not waiting on a browser, so it is never cancelled.
        view.update(cx, |accounts, cx| {
            accounts.signin = Some(SignIn {
                action: AuthAction::SignOut,
                ..stale_signin()
            });
            accounts.app_reactivated(cx);
        });
        grace(cx, 6);
        view.update(cx, |accounts, _| assert!(accounts.signin.is_some()));
    }
    #[gpui::test]
    fn cancelling_a_waiting_sign_in_frees_the_other_sign_in_buttons(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let view =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        view.update(cx, |accounts, cx| {
            let signin = stale_signin();
            let flag = signin.cancel.clone();
            accounts.signin = Some(signin);
            accounts.working = true;
            assert!(accounts.has_footer_auth(Kind::Claude, accounts::DEFAULT));

            accounts.cancel_auth(cx);
            assert!(flag.load(Ordering::Relaxed), "the CLI is told to stop");
            assert!(accounts.signin.is_none());
            assert!(!accounts.working, "other Sign in buttons are enabled again");
            assert!(!accounts.has_footer_auth(Kind::Claude, accounts::DEFAULT));

            // A second click (Cancel, then Back) is harmless.
            accounts.cancel_auth(cx);
            assert!(accounts.signin.is_none());
            assert!(!accounts.working);
        });
    }
    #[gpui::test]
    fn cancelling_after_success_keeps_the_new_account(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let view =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        view.update(cx, |accounts, cx| {
            // `working` still covers the save that follows a finished login.
            accounts.signin = Some(SignIn {
                complete: true,
                ..stale_signin()
            });
            accounts.working = true;
            accounts.cancel_auth(cx);
            assert!(accounts.signin.is_none(), "the finished panel closes");
            assert!(
                accounts.working,
                "the save after the login is not abandoned"
            );
        });
    }
}
