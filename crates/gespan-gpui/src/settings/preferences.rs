//! App-wide preferences the Settings pages edit.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(clippy::struct_excessive_bools, reason = "older than the limit")]
pub(crate) struct Preferences {
    // General
    pub sounds: bool,
    pub notifications: bool,
    pub project_notifications: serde_json::Value,
    pub notification_projects: serde_json::Value,
    pub file_tabs: String,
    pub file_word_wrap: bool,
    pub file_view_mode: String,
    pub tab_animations: bool,
    /// What the top bar's tabs showed when Settings could choose: "project",
    /// "all" or "grouped". The choice is gone and the strip is always every
    /// project's tabs, ungrouped, so a workspace saved with another choice
    /// moves to "all" when it loads ([`Preferences::migrate_title_tabs`]).
    pub title_tabs: String,
    /// How the sidebar's Folders section groups sessions: "worktree" (by
    /// the worktree each runs in) or "folders" (the user's own folders).
    pub sidebar_group_by: String,
    pub notes: bool,
    pub board: bool,
    pub quick_composer: bool,
    pub working_agents: bool,
    pub close_to_tray: bool,
    /// Running an action shows the terminal it runs in.
    pub action_opens_terminal: bool,
    /// Legacy: the new layout opens the terminal as a right panel tab, not a
    /// dock. Read when `terminal_placement` is unset, and kept in step with it.
    pub terminal_in_panel: bool,
    /// Where terminals open: "bottom" (the dock), "panel" (the right panel's
    /// Terminal tab) or "title" (their own title bar tabs). Empty falls back
    /// to `terminal_in_panel`.
    pub terminal_placement: String,
    // Appearance
    pub theme: String,
    pub wayland_window_decorations: bool,
    pub workspace_theme: String,
    // Retain the legacy inset-only key when reading and saving preferences.
    // Transparent window: the inset layout only.
    pub inset_glass: bool,
    pub accent_color: Option<String>,
    pub diff_palette: String,
    pub theme_hue: u32,
    pub theme_saturation: u32,
    pub theme_dark_lightness: u32,
    pub sidebar_opacity: u32,
    // The desktop blur behind glass windows, where the platform lets us set it.
    pub sidebar_blur: u32,
    pub body_glass: bool,
    pub chat_background: Option<String>,
    pub chat_background_effect: String,
    /// What shows behind the glass: `desktop` (the native window blur) or
    /// `gradient`, a soft fixed backdrop that looks the same on any desktop.
    pub backdrop: String,
    /// The gradient behind the glass when `backdrop` is `gradient`.
    pub backdrop_gradient: String,
    pub chat_background_scope: String,
    pub chat_background_empty: u32,
    pub chat_background_session: u32,
    pub ui_scale: u32,
    pub show_excluded_files: bool,
    // Chat
    pub transcript_layout: String,
    pub anchor_prompts: bool,
    pub paced_reveal: bool,
    pub follow_up: String,
    pub model_controls: String,
    pub autocorrect: bool,
    pub format_on_save: bool,
    pub autosave: bool,
    pub diff_view: String,
    pub composer_mascot: bool,
    pub empty_session_games: bool,
    // Providers
    pub show_remaining_usage: bool,
    pub mask_emails: bool,
    pub idle_agents: u32,
    /// `gespan_keep_awake::Mode` value, shared with desktop `gespan.keepAwake`.
    pub keep_awake: String,
    pub claude_hooks: bool,
    /// Keep preferences and project decisions in Gespan and give them to
    /// every agent. Off until the user turns it on.
    pub decision_log: bool,
    /// Find related decisions by meaning (local embeddings), not just by
    /// words. Only applies while the decision log is on; the model is
    /// downloaded the first time it is turned on. Off by default.
    pub decision_meaning: bool,
    pub binary_paths: HashMap<String, String>,
    pub disabled_skill_paths: Vec<String>,
    pub skill_source_paths: Vec<String>,
    /// The Settings default from before last-used existed; it now only seeds
    /// `last_provider` for preferences saved without one.
    pub default_provider: Option<String>,
    /// Each provider's last picked model (desktop `saveDefaultModel`).
    pub default_models: HashMap<String, String>,
    /// The provider last picked in any picker or Settings → Providers
    /// (desktop `gespan.lastModel`); new sessions start there.
    pub last_provider: Option<String>,
    /// Last changed composer controls other than effort, keyed as the desktop's
    /// `gespan.lastModelSettings` (`fast`, `thinking`, `serviceTier`, model
    /// control ids). Effort is per provider in `provider_efforts`.
    pub last_model_settings: HashMap<String, String>,
    pub hidden_providers: Vec<String>,
    pub project_providers: HashMap<String, ProviderDefaults>,
    // Deleting a worktree: what its dialog starts with, for every project
    // unless `project_worktrees` says otherwise.
    pub worktree_delete_branch: bool,
    pub worktree_delete_sessions: bool,
    pub project_worktrees: HashMap<String, WorktreeDefaults>,
    pub favorite_models: Vec<ModelChoice>,
    pub recent_models: Vec<ModelChoice>,
    pub model_picker_tab: Option<String>,
    /// The last access mode picked in a composer; new chats start with it.
    pub default_access: Option<String>,
    /// Last explicit effort choice for each provider, shared across projects.
    pub provider_efforts: HashMap<String, String>,
    // Pilots
    pub pilots: bool,
    pub pilot_menu_bar_icon: bool,
    // Archive
    pub show_archived: bool,
    // Dictation: the speech model id, and custom words one per line as typed.
    pub dictation_model: String,
    pub dictation_words: String,
    // Keybindings: a changed shortcut, or `None` for a disabled one.
    pub keybindings: HashMap<String, Option<String>>,
}

