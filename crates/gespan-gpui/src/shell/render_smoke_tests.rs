//! Render smoke tests for the shell: the main layouts drawn at a wide and a
//! narrow width. A layout that panics while it builds or paints fails here
//! instead of taking the app down.
use super::*;
use gpui::{TestAppContext, VisualTestContext, WindowHandle, size};

/// Widths the shell draws at: roomy, and narrow enough to collapse tabs.
const WIDTHS: [f32; 2] = [1400., 700.];

fn draw(window: WindowHandle<Shell>, cx: &mut TestAppContext) {
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    // As VoiceOver or a UI-automation tool would: two elements sharing an
    // accessibility id then abort a debug build.
    crate::settings::render_smoke_tests::screen_reader(visual);
    for width in WIDTHS {
        visual.simulate_resize(size(px(width), px(900.)));
        visual.run_until_parked();
        visual.refresh().expect("the shell draws");
    }
}

/// A new chat in the shell, not yet open in a tab.
fn chat(shell: &mut Shell, provider: &str, cx: &mut Context<Shell>) -> i64 {
    let summary = locked(&shell.store)
        .expect("the store opens")
        .create(provider, "/work/gespan")
        .expect("the chat saves");
    let id = summary.id;
    shell.add(summary, cx);
    id
}

type Setup = fn(&mut Shell, i64, i64, &mut Window, &mut Context<Shell>);

/// Each layout, set up from the shared two-chat window (`a` in another
/// project, `b` in this one, both open).
const LAYOUTS: &[(&str, Setup)] = &[
    ("no tabs", |shell, _, _, window, cx| {
        // Closing every tab leaves one fresh blank tab.
        for id in shell.workspace.tabs.clone() {
            shell.close(id, window, cx);
        }
    }),
    ("one tab", |shell, a, _, window, cx| {
        shell.close(a, window, cx);
    }),
    ("many tabs", |shell, _, _, window, cx| {
        for ix in 0..18 {
            let id = chat(shell, if ix % 2 == 0 { "codex" } else { "claude" }, cx);
            shell.workspace.open(id);
        }
        shell.invalidate_chrome(cx);
        let last = *shell.workspace.tabs.last().expect("a tab is open");
        shell.open(last, window, cx);
    }),
    ("split panes", |shell, a, _, window, cx| {
        shell.open(a, window, cx);
        let right = chat(shell, "claude", cx);
        shell.workspace.split(right, SplitDir::Right);
        let below = chat(shell, "codex", cx);
        shell.workspace.split(below, SplitDir::Down);
        shell.open(a, window, cx);
    }),
    ("settings over many tabs", |shell, _, _, window, cx| {
        for _ in 0..6 {
            let id = chat(shell, "claude", cx);
            shell.workspace.open(id);
        }
        shell.open_settings(crate::settings::Section::Archive, window, cx);
    }),
    // The setup screen on each card, in place of the shell's body.
    ("setup: welcome", |shell, _, _, _, _| {
        shell.workspace.setup = Some(crate::setup::SetupStep::Welcome);
    }),
    ("setup: agents", |shell, _, _, _, _| {
        shell.workspace.setup = Some(crate::setup::SetupStep::Agents);
    }),
    ("setup: look", |shell, _, _, _, _| {
        shell.workspace.setup = Some(crate::setup::SetupStep::Look);
    }),
    ("setup: project", |shell, _, _, _, _| {
        shell.workspace.setup = Some(crate::setup::SetupStep::Project);
    }),
    (
        "run setup again from settings",
        |shell, _, _, window, cx| {
            shell.open_settings(crate::settings::Section::General, window, cx);
            shell.run_setup_again(window, cx);
        },
    ),
];

#[gpui::test]
fn every_shell_layout_draws(cx: &mut TestAppContext) {
    for (name, setup) in LAYOUTS {
        let (window, a, b) = super::tests::window(cx);
        window
            .update(cx, |shell, window, cx| {
                setup(shell, a, b, window, cx);
                cx.notify();
            })
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        draw(window, cx);
        window
            .update(cx, |shell, _, _| {
                assert!(
                    !shell.workspace.tabs.is_empty(),
                    "{name}: the shell keeps a tab"
                );
            })
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// Closes panes one at a time, down to the last tab, each right after focus
/// moves, drawing between every step.
#[gpui::test]
fn closing_panes_and_the_last_tab_draws(cx: &mut TestAppContext) {
    let (window, a, b) = super::tests::window(cx);
    let (c, d) = window
        .update(cx, |shell, window, cx| {
            shell.close(b, window, cx);
            shell.open(a, window, cx);
            let c = chat(shell, "claude", cx);
            shell.workspace.split(c, SplitDir::Right);
            let d = chat(shell, "codex", cx);
            shell.workspace.split(d, SplitDir::Down);
            (c, d)
        })
        .expect("the split opens");
    draw(window, cx);

    // A pane behind the focused one, then the pane focus just left, then the
    // tab's last pane.
    for (focus, close) in [(a, d), (c, a), (c, c)] {
        window
            .update(cx, |shell, window, cx| shell.focus_pane(focus, window, cx))
            .expect("focus moves");
        draw(window, cx);
        window
            .update(cx, |shell, window, cx| {
                shell.close_pane(close, window, cx);
            })
            .expect("the pane closes");
        draw(window, cx);
    }
    window
        .update(cx, |shell, window, cx| {
            for id in shell.workspace.tabs.clone() {
                shell.close(id, window, cx);
            }
        })
        .expect("the tabs close");
    draw(window, cx);
}