pub(crate) const UI_SCALE_PERCENTS: [u32; 16] = [
    50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200,
];
/// The scale at a slider step, the largest past the end.
pub(crate) fn ui_scale_at(step: usize) -> u32 {
    UI_SCALE_PERCENTS
        .get(step)
        .or(UI_SCALE_PERCENTS.last())
        .copied()
        .unwrap_or(100)
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            sounds: true,
            notifications: false,
            project_notifications: serde_json::json!({}),
            notification_projects: serde_json::json!([]),
            file_tabs: "pane".into(),
            file_word_wrap: true,
            file_view_mode: "preview".into(),
            tab_animations: false,
            title_tabs: "all".into(),
            sidebar_group_by: "worktree".into(),
            notes: true,
            board: true,
            quick_composer: true,
            working_agents: true,
            close_to_tray: true,
            action_opens_terminal: true,
            terminal_in_panel: false,
            terminal_placement: String::new(),
            theme: "dark".into(),
            wayland_window_decorations: true,
            workspace_theme: "default".into(),
            inset_glass: true,
            accent_color: None,
            diff_palette: "default".into(),
            theme_hue: 0,
            theme_saturation: 0,
            theme_dark_lightness: 0,
            sidebar_opacity: 90,
            sidebar_blur: 7,
            body_glass: true,
            chat_background: None,
            chat_background_effect: "none".into(),
            backdrop: "desktop".into(),
            backdrop_gradient: "aurora".into(),
            chat_background_scope: "all".into(),
            chat_background_empty: 24,
            chat_background_session: 24,
            ui_scale: 100,
            show_excluded_files: false,
            transcript_layout: "chat".into(),
            anchor_prompts: true,
            paced_reveal: true,
            follow_up: "steer".into(),
            model_controls: "menu".into(),
            autocorrect: false,
            format_on_save: true,
            autosave: false,
            diff_view: "editor".into(),
            composer_mascot: true,
            empty_session_games: true,
            show_remaining_usage: false,
            mask_emails: true,
            idle_agents: 3,
            keep_awake: "off".into(),
            claude_hooks: true,
            decision_log: false,
            decision_meaning: false,
            binary_paths: HashMap::new(),
            disabled_skill_paths: Vec::new(),
            skill_source_paths: Vec::new(),
            default_provider: None,
            default_models: HashMap::new(),
            last_provider: None,
            last_model_settings: HashMap::new(),
            hidden_providers: Vec::new(),
            project_providers: HashMap::new(),
            worktree_delete_branch: false,
            worktree_delete_sessions: false,
            project_worktrees: HashMap::new(),
            favorite_models: Vec::new(),
            recent_models: Vec::new(),
            model_picker_tab: None,
            default_access: None,
            provider_efforts: HashMap::new(),
            pilots: true,
            pilot_menu_bar_icon: true,
            show_archived: false,
            dictation_model: gespan_speech::catalog::PARAKEET_V2_EN.id.into(),
            dictation_words: String::new(),
            keybindings: HashMap::new(),
        }
    }
}

/// What the top bar's tabs show. The app always shows [`TabLayout::All`];
/// the other layouts stay for the strip code that draws them, which tests
/// still drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabLayout {
    /// The current project's tabs only; switching project swaps them.
    #[cfg_attr(not(test), allow(dead_code))]
    Project,
    /// Every project's tabs, side by side, each in its project's colour.
    All,
    /// Every project's tabs, each project's together behind its chip.
    #[cfg_attr(not(test), allow(dead_code))]
    Grouped,
}

impl Preferences {
    /// The sidebar groups sessions by worktree, not by the user's folders.
    pub(crate) fn groups_by_worktree(&self) -> bool {
        self.sidebar_group_by != "folders"
    }
    /// Always every project's tabs, ungrouped, whatever `title_tabs` holds.
    pub(crate) fn tab_layout(&self) -> TabLayout {
        TabLayout::All
    }
    /// Moves a "grouped" or "this project" top bar choice, saved before the
    /// setting went, to "all": the layout the app draws for everyone now.
    /// Returns whether it changed.
    pub(crate) fn migrate_title_tabs(&mut self) -> bool {
        if self.title_tabs == "all" {
            return false;
        }
        self.title_tabs = "all".into();
        true
    }
    /// Whether deleting a worktree of `project` starts with its merged branch
    /// ticked. The dialog can still change it, for that one deletion.
    pub(crate) fn deletes_merged_branch(&self, project: &str) -> bool {
        self.project_worktrees
            .get(project)
            .and_then(|project| project.delete_branch)
            .unwrap_or(self.worktree_delete_branch)
    }
    /// As [`Self::deletes_merged_branch`], for the worktree's sessions.
    pub(crate) fn deletes_worktree_sessions(&self, project: &str) -> bool {
        self.project_worktrees
            .get(project)
            .and_then(|project| project.delete_sessions)
            .unwrap_or(self.worktree_delete_sessions)
    }

    /// "bottom", "panel" or "title".
    pub(crate) fn terminal_placement(&self) -> &str {
        match self.terminal_placement.as_str() {
            placement @ ("bottom" | "panel" | "title") => placement,
            _ if self.terminal_in_panel => "panel",
            _ => "bottom",
        }
    }

    pub(crate) fn set_terminal_placement(&mut self, placement: &str) {
        self.terminal_placement = placement.to_owned();
        self.terminal_in_panel = placement == "panel";
    }
    pub(crate) fn apply_workspace_theme(&mut self, id: String) {
        let color: gpui::Hsla = gpui::rgb(super::palette(&id, false).surface).into();
        self.theme_hue = (color.h * 360.).round() as u32;
        self.theme_saturation = (color.s * 100.).round() as u32;
        self.theme_dark_lightness = ((color.l * 100.).round() as u32).min(30);
        self.workspace_theme = id;
    }

    /// The color settings a project copies when it gets its own theme.
    pub(crate) fn project_theme(&self) -> gespan_core::project_appearance::ProjectTheme {
        gespan_core::project_appearance::ProjectTheme {
            workspace_theme: self.workspace_theme.clone(),
            accent_color: self.accent_color.clone(),
            hue: self.theme_hue,
            saturation: self.theme_saturation,
            dark_lightness: self.theme_dark_lightness,
        }
    }

    pub(crate) fn wayland_decorations(&self, compositor: &str) -> Option<gpui::WindowDecorations> {
        (compositor == "Wayland").then_some(if self.wayland_window_decorations {
            gpui::WindowDecorations::Server
        } else {
            gpui::WindowDecorations::Client
        })
    }

    /// SettingsView's Restore defaults: the Appearance page only.
    pub(crate) fn restore_appearance(&mut self) {
        let d = Self::default();
        self.backdrop = d.backdrop.clone();
        self.backdrop_gradient = d.backdrop_gradient.clone();
        self.theme = d.theme;
        self.wayland_window_decorations = d.wayland_window_decorations;
        self.accent_color = d.accent_color;
        self.workspace_theme = d.workspace_theme;
        self.sidebar_opacity = d.sidebar_opacity;
        self.sidebar_blur = d.sidebar_blur;
        self.theme_hue = d.theme_hue;
        self.theme_saturation = d.theme_saturation;
        self.theme_dark_lightness = d.theme_dark_lightness;
        self.body_glass = d.body_glass;
        self.inset_glass = d.inset_glass;
        self.show_excluded_files = d.show_excluded_files;
        self.chat_background_empty = d.chat_background_empty;
        self.chat_background_session = d.chat_background_session;
        self.chat_background_scope = d.chat_background_scope;
        self.diff_palette = d.diff_palette;
        self.chat_background_effect = d.chat_background_effect;
        self.chat_background = d.chat_background;
        self.ui_scale = d.ui_scale;
    }
}

/// [`Preferences::apply_last_controls`] for work holding only the controls:
/// the chosen model is looked up in the cached catalog by `settings.account`
/// and `settings.model`, so set those first.
pub(crate) fn apply_last_controls_to(
    last: &HashMap<String, String>,
    settings: &mut gespan_core::agent::Settings,
    kind: gespan_core::provider::Kind,
) {
    let model =
        gespan_core::catalog::cached_models_for(kind, &settings.account).and_then(|models| {
            match settings.model.as_deref() {
                Some(id) => models
                    .into_iter()
                    .find(|m| m.id == id || m.alias_target.as_deref() == Some(id)),
                None => {
                    let default = models.iter().position(|m| m.default).unwrap_or(0);
                    models.into_iter().nth(default)
                }
            }
        });
    apply_controls(last, settings, kind, model.as_ref());
}

/// Merges remembered controls only where the chosen model defines them with
/// a valid value (desktop `mergeModelSettings`). Without a catalog, only the
/// provider's `settings_before_catalog` apply; anything else is dropped.
/// Effort lives in `provider_efforts` and is never merged here.
pub(crate) fn apply_controls(
    last: &HashMap<String, String>,
    settings: &mut gespan_core::agent::Settings,
    kind: gespan_core::provider::Kind,
    model: Option<&gespan_core::catalog::Model>,
) {
    let boolean = |value: &str| matches!(value, "true" | "false");
    let before_catalog = &kind.provider().descriptor().settings_before_catalog;
    for (key, value) in last {
        let key = key.as_str();
        if matches!(
            key,
            "effort" | "reasoning" | "reasoningEffort" | "reasoning_effort"
        ) {
            continue;
        }
        match model {
            Some(model) => match key {
                "fast" if model.fast && boolean(value) => settings.fast = value == "true",
                "thinking" if model.thinking && boolean(value) => {
                    settings.thinking = value.parse().ok()
                }
                "serviceTier" if model.tiers.iter().any(|(id, _)| id == value) => {
                    settings.service_tier = Some(value.clone())
                }
                _ if model
                    .controls
                    .iter()
                    .any(|c| c.id == key && c.choices.iter().any(|(v, _)| v == value)) =>
                {
                    settings.model_settings.insert(key.into(), value.clone());
                }
                _ => {}
            },
            None if before_catalog.iter().any(|k| k == key) => match key {
                "fast" if boolean(value) => settings.fast = value == "true",
                "thinking" if boolean(value) => settings.thinking = value.parse().ok(),
                "fast" | "thinking" => {}
                "serviceTier" => settings.service_tier = Some(value.clone()),
                _ => {
                    settings.model_settings.insert(key.into(), value.clone());
                }
            },
            None => {}
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ProviderDefaults {
    pub provider: Option<String>,
    pub models: HashMap<String, String>,
    pub hidden: Vec<String>,
}

/// A project's own answers. `None` follows the app's setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WorktreeDefaults {
    pub delete_branch: Option<bool>,
    pub delete_sessions: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModelChoice {
    pub provider: String,
    pub model: Option<String>,
}

impl gpui::Global for Preferences {}
impl Preferences {
    /// The last used provider; older preferences fall back to their default.
    pub(crate) fn last_used_provider(&self) -> Option<gespan_core::provider::Kind> {
        self.last_provider
            .as_deref()
            .or(self.default_provider.as_deref())
            .and_then(gespan_core::provider::Kind::parse)
    }
    /// A user's pick in any picker: it becomes the last used provider, and the
    /// model that provider's last model (`None`, its Default, forgets it).
    pub(crate) fn remember_choice(
        &mut self,
        kind: gespan_core::provider::Kind,
        model: Option<String>,
    ) {
        self.last_provider = Some(kind.id().into());
        match model {
            Some(model) => self.default_models.insert(kind.id().into(), model),
            None => self.default_models.remove(kind.id()),
        };
    }
    /// Settings → Providers "Use by default": also the last used choice.
    pub(crate) fn use_by_default(&mut self, kind: gespan_core::provider::Kind) {
        self.default_provider = Some(kind.id().into());
        self.last_provider = Some(kind.id().into());
    }
    /// A composer control changed; `None` clears it.
    pub(crate) fn remember_control(&mut self, key: &str, value: Option<String>) {
        match value {
            Some(value) => self.last_model_settings.insert(key.into(), value),
            None => self.last_model_settings.remove(key),
        };
    }
    /// Merges the last used controls the chosen model supports into a new
    /// session's settings (desktop `preferredModelSettings`).
    pub(crate) fn apply_last_controls(
        &self,
        settings: &mut gespan_core::agent::Settings,
        kind: gespan_core::provider::Kind,
    ) {
        apply_last_controls_to(&self.last_model_settings, settings, kind);
    }
    pub(crate) fn hidden_for(&self, project: &str) -> Vec<String> {
        let mut hidden = self.hidden_providers.clone();
        if let Some(settings) = self.project_providers.get(project) {
            hidden.extend(settings.hidden.clone());
        }
        hidden.sort();
        hidden.dedup();
        hidden
    }
}

#[cfg(test)]
mod keep_awake_tests {
    use super::Preferences;
    use gespan_keep_awake::Mode;

    #[test]
    fn saved_preferences_from_before_keep_awake_load_as_off() {
        let old: Preferences = serde_json::from_str(r#"{"idle_agents":2}"#).unwrap();
        assert_eq!(old.idle_agents, 2);
        assert_eq!(Mode::parse(&old.keep_awake), Some(Mode::Off));
        let saved: Preferences =
            serde_json::from_str(r#"{"keep_awake":"agents_running"}"#).unwrap();
        assert_eq!(Mode::parse(&saved.keep_awake), Some(Mode::AgentsRunning));
    }
}

#[cfg(test)]
mod last_controls_tests {
    use super::apply_controls;
    use gespan_core::agent::Settings;
    use gespan_core::catalog::{Model, ModelControl};
    use gespan_core::provider::Kind;
    use std::collections::HashMap;

    fn model(fast: bool, tiers: &[&str], controls: &[(&str, &[&str])]) -> Model {
        Model {
            id: "m".into(),
            name: "M".into(),
            alias_target: None,
            efforts: Vec::new(),
            default_effort: None,
            fast,
            thinking: false,
            default: true,
            tiers: tiers
                .iter()
                .map(|t| (t.to_string(), t.to_string()))
                .collect(),
            controls: controls
                .iter()
                .map(|(id, choices)| ModelControl {
                    id: id.to_string(),
                    name: id.to_string(),
                    current: String::new(),
                    choices: choices
                        .iter()
                        .map(|c| (c.to_string(), c.to_string()))
                        .collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn remembered_controls_apply_only_where_the_model_supports_them() {
        let last: HashMap<String, String> = [
            ("fast", "true"),
            ("thinking", "true"),
            ("context", "1m"),
            ("serviceTier", "flex"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
        let apply = |kind: Kind, model: Option<&Model>| {
            let mut settings = Settings::default();
            apply_controls(&last, &mut settings, kind, model);
            settings
        };
        // A Cursor model defining a boolean thinking control and other
        // context sizes: only the valid thinking value carries over.
        let cursor = model(
            false,
            &[],
            &[("thinking", &["false", "true"]), ("context", &["200k"])],
        );
        let s = apply(Kind::Cursor, Some(&cursor));
        assert_eq!(
            s.model_settings,
            HashMap::from([("thinking".into(), "true".into())])
        );
        assert!(!s.fast && s.thinking.is_none() && s.service_tier.is_none());
        // A model with fast and the remembered tier takes both.
        let codex = model(true, &["flex"], &[]);
        let s = apply(Kind::Codex, Some(&codex));
        assert!(s.fast);
        assert_eq!(s.service_tier.as_deref(), Some("flex"));
        assert!(s.model_settings.is_empty());
        // No catalog yet: only the provider's known controls.
        let s = apply(Kind::Claude, None);
        assert!(s.fast);
        assert_eq!(s.thinking, Some(true));
        assert_eq!(s.model_settings["context"], "1m");
        assert_eq!(s.service_tier, None, "Claude has no service tier");
        // Codex keeps its tier, and none of Claude's controls.
        let s = apply(Kind::Codex, None);
        assert_eq!(s.service_tier.as_deref(), Some("flex"));
        assert!(!s.fast && s.thinking.is_none() && s.model_settings.is_empty());
        for unknown in [Kind::Omp, Kind::Pi, Kind::Cursor, Kind::Kiro] {
            let s = apply(unknown, None);
            assert!(!s.fast, "{unknown:?}");
            assert_eq!(s.thinking, None, "{unknown:?}");
            assert!(s.model_settings.is_empty(), "{unknown:?}");
        }
        // A level-valued thinking (Pi, Omp) is not Claude's boolean.
        let pi = model(false, &[], &[("thinking", &["low", "high"])]);
        assert!(apply(Kind::Pi, Some(&pi)).model_settings.is_empty());
    }
}

#[cfg(test)]
mod decoration_tests {
    use super::Preferences;

    #[test]
    fn decoration_requests_are_scoped_to_the_wayland_backend() {
        for enabled in [true, false] {
            let prefs = Preferences {
                wayland_window_decorations: enabled,
                ..Default::default()
            };
            for compositor in ["X11", "Headless", ""] {
                assert_eq!(prefs.wayland_decorations(compositor), None);
            }
            assert_eq!(
                prefs.wayland_decorations("Wayland"),
                Some(if enabled {
                    gpui::WindowDecorations::Server
                } else {
                    gpui::WindowDecorations::Client
                })
            );
        }
    }

    #[test]
    fn decorations_default_persist_and_restore() {
        let mut prefs: Preferences = serde_json::from_str("{}").unwrap();
        assert!(prefs.wayland_window_decorations);
        prefs.wayland_window_decorations = false;
        let saved = serde_json::to_string(&prefs).unwrap();
        let mut restored: Preferences = serde_json::from_str(&saved).unwrap();
        assert!(!restored.wayland_window_decorations);
        restored.restore_appearance();
        assert!(restored.wayland_window_decorations);
    }
}

#[cfg(test)]
mod worktree_default_tests {
    use super::*;

    #[test]
    fn a_project_overrides_the_app_and_otherwise_follows_it() {
        let mut prefs = Preferences::default();
        assert!(
            !prefs.deletes_merged_branch("/a"),
            "keeps things by default"
        );
        assert!(!prefs.deletes_worktree_sessions("/a"));
        prefs.worktree_delete_branch = true;
        assert!(prefs.deletes_merged_branch("/a"));
        prefs.project_worktrees.insert(
            "/a".into(),
            WorktreeDefaults {
                delete_branch: Some(false),
                delete_sessions: Some(true),
            },
        );
        assert!(!prefs.deletes_merged_branch("/a"));
        assert!(prefs.deletes_worktree_sessions("/a"));
        assert!(prefs.deletes_merged_branch("/b"), "only that project");
        assert!(!prefs.deletes_worktree_sessions("/b"));
    }

    #[test]
    fn a_project_setting_survives_saving() {
        let mut prefs = Preferences::default();
        prefs.project_worktrees.insert(
            "/a".into(),
            WorktreeDefaults {
                delete_branch: Some(true),
                delete_sessions: None,
            },
        );
        let saved = serde_json::to_string(&prefs).unwrap();
        let read: Preferences = serde_json::from_str(&saved).unwrap();
        assert!(read.deletes_merged_branch("/a"));
        assert!(!read.deletes_worktree_sessions("/a"));
    }
}

/// A backdrop gradient: its id, name and the two colours it blends.
pub(crate) const BACKDROPS: [(&str, &str, u32, u32); 3] = [
    ("aurora", "Aurora", 0x8f64f6, 0x459bf7),
    ("dusk", "Dusk", 0xf2a6ba, 0x8f64f6),
    ("dune", "Dune", 0xf0d696, 0xf2a6ba),
];

/// The gradient to paint behind the glass, if any: only with Gradient
/// chosen, and only where the window is see-through (dark theme on a glass
/// platform). Light themes keep their opaque window.
pub(crate) fn backdrop_colors(p: &Preferences, glass: bool) -> Option<(u32, u32)> {
    if !glass || p.backdrop != "gradient" {
        return None;
    }
    BACKDROPS
        .iter()
        .find(|(id, ..)| *id == p.backdrop_gradient)
        .or(BACKDROPS.first())
        .map(|&(_, _, a, b)| (a, b))
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn a_saved_grouped_or_this_project_choice_moves_to_all_projects() {
        for saved in ["grouped", "project", "", "unknown"] {
            let mut prefs = Preferences {
                title_tabs: saved.into(),
                ..Preferences::default()
            };
            assert!(prefs.migrate_title_tabs(), "{saved:?}");
            assert_eq!(prefs.title_tabs, "all", "{saved:?}");
            // Nothing else moves with it.
            assert_eq!(
                prefs,
                Preferences {
                    title_tabs: "all".into(),
                    ..Preferences::default()
                }
            );
        }
        let mut prefs = Preferences::default();
        assert_eq!(prefs.title_tabs, "all");
        assert!(!prefs.migrate_title_tabs(), "already on all projects");
    }

    #[test]
    fn decision_log_is_opt_in() {
        assert!(!Preferences::default().decision_log);
        // Preferences saved before the setting existed keep it off.
        let saved: Preferences = serde_json::from_str(r#"{"claude_hooks":false}"#).unwrap();
        assert!(!saved.decision_log);
        let on: Preferences = serde_json::from_str(r#"{"decision_log":true}"#).unwrap();
        assert!(on.decision_log);
    }

    #[test]
    fn related_by_meaning_is_opt_in_and_needs_the_log() {
        assert!(!Preferences::default().decision_meaning);
        let saved: Preferences = serde_json::from_str(r#"{"decision_log":true}"#).unwrap();
        assert!(!saved.decision_meaning, "saved before it existed: off");
        let both: Preferences =
            serde_json::from_str(r#"{"decision_log":true,"decision_meaning":true}"#).unwrap();
        assert!(both.decision_meaning);
        assert!(crate::decision_log::meaning_wanted(&both));
        let log_off: Preferences =
            serde_json::from_str(r#"{"decision_log":false,"decision_meaning":true}"#).unwrap();
        assert!(!crate::decision_log::meaning_wanted(&log_off));
    }
}
