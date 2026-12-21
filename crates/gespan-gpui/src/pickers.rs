// The pickers that open as flyouts beside a menu row: models and projects. Each
// owns a search field; arrows and Enter in it move and pick in the list.
use crate::{input, theme::*, workspace::project_name};
use gespan_core::catalog::{self, Model};
use gespan_core::provider::{self, Kind};
use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};

/// Friendly names used before a provider's live catalog arrives.
pub(crate) const CLAUDE_MODELS: &[(&str, &str)] = &[
    ("claude-sonnet-5", "Claude Sonnet 5"),
    ("claude-opus-5", "Claude Opus 5"),
    ("claude-opus-5-5", "Claude Opus 5.5"),
    ("claude-fable-5", "Claude Fable 5"),
    ("claude-opus-4-6", "Opus 4.6"),
    ("claude-sonnet-4-6", "Sonnet 4.6"),
    ("claude-haiku-4-5", "Haiku 4.5"),
    ("claude-opus-4-5", "Opus 4.5"),
];

/// The display name for a model id; `None` is the provider's default.
pub(crate) fn model_name(kind: Kind, model: Option<&str>) -> SharedString {
    if model.is_some_and(contains_account_id) {
        return kind.label().into();
    }
    match model {
        None => kind.label().into(),
        Some("sonnet") => "Sonnet".into(),
        Some("opus") => "Opus".into(),
        Some("haiku") => "Haiku".into(),
        Some(id) => CLAUDE_MODELS
            .iter()
            .find(|(model, _)| *model == id)
            .map_or_else(
                || {
                    if let Some(name) = id.strip_prefix("gpt-") {
                        let parts = name
                            .split('-')
                            .map(|part| match part {
                                "codex" => "Codex".into(),
                                "sol" => "Sol".into(),
                                "astra" => "Astra".into(),
                                "mini" => "Mini".into(),
                                "max" => "Max".into(),
                                other => other.to_owned(),
                            })
                            .collect::<Vec<String>>()
                            .join("-");
                        format!("GPT-{parts}").into()
                    } else {
                        id.to_owned().into()
                    }
                },
                |(_, name)| (*name).into(),
            ),
    }
}

/// Account metadata is never a model label, including stale fixture responses.
pub(crate) fn model_display_name(kind: Kind, id: &str, name: &str) -> SharedString {
    if name.trim().is_empty() || contains_account_id(name) {
        model_name(kind, Some(id))
    } else {
        name.to_owned().into()
    }
}
/// A model's name from a cached catalog, else its friendly fallback.
pub(crate) fn cached_model_name(kind: Kind, id: Option<&str>) -> SharedString {
    id.and_then(|id| catalog::cached_name(kind, id).map(|name| model_display_name(kind, id, &name)))
        .unwrap_or_else(|| model_name(kind, id))
}
/// saveRecentModelChoice: the pick moves to the front of the six recents.
pub(crate) fn remember_model(kind: Kind, model: Option<String>, cx: &mut gpui::App) {
    if cx.has_global::<crate::settings::Preferences>() {
        cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
            let choice = crate::settings::ModelChoice {
                provider: kind.id().into(),
                model,
            };
            prefs.recent_models.retain(|old| old != &choice);
            prefs.recent_models.insert(0, choice);
            prefs.recent_models.truncate(6);
        });
    }
}
/// A user's pick in a session or Pilot chat picker, the quick composer or a
/// phone: new sessions start on it (desktop `saveLastModelChoice`).
pub(crate) fn remember_last_used(kind: Kind, model: Option<String>, cx: &mut gpui::App) {
    if cx.has_global::<crate::settings::Preferences>() {
        cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
            prefs.remember_choice(kind, model)
        });
    }
}
fn contains_account_id(value: &str) -> bool {
    value.match_indices("account-").any(|(offset, _)| {
        let tail = &value[offset + "account-".len()..];
        let end = tail
            .find(|c: char| !c.is_ascii_hexdigit() && c != '-')
            .unwrap_or(tail.len());
        let token = tail[..end].trim_end_matches('-');
        let canonical = token.len() == 36
            && token.bytes().enumerate().all(|(i, b)| {
                if [8, 13, 18, 23].contains(&i) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            });
        (token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())) || canonical
    })
}

#[cfg(test)]
mod model_label_tests {
    use super::*;

    #[gpui::test]
    fn claude_lists_no_models_it_has_not_discovered(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let list = cx
                .new(|cx| ModelList::new_for(Kind::Claude, None, "/work", Default::default(), cx));
            list.update(cx, |list, cx| {
                list.tab = ModelTab::Harness(Kind::Claude);
                let entries = list.entries(cx);
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].id, None);
                assert_eq!(entries[0].name.as_ref(), "Default");
            });
        });
    }

    #[gpui::test]
    fn claude_shows_what_discovery_found(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let list = cx
                .new(|cx| ModelList::new_for(Kind::Claude, None, "/work", Default::default(), cx));
            list.update(cx, |list, cx| {
                list.tab = ModelTab::Harness(Kind::Claude);
                list.catalogs = vec![(
                    Kind::Claude,
                    vec![Model {
                        id: "claude-opus-5-5".into(),
                        name: "Opus 5.5".into(),
                        alias_target: None,
                        efforts: Vec::new(),
                        default_effort: None,
                        fast: false,
                        thinking: false,
                        default: false,
                        tiers: Vec::new(),
                        controls: Vec::new(),
                    }],
                )];
                let ids: Vec<_> = list.entries(cx).into_iter().map(|entry| entry.id).collect();
                assert_eq!(ids, [None, Some("claude-opus-5-5".into())]);
            });
        });
    }

    #[gpui::test]
    fn a_chosen_claude_model_stays_listed_when_discovery_finds_nothing(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| {
            let list = cx.new(|cx| {
                ModelList::new_for(
                    Kind::Claude,
                    Some("sonnet".into()),
                    "/work",
                    Default::default(),
                    cx,
                )
            });
            list.update(cx, |list, cx| {
                list.tab = ModelTab::Harness(Kind::Claude);
                let ids: Vec<_> = list.entries(cx).into_iter().map(|entry| entry.id).collect();
                assert_eq!(ids, [None, Some("sonnet".into())]);
            });
        });
    }

    #[gpui::test]
    fn remote_model_availability_comes_from_the_host(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let list = cx.new(|cx| {
                ModelList::new_for(
                    Kind::Codex,
                    None,
                    "remote://env/home/code",
                    Default::default(),
                    cx,
                )
                .hide_providers(vec!["claude".into()])
            });
            list.update(cx, |list, cx| {
                list.remote_providers = Some(vec![Kind::Claude]);
                list.missing = vec![Kind::Codex];
                list.tab = ModelTab::Harness(Kind::Claude);
                assert!(list.hidden.is_empty());
                assert!(list.enabled(Kind::Claude));
                assert!(!list.enabled(Kind::Codex));
                assert!(!list.enabled(Kind::Cursor));
                // Until its host catalog arrives, no local Claude aliases
                // are advertised as available remote models.
                let entries = list.entries(cx);
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].id, None);
            });
        });
    }

    #[gpui::test]
    fn picker_lists_only_installed_providers_after_detection(cx: &mut gpui::TestAppContext) {
        use crate::installed_providers::InstalledProviders;
        let list = cx.update(|cx| {
            cx.new(|cx| ModelList::new_for(Kind::Codex, None, "/work", Default::default(), cx))
        });
        // Before detection finishes nothing is hidden, so nothing flashes.
        list.read_with(cx, |list, _| {
            assert_eq!(list.listed_providers(), Kind::ALL.to_vec());
            assert!(list.enabled(Kind::Hermes));
        });

        // Detection lands while the picker is open: only installed CLIs stay,
        // plus the session's own provider.
        cx.update(|cx| cx.set_global(InstalledProviders::probed([Kind::Kiro, Kind::Claude])));
        list.read_with(cx, |list, _| {
            assert_eq!(
                list.listed_providers(),
                vec![Kind::Claude, Kind::Codex, Kind::Kiro]
            );
            assert!(!list.enabled(Kind::Hermes));
            assert!(list.enabled(Kind::Kiro));
        });

        // A picker opened after detection starts filtered, and a hidden
        // provider stays hidden even when installed.
        let later = cx.update(|cx| {
            cx.new(|cx| {
                ModelList::new_for(Kind::Kiro, None, "/work", Default::default(), cx)
                    .hide_providers(vec!["claude".into()])
            })
        });
        later.read_with(cx, |list, _| {
            assert_eq!(list.listed_providers(), vec![Kind::Kiro])
        });

        // A newly installed CLI shows up without reopening.
        cx.update(|cx| cx.set_global(InstalledProviders::probed([Kind::Kiro, Kind::Grok])));
        later.read_with(cx, |list, _| {
            assert_eq!(list.listed_providers(), vec![Kind::Grok, Kind::Kiro])
        });
    }

    #[gpui::test]
    fn kiro_default_entry_names_the_model_kiro_picks(cx: &mut gpui::TestAppContext) {
        let model = |id: &str, name: &str, default: bool| gespan_core::catalog::Model {
            id: id.into(),
            name: name.into(),
            alias_target: None,
            efforts: Vec::new(),
            default_effort: None,
            fast: false,
            thinking: false,
            default,
            tiers: Vec::new(),
            controls: Vec::new(),
        };
        cx.update(|cx| {
            let list =
                cx.new(|cx| ModelList::new_for(Kind::Kiro, None, "/work", Default::default(), cx));
            list.update(cx, |list, cx| {
                // Before the catalog arrives the entry stays generic.
                assert_eq!(list.entries(cx)[0].name.as_ref(), "Default");
                list.catalogs.push((
                    Kind::Kiro,
                    vec![
                        model("default", "Kiro default (Auto)", false),
                        model("auto", "Auto", true),
                        model("claude-haiku-4.5", "Claude Haiku 4.5", false),
                    ],
                ));
                let entries = list.entries(cx);
                assert_eq!(entries[0].id, None);
                assert_eq!(entries[0].name.as_ref(), "Default (Auto)");
                let ids: Vec<_> = entries.iter().map(|e| e.id.as_deref()).collect();
                assert_eq!(ids, [None, Some("auto"), Some("claude-haiku-4.5")]);
            });
        });
    }

    #[test]
    fn account_metadata_never_becomes_a_model_label() {
        for id in [
            "account-de37caea9106642f26b59835a2e9aa4f",
            "fixture-account-de37caea-9106-642f-26b5-9835a2e9aa4f",
        ] {
            let label = format!("{id} model");
            assert_eq!(model_name(Kind::Codex, Some(id)).as_ref(), "Codex");
            assert_eq!(
                model_display_name(Kind::Codex, id, &label).as_ref(),
                "Codex"
            );
            assert_eq!(
                model_display_name(Kind::Codex, "gpt-6.1-sol", &label).as_ref(),
                "GPT-6.1-Sol"
            );
        }
        assert_eq!(
            model_display_name(Kind::Codex, "custom-model", "My custom model").as_ref(),
            "My custom model"
        );
        assert_eq!(
            model_name(Kind::Codex, Some("custom-model")).as_ref(),
            "custom-model"
        );
    }

    #[gpui::test]
    fn remembered_favorites_and_recents_keep_provider_identity_and_busy_rules(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| {
            let prefs = crate::settings::Preferences {
                model_picker_tab: Some("favorites".into()),
                favorite_models: vec![
                    crate::settings::ModelChoice {
                        provider: "codex".into(),
                        model: Some("gpt-saved".into()),
                    },
                    crate::settings::ModelChoice {
                        provider: "claude".into(),
                        model: Some("opus".into()),
                    },
                ],
                recent_models: vec![crate::settings::ModelChoice {
                    provider: "codex".into(),
                    model: Some("gpt-recent".into()),
                }],
                ..Default::default()
            };
            cx.set_global(prefs);
            let list = cx.new(|cx| {
                ModelList::new_for(
                    Kind::Codex,
                    Some("gpt-saved".into()),
                    "/work",
                    Default::default(),
                    cx,
                )
                .allow_provider_switch(false)
            });
            let favorites = list.read(cx).entries(cx);
            assert_eq!(favorites.len(), 2);
            assert_eq!(favorites[0].kind, Kind::Codex);
            assert!(favorites[0].enabled);
            assert_eq!(favorites[1].kind, Kind::Claude);
            assert!(!favorites[1].enabled);
            list.update(cx, |list, _| list.tab = ModelTab::Harness(Kind::Codex));
            let rows = list.read(cx).entries(cx);
            assert_eq!(rows[1].id.as_deref(), Some("gpt-recent"));
            assert_eq!(rows[2].id.as_deref(), Some("gpt-saved"));
            assert_eq!(list.read(cx).current_index(cx), 2);
        });
    }
}

fn search_field<T: 'static>(
    label: &'static str,
    placeholder: &'static str,
    placeholder_alpha: f32,
    cx: &mut Context<T>,
) -> Entity<input::Input> {
    cx.new(|cx| input::Input::field(label, placeholder, content(placeholder_alpha), cx))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelTab {
    Favorites,
    Harness(Kind),
}

struct ModelEntry {
    kind: Kind,
    id: Option<String>,
    name: SharedString,
    enabled: bool,
}

/// The model the next turn uses; `None` is the provider's default.
pub(crate) struct ModelPicked(pub Kind, pub Option<String>);

/// ModelFlyout: providers down a rail on the left, a search field over the
/// selected provider's models on the right. Switching providers is available
/// between turns.
pub(crate) struct ModelList {
    provider: Kind,
    remote_project: Option<String>,
    remote_providers: Option<Vec<Kind>>,
    current: Option<String>,
    profiles: std::collections::HashMap<Kind, gespan_core::accounts::Profile>,
    catalogs: Vec<(Kind, Vec<Model>)>,
    errors: Vec<(Kind, String)>,
    loading: Vec<Kind>,
    missing: Vec<Kind>,
    switch_allowed: bool,
    hidden: Vec<String>,
    /// Providers as tabs above the search and list.
    quick: bool,
    tab: ModelTab,
    highlighted: usize,
    search: Entity<input::Input>,
    _changed: Subscription,
    _installed: Subscription,
}
impl EventEmitter<ModelPicked> for ModelList {}
impl ModelList {
    pub(crate) fn new_for(
        provider: Kind,
        current: Option<String>,
        project: &str,
        profile: gespan_core::accounts::Profile,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut profiles = crate::accounts::get(cx)
            .map(|center| {
                Kind::ALL
                    .into_iter()
                    .map(|kind| (kind, center.read(cx).selected(kind, project)))
                    .collect::<std::collections::HashMap<_, _>>()
            })
            .unwrap_or_default();
        profiles.insert(provider, profile);
        let search = search_field("Search models", "Search models", 0.4, cx);
        let changed = cx.subscribe(&search, |this, _, _: &input::Changed, cx| {
            this.highlighted = this.current_index(cx);
            cx.notify();
        });
        let mut list = Self {
            provider,
            remote_project: gespan_core::remote::parse_remote_path(project)
                .map(|_| project.to_owned()),
            remote_providers: None,
            current,
            profiles,
            catalogs: Vec::new(),
            errors: Vec::new(),
            loading: Vec::new(),
            missing: Vec::new(),
            switch_allowed: true,
            hidden: Vec::new(),
            quick: false,
            tab: cx
                .try_global::<crate::settings::Preferences>()
                .and_then(|prefs| prefs.model_picker_tab.as_deref())
                .map(|tab| {
                    if tab == "favorites" {
                        ModelTab::Favorites
                    } else {
                        ModelTab::Harness(Kind::parse(tab).unwrap_or(provider))
                    }
                })
                .unwrap_or(ModelTab::Harness(provider)),
            highlighted: 0,
            search,
            _changed: changed,
            _installed: cx.observe_global::<crate::installed_providers::InstalledProviders>(
                |this, cx| {
                    this.sync_installed(cx);
                    cx.notify();
                },
            ),
        };
        list.highlighted = list.current_index(cx);
        list.sync_installed(cx);
        list.probe_installed(cx);
        list.discover(
            match list.tab {
                ModelTab::Harness(kind) => kind,
                ModelTab::Favorites => provider,
            },
            cx,
        );
        list
    }
    pub(crate) fn hide_providers(mut self, hidden: Vec<String>) -> Self {
        if self.remote_project.is_some() {
            return self;
        }
        if let ModelTab::Harness(kind) = self.tab
            && kind != self.provider
            && hidden.iter().any(|id| id == kind.id())
        {
            self.tab = ModelTab::Favorites;
        }
        self.hidden = hidden;
        self
    }
    /// The quick composer's inline selector: providers in a row of tabs,
    /// a favorite star on every model, and no hover-to-switch.
    pub(crate) fn quick(mut self, cx: &mut Context<Self>) -> Self {
        self.quick = true;
        self.search.update(cx, |search, cx| {
            search.set_placeholder("Search models…", cx)
        });
        self
    }
    /// Follow a pick made through this list, keeping it open.
    pub(crate) fn set_current(
        &mut self,
        kind: Kind,
        model: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.provider = kind;
        self.current = model;
        cx.notify();
    }
    /// The live catalog entry behind a choice, once discovery has run.
    pub(crate) fn catalog_model(&self, kind: Kind, id: Option<&str>) -> Option<&Model> {
        let models = &self.catalogs.iter().find(|(k, _)| *k == kind)?.1;
        match id {
            Some(id) => models.iter().find(|m| m.id == id),
            None => models.iter().find(|m| m.default).or(models.first()),
        }
    }
    fn favorite(&self, kind: Kind, id: Option<&str>, cx: &gpui::App) -> bool {
        cx.try_global::<crate::settings::Preferences>()
            .is_some_and(|prefs| {
                prefs
                    .favorite_models
                    .iter()
                    .any(|c| c.provider == kind.id() && c.model.as_deref() == id)
            })
    }
    fn toggle_favorite(&mut self, kind: Kind, id: Option<String>, cx: &mut Context<Self>) {
        if !cx.has_global::<crate::settings::Preferences>() {
            return;
        }
        cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
            let before = prefs.favorite_models.len();
            prefs
                .favorite_models
                .retain(|c| !(c.provider == kind.id() && c.model == id));
            if prefs.favorite_models.len() == before {
                prefs.favorite_models.push(crate::settings::ModelChoice {
                    provider: kind.id().into(),
                    model: id,
                });
            }
        });
        cx.notify();
    }
    pub(crate) fn allow_provider_switch(mut self, allowed: bool) -> Self {
        self.switch_allowed = allowed;
        self
    }
    /// The app's detected CLIs (none hidden before detection finishes).
    fn sync_installed(&mut self, cx: &mut Context<Self>) {
        if self.remote_project.is_some() {
            return;
        }
        let known = crate::installed_providers::snapshot(cx);
        if !known.is_probed() {
            return;
        }
        self.missing = Kind::ALL
            .into_iter()
            .filter(|kind| !known.installed(*kind))
            .collect();
        if let ModelTab::Harness(selected) = self.tab
            && selected != self.provider
            && self.missing.contains(&selected)
        {
            self.tab = ModelTab::Harness(self.provider);
        }
        if self.query(cx).is_empty() {
            self.highlighted = self.current_index(cx);
        }
    }
    /// The providers down the rail: once detection ran, only installed ones,
    /// and never a hidden one. The session's own provider always stays.
    fn listed_providers(&self) -> Vec<Kind> {
        Kind::ALL
            .into_iter()
            .filter(|kind| {
                if self.remote_project.is_some() {
                    *kind == self.provider
                        || self
                            .remote_providers
                            .as_ref()
                            .is_some_and(|providers| providers.contains(kind))
                } else {
                    *kind == self.provider
                        || (!self.hidden.iter().any(|id| id == kind.id())
                            && !self.missing.contains(kind))
                }
            })
            .collect()
    }
    /// Hide providers whose CLI isn't installed once the probe settles. The
    /// session's own provider always stays.
    fn probe_installed(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) || self.remote_project.is_some() {
            return;
        }
        let work = cx.background_executor().spawn(async move {
            Kind::ALL
                .into_iter()
                .filter(|kind| gespan_core::provider::resolve(*kind).is_none())
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let missing = work.await;
            let _ = this.update(cx, |this, cx| {
                for kind in missing {
                    if !this.missing.contains(&kind) {
                        this.missing.push(kind);
                    }
                }
                if let ModelTab::Harness(selected) = this.tab
                    && selected != this.provider
                    && this.missing.contains(&selected)
                {
                    this.tab = ModelTab::Harness(this.provider);
                }
                if this.query(cx).is_empty() {
                    this.highlighted = this.current_index(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn discover(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if cfg!(test) || self.loading.contains(&kind) {
            return;
        }
        if let Some(project) = self.remote_project.clone() {
            self.loading = Kind::ALL.to_vec();
            let work = cx
                .background_executor()
                .spawn(async move { catalog::remote_catalog(&project) });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                let _ = this.update(cx, |this, cx| {
                    this.loading.clear();
                    match result {
                        Ok(catalog) => {
                            this.missing = Kind::ALL
                                .into_iter()
                                .filter(|kind| !catalog.providers.contains(kind))
                                .collect();
                            this.remote_providers = Some(catalog.providers);
                            this.catalogs = catalog.models.into_iter().collect();
                            this.errors = catalog.errors.into_iter().collect();
                            if let ModelTab::Harness(selected) = this.tab
                                && this.missing.contains(&selected)
                                && selected != this.provider
                            {
                                this.tab = ModelTab::Harness(this.provider);
                            }
                        }
                        Err(error) => {
                            this.errors = Kind::ALL
                                .into_iter()
                                .map(|kind| (kind, error.clone()))
                                .collect();
                        }
                    }
                    this.highlighted = this.current_index(cx);
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        self.loading.push(kind);
        self.errors.retain(|(k, _)| *k != kind);
        let work = cx.background_executor().spawn({
            let profile = self.profiles.get(&kind).cloned().unwrap_or_default();
            async move {
                let result = catalog::models_for(kind, &profile);
                // Missing is a fact about the binary, not about the message it
                // produced. Resolve on the worker so the UI never probes paths.
                let missing = result.is_err() && provider::resolve(kind).is_none();
                (result, missing)
            }
        });
        cx.spawn(async move |this, cx| {
            let (result, missing) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.loading.retain(|k| *k != kind);
                match result {
                    Ok(models) => {
                        this.catalogs.retain(|(k, _)| *k != kind);
                        this.catalogs.push((kind, models));
                    }
                    Err(error) => this.errors.push((kind, error)),
                }
                this.missing.retain(|k| *k != kind);
                if missing {
                    this.missing.push(kind);
                }
                if this.query(cx).is_empty() {
                    this.highlighted = this.current_index(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn search_focus(&self, cx: &gpui::App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
    fn query(&self, cx: &gpui::App) -> String {
        self.search.read(cx).content.to_lowercase()
    }
    fn entries(&self, cx: &gpui::App) -> Vec<ModelEntry> {
        let ModelTab::Harness(kind) = self.tab else {
            let query = self.query(cx);
            return cx
                .try_global::<crate::settings::Preferences>()
                .into_iter()
                .flat_map(|prefs| &prefs.favorite_models)
                .filter_map(|choice| {
                    let kind = Kind::parse(&choice.provider)?;
                    if kind != self.provider && self.hidden.iter().any(|id| id == kind.id()) {
                        return None;
                    }
                    let name = self.saved_model_name(kind, choice.model.as_deref());
                    let name: SharedString = format!("{} · {}", kind.label(), name).into();
                    if !query.is_empty() && !name.to_lowercase().contains(&query) {
                        return None;
                    }
                    Some(ModelEntry {
                        kind,
                        id: choice.model.clone(),
                        name,
                        enabled: self.enabled(kind),
                    })
                })
                .collect();
        };
        let enabled = self.enabled(kind);
        let catalog = self.catalogs.iter().find(|(k, _)| *k == kind);
        // Kiro's own settings pick its model; say which one that is.
        let resolved = (kind == Kind::Kiro)
            .then(|| catalog?.1.iter().find(|m| m.default && m.id != "default"))
            .flatten();
        let mut entries = vec![ModelEntry {
            kind,
            id: None,
            name: resolved.map_or_else(
                || "Default".into(),
                |model| format!("Default ({})", model.name).into(),
            ),
            enabled,
        }];
        if let Some(prefs) = cx.try_global::<crate::settings::Preferences>() {
            for choice in &prefs.recent_models {
                if choice.provider == kind.id()
                    && choice.model.is_some()
                    && !entries.iter().any(|entry| entry.id == choice.model)
                {
                    entries.push(ModelEntry {
                        kind,
                        id: choice.model.clone(),
                        name: self.saved_model_name(kind, choice.model.as_deref()),
                        enabled,
                    });
                }
            }
        }
        if let Some((_, catalog)) = catalog {
            let additional: Vec<_> = catalog
                .iter()
                .filter(|model| {
                    model.id != "default"
                        && !entries
                            .iter()
                            .any(|entry| entry.id.as_deref() == Some(model.id.as_str()))
                })
                .map(|model| ModelEntry {
                    kind,
                    id: Some(model.id.clone()),
                    name: model_display_name(kind, &model.id, &model.name),
                    enabled,
                })
                .collect();
            entries.extend(additional);
        }
        // An override from the environment that the catalog doesn't name.
        if kind == self.provider
            && let Some(id) = &self.current
            && !entries.iter().any(|e| e.id.as_ref() == Some(id))
        {
            entries.push(ModelEntry {
                kind,
                id: Some(id.clone()),
                name: model_name(kind, Some(id)),
                enabled,
            });
        }
        let query = self.query(cx);
        entries
            .into_iter()
            .filter(|e| {
                query.is_empty()
                    || format!("{} {}", e.name, kind.label())
                        .to_lowercase()
                        .contains(&query)
            })
            .collect()
    }
    fn enabled(&self, kind: Kind) -> bool {
        (kind == self.provider || self.switch_allowed)
            && !self.missing.contains(&kind)
            && (self.remote_project.is_none()
                || self
                    .remote_providers
                    .as_ref()
                    .is_some_and(|providers| providers.contains(&kind)))
    }
    fn saved_model_name(&self, kind: Kind, id: Option<&str>) -> SharedString {
        self.catalogs
            .iter()
            .find(|(provider, _)| *provider == kind)
            .and_then(|(_, models)| models.iter().find(|model| Some(model.id.as_str()) == id))
            .map(|model| model_display_name(kind, &model.id, &model.name))
            .unwrap_or_else(|| model_name(kind, id))
    }
    fn current_index(&self, cx: &gpui::App) -> usize {
        self.entries(cx)
            .iter()
            .position(|entry| entry.kind == self.provider && entry.id == self.current)
            .unwrap_or(0)
    }
    fn select_tab(&mut self, tab: ModelTab, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        if cx.has_global::<crate::settings::Preferences>() {
            cx.update_global::<crate::settings::Preferences, _>(|prefs, _| {
                prefs.model_picker_tab = Some(
                    match tab {
                        ModelTab::Favorites => "favorites",
                        ModelTab::Harness(kind) => kind.id(),
                    }
                    .into(),
                );
            });
        }
        if let ModelTab::Harness(kind) = tab
            && !self.catalogs.iter().any(|(k, _)| *k == kind)
            && !self.errors.iter().any(|(k, _)| *k == kind)
        {
            self.discover(kind, cx);
        }
        self.search.update(cx, |search, cx| {
            search.take(cx);
        });
        self.highlighted = self.current_index(cx);
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }
    fn step(&mut self, direction: isize, cx: &mut Context<Self>) {
        let count = self.entries(cx).len();
        if count > 0 {
            self.highlighted =
                (self.highlighted as isize + direction).clamp(0, count as isize - 1) as usize;
            cx.notify();
        }
    }
    fn pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(entry) = self.entries(cx).into_iter().nth(ix)
            && entry.enabled
        {
            remember_model(entry.kind, entry.id.clone(), cx);
            cx.emit(ModelPicked(entry.kind, entry.id));
        }
    }
    fn tab(&self, tab: ModelTab, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.tab == tab;
        let (id, label): (&'static str, SharedString) = match tab {
            ModelTab::Favorites => ("model-tab-favorites", "Favorites".into()),
            ModelTab::Harness(kind) => (
                if kind == Kind::Claude {
                    "model-tab-claude"
                } else if kind == Kind::Codex {
                    "model-tab-codex"
                } else {
                    kind.id()
                },
                kind.label().into(),
            ),
        };
        div()
            .id(id)
            .role(Role::Tab)
            .aria_label(label)
            .aria_selected(selected)
            .group(id)
            .cursor_pointer()
            .flex_shrink_0()
            .size(px(32.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .when(selected, |d| d.bg(content(0.12)))
            .when(!selected, |d| d.hover(|s| s.bg(content(0.08))))
            .child(match tab {
                ModelTab::Favorites => icon(if selected { "star-filled" } else { "star" }, 16.)
                    .text_color(content(if selected { 1. } else { 0.45 }))
                    .group_hover(id, |s| s.text_color(content(1.)))
                    .into_any_element(),
                ModelTab::Harness(kind) => provider_icon(kind.id(), 16.).into_any_element(),
            })
            // Hovering an unselected provider selects it, as in the rail.
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                if *hovered && !this.quick {
                    this.select_tab(tab, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, window, cx| this.select_tab(tab, window, cx)))
            .into_any()
    }
}
impl Render for ModelList {
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.quick {
            return self.render_quick(cx);
        }
        let entries = self.entries(cx);
        let kind = match self.tab {
            ModelTab::Harness(kind) => Some(kind),
            _ => None,
        };
        let loading = kind.is_some_and(|kind| self.loading.contains(&kind));
        let error = kind.and_then(|kind| {
            self.errors
                .iter()
                .find(|(k, _)| *k == kind)
                .map(|(_, error)| error.clone())
        });
        let empty = match (self.tab, self.query(cx).is_empty()) {
            (ModelTab::Favorites, true) if entries.is_empty() => Some("No favorite models"),
            _ if entries.is_empty() => Some("No matching models"),
            _ => None,
        };
        let rows: Vec<AnyElement> = entries
            .into_iter()
            .enumerate()
            .map(|(ix, entry)| {
                let highlighted = self.highlighted == ix && entry.enabled;
                let current = entry.kind == self.provider && entry.id == self.current;
                div()
                    .id(("model-option", ix))
                    .role(Role::ListBoxOption)
                    .aria_label(entry.name.clone())
                    .aria_selected(current)
                    .when(!entry.enabled, |d| {
                        d.aria_description(if self.missing.contains(&entry.kind) {
                            if self.remote_project.is_some() { "This provider is not installed on the connected machine. Install it there, then retry model discovery" } else { "This provider is not installed. Install it, then retry model discovery" }
                        } else {
                            "Wait for the current turn to finish before switching providers"
                        })
                    })
                    .cursor_pointer()
                    .flex_shrink_0()
                    .h(px(32.))
                    .px_1()
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .text_color(content(if entry.enabled { 1. } else { 0.3 }))
                    .when(highlighted, |d| d.bg(content(0.1)))
                    .when(!highlighted && entry.enabled, |d| {
                        d.hover(|s| s.bg(content(0.05)))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(6.))
                            .truncate()
                            .child(entry.name),
                    )
                    .when(current, |d| {
                        d.child(
                            div()
                                .size(px(24.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon("check-2", 14.).text_color(content(0.55))),
                        )
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.highlighted = ix;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(ix, cx)))
                    .into_any()
            })
            .collect();
        div()
            .id("model-flyout")
            .role(Role::Dialog)
            .aria_label("Models")
            .size_full()
            .min_h_0()
            .flex()
            .capture_action(cx.listener(|this, _: &input::Up, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Down, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Submit, _, cx| {
                this.pick(this.highlighted, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .id("model-providers")
                    .role(Role::TabList)
                    .aria_label("Providers")
                    .w(px(44.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .items_center()
                    .gap_1()
                    .p(px(6.))
                    .border_r_1()
                    .border_color(content(0.07))
                    .child(self.tab(ModelTab::Favorites, cx))
                    .children(
                        self.listed_providers()
                            .into_iter()
                            .map(|kind| self.tab(ModelTab::Harness(kind), cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py(px(10.))
                            .border_b_1()
                            .border_color(content(0.07))
                            .text_color(content(1.))
                            .child(icon("search", 14.).text_color(content(0.5)))
                            .child(div().flex_1().min_w_0().child(self.search.clone())),
                    )
                    .child(
                        div()
                            .id("model-list")
                            .role(Role::ListBox)
                            .aria_label("Models")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_1()
                            .flex()
                            .flex_col()
                            .when_some(empty, |d, text| {
                                d.child(
                                    div()
                                        .px_2()
                                        .py_3()
                                        .text_size(px(12.))
                                        .text_color(content(0.5))
                                        .child(text),
                                )
                            })
                            .children(rows)
                            .when(loading, |d| {
                                d.child(
                                    div()
                                        .px_2()
                                        .py_2()
                                        .text_size(px(12.))
                                        .text_color(content(0.5))
                                        .child("Loading models…"),
                                )
                            })
                            .when_some(error, |d, error| {
                                d.child(
                                    div()
                                        .px_2()
                                        .py_2()
                                        .text_size(px(12.))
                                        .text_color(content(0.5))
                                        .child(error)
                                        .child(
                                            div()
                                                .id("retry-models")
                                                .role(Role::Button)
                                                .aria_label("Retry model discovery")
                                                .py_2()
                                                .child("Retry")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(kind) = kind {
                                                        this.discover(kind, cx);
                                                        cx.notify();
                                                    }
                                                })),
                                        ),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}
impl ModelList {
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render_quick(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.entries(cx);
        let kind = match self.tab {
            ModelTab::Harness(kind) => Some(kind),
            _ => None,
        };
        let loading = kind.is_some_and(|kind| self.loading.contains(&kind));
        let query = !self.query(cx).is_empty();
        let empty = entries.is_empty().then(|| {
            if query {
                "No matching models"
            } else if kind.is_none() {
                "No favorite models"
            } else if loading {
                "Loading models…"
            } else {
                "No models"
            }
        });
        let favorites = kind.is_none();
        let rows: Vec<AnyElement> = entries
            .into_iter()
            .enumerate()
            .map(|(ix, entry)| {
                let highlighted = self.highlighted == ix;
                let current = entry.kind == self.provider && entry.id == self.current;
                let starred = self.favorite(entry.kind, entry.id.as_deref(), cx);
                let (star_kind, star_id) = (entry.kind, entry.id.clone());
                div()
                    .id(("quick-model", ix))
                    .group("quick-model-row")
                    .flex_shrink_0()
                    .h(px(32.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .when(highlighted, |d| d.bg(content(0.1)))
                    .when(!highlighted, |d| d.hover(|s| s.bg(content(0.06))))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.highlighted = ix;
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .id(("quick-model-option", ix))
                            .role(Role::ListBoxOption)
                            .aria_label(entry.name.clone())
                            .aria_selected(current)
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(13.))
                            .text_color(content(1.))
                            .when(!entry.enabled, |d| d.opacity(0.35))
                            .when(entry.enabled, |d| d.cursor_pointer())
                            .when(favorites, |d| d.child(provider_icon(entry.kind.id(), 14.)))
                            .child(div().min_w_0().truncate().child(entry.name.clone()))
                            .when(current, |d| {
                                d.child(icon("check-2", 14.).ml_auto().text_color(accent_color()))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.pick(ix, cx))),
                    )
                    .child(
                        div()
                            .id(("quick-model-star", ix))
                            .role(Role::Button)
                            .aria_label(format!(
                                "{} {} {} favorites",
                                if starred { "Remove" } else { "Add" },
                                entry.name,
                                if starred { "from" } else { "to" }
                            ))
                            .group("quick-model-star")
                            .cursor_pointer()
                            .size(px(32.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                icon(if starred { "star-filled" } else { "star" }, 14.)
                                    .text_color(content(0.35))
                                    .group_hover("quick-model-star", |s| s.text_color(content(1.))),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_favorite(star_kind, star_id.clone(), cx)
                            })),
                    )
                    .into_any_element()
            })
            .collect();
        let tabs: Vec<ModelTab> = std::iter::once(ModelTab::Favorites)
            .chain(
                Kind::ALL
                    .into_iter()
                    .filter(|kind| {
                        *kind == self.provider
                            || (!self.hidden.iter().any(|id| id == kind.id())
                                && !self.missing.contains(kind))
                    })
                    .map(ModelTab::Harness),
            )
            .collect();
        div()
            .id("quick-model-selector")
            .role(Role::Group)
            .aria_label("Model selector")
            .w_full()
            .flex()
            .flex_col()
            .capture_action(cx.listener(|this, _: &input::Up, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Down, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Submit, _, cx| {
                this.pick(this.highlighted, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .id("quick-model-providers")
                    .role(Role::TabList)
                    .aria_label("Providers")
                    .h(px(44.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .border_b_1()
                    .border_color(content(0.08))
                    .children(tabs.into_iter().map(|tab| {
                        let selected = self.tab == tab;
                        let id: SharedString = match tab {
                            ModelTab::Favorites => "quick-tab-favorites".into(),
                            ModelTab::Harness(kind) => format!("quick-tab-{}", kind.id()).into(),
                        };
                        let label = match tab {
                            ModelTab::Favorites => "Favorites",
                            ModelTab::Harness(kind) => kind.label(),
                        };
                        div()
                            .id(id.clone())
                            .role(Role::Tab)
                            .aria_label(label)
                            .aria_selected(selected)
                            .group(id.clone())
                            .cursor_pointer()
                            .flex_1()
                            .min_w_0()
                            .h(px(32.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(selected, |d| d.bg(content(0.1)))
                            .when(!selected, |d| {
                                d.opacity(0.4).hover(|s| s.opacity(1.).bg(content(0.06)))
                            })
                            .child(match tab {
                                ModelTab::Favorites => {
                                    icon(if selected { "star-filled" } else { "star" }, 16.)
                                        .text_color(content(1.))
                                        .into_any_element()
                                }
                                ModelTab::Harness(kind) => {
                                    provider_icon(kind.id(), 16.).into_any_element()
                                }
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_tab(tab, window, cx)
                            }))
                    })),
            )
            .child(
                div()
                    .h(px(40.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .border_b_1()
                    .border_color(content(0.08))
                    .text_size(px(13.))
                    .text_color(content(1.))
                    .child(icon("search", 14.).text_color(content(0.4)))
                    .child(div().flex_1().min_w_0().child(self.search.clone())),
            )
            .child(
                div()
                    .id("quick-model-list")
                    .role(Role::ListBox)
                    .aria_label("Models")
                    .h(px(240.))
                    .flex_shrink_0()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .when_some(empty, |d, text| {
                        d.child(
                            div()
                                .px_2()
                                .py_6()
                                .flex()
                                .justify_center()
                                .text_size(px(12.))
                                .text_color(content(0.45))
                                .child(text),
                        )
                    })
                    .children(rows),
            )
            .into_any_element()
    }
}

pub(crate) enum ProjectPicked {
    Project(String),
    New,
    Remote,
}

/// ProjectPickerPopover: a search field over the projects, the current one
/// first and checked, and "New project" at the foot.
pub(crate) struct ProjectPicker {
    appearance:
        std::collections::HashMap<String, gespan_core::project_appearance::ProjectAppearance>,
    projects: Vec<String>,
    current: String,
    active: usize,
    allow_remote: bool,
    search: Entity<input::Input>,
    /// The rail's switcher: Pinned and Recent groups with each project's
    /// branch and live work. `None` is the plain list other pickers use.
    switcher: Option<Switcher>,
    /// "All N projects" was clicked: list every project.
    show_all: bool,
    /// The switcher's machine filter: all, this computer, or elsewhere.
    machine_filter: MachineFilter,
    _changed: Subscription,
}

/// What the rail's project switcher shows beside each project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProjectInfo {
    pub branch: Option<String>,
    pub needs_you: usize,
    pub running: usize,
    /// When nothing is live: how long since its last session, "3h".
    pub age: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Switcher {
    pub pinned: Vec<String>,
    /// Newest first; pinned projects are left out of it.
    pub recent: Vec<String>,
    pub info: std::collections::HashMap<String, ProjectInfo>,
}

/// The switcher's Recent group lists this many projects.
pub(crate) const RECENT_PROJECTS: usize = 5;

/// The switcher's groups, in order: (eyebrow, projects). Pinned projects
/// first, then the recent ones, then (for a project never visited yet) the
/// rest in the user's order, up to [`RECENT_PROJECTS`].
pub(crate) fn switcher_groups(
    projects: &[String],
    pinned: &[String],
    recent: &[String],
) -> Vec<(&'static str, Vec<String>)> {
    let known = |p: &String| projects.contains(p);
    let pinned: Vec<String> = pinned.iter().filter(|p| known(p)).cloned().collect();
    let recent: Vec<String> = recent
        .iter()
        .chain(projects)
        .filter(|p| known(p) && !pinned.contains(p))
        .fold(Vec::new(), |mut list: Vec<String>, p| {
            if !list.contains(p) {
                list.push(p.clone());
            }
            list
        })
        .into_iter()
        .take(RECENT_PROJECTS)
        .collect();
    [("Pinned", pinned), ("Recent", recent)]
        .into_iter()
        .filter(|(_, list)| !list.is_empty())
        .collect()
}
impl EventEmitter<ProjectPicked> for ProjectPicker {}
impl ProjectPicker {
    pub(crate) fn new(projects: &[String], current: &str, cx: &mut Context<Self>) -> Self {
        let search = search_field("Search projects", "Search projects...", 0.35, cx);
        let changed = cx.subscribe(&search, |this, _, _: &input::Changed, cx| {
            this.active = 0;
            cx.notify();
        });
        let mut projects: Vec<String> = projects.to_vec();
        if let Some(ix) = projects.iter().position(|p| p == current) {
            let first = projects.remove(ix);
            projects.insert(0, first);
        }
        Self {
            appearance: Default::default(),
            projects,
            current: current.into(),
            active: 0,
            allow_remote: false,
            search,
            switcher: None,
            show_all: false,
            machine_filter: MachineFilter::All,
            _changed: changed,
        }
    }
    /// The rail's switcher: grouped, with live work per project, and the
    /// current project highlighted.
    pub(crate) fn switcher(mut self, switcher: Switcher, cx: &mut Context<Self>) -> Self {
        self.switcher = Some(switcher);
        self.search.update(cx, |search, cx| {
            search.set_placeholder("Switch project", cx)
        });
        self.active = self
            .matches(cx)
            .iter()
            .position(|p| *p == self.current)
            .unwrap_or(0);
        self
    }
    pub(crate) fn search_focus(&self, cx: &gpui::App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
    pub(crate) fn allow_remote(mut self) -> Self {
        self.allow_remote = true;
        self
    }
    pub(crate) fn appearance(
        mut self,
        appearance: std::collections::HashMap<
            String,
            gespan_core::project_appearance::ProjectAppearance,
        >,
    ) -> Self {
        self.appearance = appearance;
        self
    }
    fn label(&self, path: &str) -> String {
        self.appearance
            .get(path)
            .map_or_else(|| project_name(path), |a| a.label(path))
    }
    /// The switcher's groups while it is not searching or showing all.
    fn groups(&self, cx: &gpui::App) -> Option<Vec<(&'static str, Vec<String>)>> {
        let switcher = self.switcher.as_ref()?;
        if self.show_all || !self.search.read(cx).content.is_empty() {
            return None;
        }
        let filter = self.machine_filter;
        let projects: Vec<String> = self
            .projects
            .iter()
            .filter(|path| filter.keeps(path))
            .cloned()
            .collect();
        Some(switcher_groups(
            &projects,
            &switcher.pinned,
            &switcher.recent,
        ))
    }
    /// The rows in order, as the keyboard steps through them.
    fn matches(&self, cx: &gpui::App) -> Vec<String> {
        if let Some(groups) = self.groups(cx) {
            return groups.into_iter().flat_map(|(_, list)| list).collect();
        }
        let query = self.search.read(cx).content.to_lowercase();
        self.projects
            .iter()
            .filter(|path| self.machine_filter.keeps(path))
            .filter(|path| {
                query.is_empty()
                    || format!("{}\n{}", self.label(path), path)
                        .to_lowercase()
                        .contains(&query)
            })
            .cloned()
            .collect()
    }
    fn step(&mut self, direction: isize, cx: &mut Context<Self>) {
        let count = self.matches(cx).len();
        if count > 0 {
            self.active = (self.active as isize + direction).clamp(0, count as isize - 1) as usize;
            cx.notify();
        }
    }
    fn pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(path) = self.matches(cx).into_iter().nth(ix) {
            cx.emit(ProjectPicked::Project(path));
        }
    }
}
/// `prettyParent`: the folder holding a project, with the home folder as `~`.
pub(crate) fn pretty_parent(path: &str) -> String {
    let parent = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && parent.starts_with(&home) => {
            format!("~{}", &parent[home.len()..])
        }
        _ => parent,
    }
}
/// The tag for a project on this computer, as Setup › Projects says it.
pub(crate) const THIS_MACHINE: &str = if cfg!(target_os = "macos") {
    "This Mac"
} else {
    "This PC"
};
/// The chip beside a project on a machine that is no longer connected,
/// so its name is not known.
pub(crate) const OTHER_MACHINE: &str = "Other machine";

/// Where a project lives, so two projects with one name can be told apart:
/// the switcher and its picker show the same chip and path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProjectPlace {
    /// On a connected machine (`remote://`), not this computer.
    pub other_machine: bool,
    /// The machine chip's words: "This Mac", or the connected machine's
    /// name as it was added ("devbox"), else "Other machine".
    pub machine: String,
    /// The project's folder, its home folder as `~`.
    pub path: String,
}

/// [`ProjectPlace`] for `path`, with this computer's home folder and the
/// connected machines' names.
pub(crate) fn project_place(path: &str) -> ProjectPlace {
    project_place_in(path, std::env::var("HOME").ok().as_deref(), machine_name)
}

/// [`project_place`] with the home folder and machine names given.
pub(crate) fn project_place_in(
    path: &str,
    home: Option<&str>,
    machine_name: impl FnOnce(&str) -> Option<String>,
) -> ProjectPlace {
    match gespan_core::remote::parse_remote_path(path) {
        Some(remote) => ProjectPlace {
            other_machine: true,
            machine: machine_name(&remote.environment_id)
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| OTHER_MACHINE.into()),
            path: remote_tilde(&remote.host_path),
        },
        None => ProjectPlace {
            other_machine: false,
            machine: THIS_MACHINE.into(),
            path: tilde(path, home),
        },
    }
}

/// A connected machine's name by its environment. The switcher draws on
/// every frame, so the names stay in memory and are read again only after
/// the connection store is written (a machine added, renamed or removed).
pub(crate) fn machine_name(environment_id: &str) -> Option<String> {
    type Names = (u64, std::collections::HashMap<String, String>);
    static NAMES: std::sync::Mutex<Option<Names>> = std::sync::Mutex::new(None);
    let writes = gespan_core::remote::store_writes();
    let mut names = NAMES.lock().ok()?;
    if names.as_ref().is_none_or(|(seen, _)| *seen != writes) {
        // Not cached until connections exist, so the first frames before
        // they are set up don't hide the names until the next write.
        let machines = gespan_core::remote::default_connections()
            .ok()?
            .list()
            .ok()?;
        let by_environment = machines
            .into_iter()
            .map(|machine| (machine.environment_id, machine.name))
            .collect();
        *names = Some((writes, by_environment));
    }
    names.as_ref()?.1.get(environment_id).cloned()
}

/// `path` with `home` as `~`, only on a whole folder name: `/Users/al` is
/// not inside `/Users/a`.
fn tilde(path: &str, home: Option<&str>) -> String {
    let Some(home) = home
        .map(|h| h.trim_end_matches('/'))
        .filter(|h| !h.is_empty())
    else {
        return path.into();
    };
    match path.strip_prefix(home) {
        Some("") => "~".into(),
        Some(rest) if rest.starts_with('/') => format!("~{rest}"),
        _ => path.into(),
    }
}

/// A connected machine's home folder isn't known here, so its usual
/// places stand for it: `/home/<user>`, `/Users/<user>` and `/root`.
fn remote_tilde(path: &str) -> String {
    let user_home = |prefix: &str| {
        let rest = path.strip_prefix(prefix)?;
        let end = rest.find('/').unwrap_or(rest.len());
        (end > 0).then(|| format!("{prefix}{}", &rest[..end]))
    };
    let home = user_home("/home/")
        .or_else(|| user_home("/Users/"))
        .or_else(|| (path == "/root" || path.starts_with("/root/")).then(|| "/root".into()));
    tilde(path, home.as_deref())
}

/// The chip beside every project's name: grey "This Mac", or green with
/// the connected machine's name, the same shape so the two read alike.
pub(crate) fn machine_chip(place: &ProjectPlace, selector: String) -> AnyElement {
    let (dot, ink): (gpui::Hsla, gpui::Hsla) = if place.other_machine {
        let ink = if is_light() {
            OTHER_MACHINE_INK.1
        } else {
            OTHER_MACHINE_INK.0
        };
        (gpui::rgb(OTHER_MACHINE_GREEN).into(), gpui::rgb(ink).into())
    } else {
        (content(0.55), content(0.8))
    };
    let (edge, fill) = if place.other_machine {
        (dot.opacity(0.55), dot.opacity(0.12))
    } else {
        (content(0.24), content(0.06))
    };
    div()
        .debug_selector(move || selector.clone())
        .flex_shrink_0()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(5.))
        .border_1()
        .border_color(edge)
        .bg(fill)
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(11.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(ink)
        .max_w(px(MACHINE_CHIP_MAX))
        .child(div().size(px(6.)).flex_shrink_0().rounded_full().bg(dot))
        .child(div().min_w_0().truncate().child(place.machine.clone()))
        .into_any_element()
}
/// The switcher's filter above its list, by where each project lives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MachineFilter {
    #[default]
    All,
    /// Only projects on this computer.
    Here,
    /// Only projects on connected machines.
    Elsewhere,
}
impl MachineFilter {
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Here, Self::Elsewhere];
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Here => THIS_MACHINE,
            Self::Elsewhere => OTHER_MACHINE,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Here => "here",
            Self::Elsewhere => "elsewhere",
        }
    }
    /// Whether a project at `path` shows under this filter.
    pub(crate) fn keeps(self, path: &str) -> bool {
        let remote = gespan_core::remote::parse_remote_path(path).is_some();
        match self {
            Self::All => true,
            Self::Here => !remote,
            Self::Elsewhere => remote,
        }
    }
}

/// A long machine name truncates in its chip past this width.
const MACHINE_CHIP_MAX: f32 = 120.;
/// A switcher row: name, chip and branch over its place.
pub(crate) const PICKER_ROW_HEIGHT: f32 = 44.;
/// The chip's green dot and border; its ink, light-theme variant second.
const OTHER_MACHINE_GREEN: u32 = 0x84cc16;
const OTHER_MACHINE_INK: (u32, u32) = (0xa3e635, 0x3f6212);

impl ProjectPicker {
    /// All, This Mac and Other machine: pills under the search field, the
    /// machine ones with their chip's dot.
    fn machine_filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let pills = MachineFilter::ALL.into_iter().map(|filter| {
            let on = self.machine_filter == filter;
            let dot: Option<gpui::Hsla> = match filter {
                MachineFilter::All => None,
                MachineFilter::Here => Some(content(0.55)),
                MachineFilter::Elsewhere => Some(gpui::rgb(OTHER_MACHINE_GREEN).into()),
            };
            div()
                .id(filter.id())
                .debug_selector(move || format!("project-filter-{}", filter.id()))
                .role(Role::Button)
                .aria_label(format!("Show {} projects", filter.label()))
                .aria_selected(on)
                .cursor_pointer()
                .h(px(24.))
                .px(px(10.))
                .rounded_full()
                .border_1()
                .border_color(content(0.14))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(content(if on { 1. } else { 0.75 }))
                .when(on, |d| d.bg(content(0.12)))
                .when(!on, |d| d.hover(|s| s.bg(content(0.05))))
                .children(dot.map(|dot| div().size(px(6.)).rounded_full().bg(dot)))
                .child(filter.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.machine_filter = filter;
                    this.active = 0;
                    cx.notify();
                }))
        });
        div()
            .debug_selector(|| "project-filters".into())
            .mb(px(4.))
            .px(px(2.))
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(pills)
            .into_any_element()
    }
    /// Rail F1's switcher: a search field, Pinned and Recent with each
    /// project's branch and live work, then "All N projects" and
    /// "+ Add project".
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn switcher_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let info = self
            .switcher
            .as_ref()
            .map(|s| s.info.clone())
            .unwrap_or_default();
        let focused = self.search.focus_handle(cx).is_focused(window);
        let groups = self.groups(cx);
        let faint = content(0.54);
        let muted = content(0.64);
        let wait: gpui::Hsla = gpui::rgb(0xe8c547).into();
        let dot = |color: gpui::Hsla| {
            div()
                .size(px(7.))
                .flex_shrink_0()
                .rounded_full()
                .bg(color)
                .shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), color.opacity(0.2)).spread_radius(px(3.)),
                ])
        };
        let row = |ix: usize, path: String, cx: &mut Context<Self>| -> AnyElement {
            let active = self.active == ix;
            let current = path == self.current;
            let label = self.label(&path);
            let project = info.get(&path).cloned().unwrap_or_default();
            let appearance = self.appearance.get(&path).cloned().unwrap_or_default();
            let place = project_place(&path);
            div()
                .id(("project-option", ix))
                .debug_selector(move || format!("project-picker-project-{ix}"))
                .role(Role::ListBoxOption)
                .aria_label(format!("{label}, {}", place.machine))
                .aria_description(path.clone())
                .aria_selected(current)
                .cursor_pointer()
                .flex_shrink_0()
                .h(px(PICKER_ROW_HEIGHT))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .text_size(px(13.))
                .text_color(content(0.9))
                .when(active, |d| d.bg(content(0.10)))
                .when(!active, |d| d.hover(|s| s.bg(content(0.05))))
                .child(crate::shell::project_tile(&appearance, &path, 24., 6., 12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .h(px(18.))
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().flex_shrink(1.).min_w_0().truncate().child(label))
                                .child(machine_chip(&place, format!("project-picker-machine-{ix}")))
                                .children(project.branch.clone().map(|branch| {
                                    div()
                                        .flex_shrink(1.)
                                        .min_w_0()
                                        .max_w(px(170.))
                                        .truncate()
                                        .font_family("Menlo")
                                        .text_size(px(11.))
                                        .text_color(faint)
                                        .child(branch)
                                })),
                        )
                        .child(
                            div()
                                .debug_selector(move || format!("project-picker-place-{ix}"))
                                .truncate()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(faint)
                                .child(place.path.clone()),
                        ),
                )
                .child(
                    div()
                        .debug_selector(move || format!("project-picker-live-{ix}"))
                        .ml_auto()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(11.5))
                        .text_color(muted)
                        .when(project.needs_you > 0, |d| {
                            d.child(dot(wait)).child(project.needs_you.to_string())
                        })
                        .when(project.running > 0, |d| {
                            d.child(dot(accent_color()))
                                .child(project.running.to_string())
                        })
                        .when(project.needs_you + project.running == 0, |d| {
                            d.child(project.age.clone())
                        }),
                )
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.active = ix;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.pick(ix, cx)))
                .into_any()
        };
        let eyebrow = |label: &'static str, first: bool| {
            div()
                .pt(px(if first { 6. } else { 10. }))
                .px(px(10.))
                .pb(px(4.))
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(faint)
                .child(label.to_uppercase())
                .into_any_element()
        };
        let mut list: Vec<AnyElement> = Vec::new();
        match groups {
            Some(groups) => {
                let mut ix = 0;
                for (gx, (name, paths)) in groups.into_iter().enumerate() {
                    list.push(eyebrow(name, gx == 0));
                    for path in paths {
                        list.push(row(ix, path, cx));
                        ix += 1;
                    }
                }
            }
            None => {
                for (ix, path) in self.matches(cx).into_iter().enumerate() {
                    list.push(row(ix, path, cx));
                }
            }
        }
        if list.is_empty() {
            list.push(
                div()
                    .px(px(10.))
                    .py(px(20.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(content(0.45))
                    .child("No projects found")
                    .into_any_element(),
            );
        }
        let total = self.projects.len();
        let all = self.show_all;
        // The filter only helps once some project lives elsewhere.
        let has_remote = self
            .projects
            .iter()
            .any(|path| MachineFilter::Elsewhere.keeps(path));
        div()
            .id("project-picker")
            .debug_selector(|| "project-picker".into())
            .role(Role::Dialog)
            .aria_label("Project picker")
            .w_full()
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .capture_action(cx.listener(|this, _: &input::Up, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Down, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Submit, _, cx| {
                this.pick(this.active, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .mb(px(6.))
                    .h(px(32.))
                    .px(px(10.))
                    .rounded(px(9.))
                    .bg(if is_light() {
                        content(0.04)
                    } else {
                        black(0.25)
                    })
                    .border_1()
                    .border_color(crate::glass::edge())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.5))
                    .child(icon("search", 14.).text_color(if focused {
                        content(0.7)
                    } else {
                        faint
                    }))
                    .child(div().flex_1().min_w_0().child(self.search.clone())),
            )
            .when(has_remote, |d| d.child(self.machine_filters(cx)))
            .child(
                div()
                    .id("project-list")
                    .role(Role::ListBox)
                    .aria_label("Projects")
                    .max_h(px(440.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(list),
            )
            .child(
                div()
                    .mt(px(6.))
                    .pt(px(8.))
                    .px(px(10.))
                    .pb(px(2.))
                    .border_t_1()
                    .border_color(content(0.06))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(
                        div()
                            .id("project-all")
                            .debug_selector(|| "project-picker-all".into())
                            .role(Role::Button)
                            .aria_label(if all {
                                "Show pinned and recent projects".to_owned()
                            } else {
                                format!("Show all {total} projects")
                            })
                            .cursor_pointer()
                            .hover(|s| s.text_color(content(1.)))
                            .child(if all {
                                "Pinned and recent".to_owned()
                            } else {
                                format!("All {total} projects")
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_all = !this.show_all;
                                this.active = 0;
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1())
                    .when(self.allow_remote, |d| {
                        d.child(
                            div()
                                .id("project-remote")
                                .role(Role::Button)
                                .aria_label("Open folder on a machine")
                                .tooltip(|_, cx| {
                                    cx.new(|_| {
                                        crate::conversation::HintTooltip(
                                            "Open folder on a machine…",
                                        )
                                    })
                                    .into()
                                })
                                .cursor_pointer()
                                .hover(|s| s.text_color(content(1.)))
                                .child(icon("globe", 13.).text_color(muted))
                                .on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(ProjectPicked::Remote)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("project-new")
                            .debug_selector(|| "project-picker-add".into())
                            .role(Role::Button)
                            .aria_label("Add project")
                            .cursor_pointer()
                            .hover(|s| s.text_color(content(1.)))
                            .child("+ Add project")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ProjectPicked::New))),
                    ),
            )
            .into_any_element()
    }
}
impl Render for ProjectPicker {
    #[expect(clippy::too_many_lines, reason = "older than the limit")]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.switcher.is_some() {
            return self.switcher_view(window, cx);
        }
        let matches = self.matches(cx);
        let focused = self.search.focus_handle(cx).is_focused(window);
        let rows: Vec<AnyElement> = matches
            .into_iter()
            .enumerate()
            .map(|(ix, path)| {
                let active = self.active == ix;
                let current = path == self.current;
                div()
                    .id(("project-option", ix))
                    .debug_selector(move || format!("project-picker-project-{ix}"))
                    .role(Role::ListBoxOption)
                    .aria_label(self.label(&path))
                    .aria_description(path.clone())
                    .aria_selected(current)
                    .cursor_pointer()
                    .flex_shrink_0()
                    .h(px(36.))
                    .px(px(10.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .text_color(content(if active { 1. } else { 0.75 }))
                    .when(active, |d| d.bg(content(0.1)))
                    .when(!active, |d| {
                        d.hover(|s| s.bg(content(0.05)).text_color(content(1.)))
                    })
                    .child(
                        div()
                            .size(px(16.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if current {
                                icon("check-2", 14.)
                                    .text_color(content(1.))
                                    .into_any_element()
                            } else {
                                if path.starts_with("remote://") {
                                    icon("globe", 14.)
                                        .text_color(content(0.6))
                                        .into_any_element()
                                } else {
                                    crate::project_settings::project_icon(
                                        &self.appearance.get(&path).cloned().unwrap_or_default(),
                                        &path,
                                        14.,
                                    )
                                }
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_shrink_0()
                            .max_w(px(286. - 12. - 20. - 36.))
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(self.label(&path)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .max_w(px(112.))
                            .truncate()
                            .font_family("Menlo")
                            .text_size(px(11.))
                            .text_color(content(0.4))
                            .child(pretty_parent(&path)),
                    )
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.active = ix;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(ix, cx)))
                    .into_any()
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .id("project-picker")
            .debug_selector(|| "project-picker".into())
            .role(Role::Dialog)
            .aria_label("Project picker")
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .capture_action(cx.listener(|this, _: &input::Up, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Down, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &input::Submit, _, cx| {
                this.pick(this.active, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .h(px(44.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px_3()
                    .border_b_1()
                    .border_color(content(0.07))
                    .text_color(content(1.))
                    .child(icon("search", 16.).text_color(content(if focused {
                        0.7
                    } else {
                        0.45
                    })))
                    .child(div().flex_1().min_w_0().child(self.search.clone())),
            )
            .child(
                div()
                    .id("project-list")
                    .role(Role::ListBox)
                    .aria_label("Projects")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .when(empty, |d| {
                        d.child(
                            div()
                                .px(px(10.))
                                .py(px(20.))
                                .flex()
                                .justify_center()
                                .text_size(px(12.))
                                .text_color(content(0.45))
                                .child("No projects found"),
                        )
                    })
                    .children(rows),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(content(0.07))
                    .p(px(6.))
                    .child(
                        div()
                            .id("project-new")
                            .role(Role::Button)
                            .aria_label("New project")
                            .group("project-new")
                            .cursor_pointer()
                            .h(px(36.))
                            .px(px(10.))
                            .gap(px(10.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .text_size(px(13.))
                            .text_color(content(0.75))
                            .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
                            .child(
                                icon("plus", 16.)
                                    .text_color(content(0.75))
                                    .group_hover("project-new", |s| s.text_color(content(1.))),
                            )
                            .child("New project")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ProjectPicked::New))),
                    )
                    .when(self.allow_remote, |d| {
                        d.child(
                            div()
                                .id("project-remote")
                                .role(Role::Button)
                                .aria_label("Open folder on a machine")
                                .cursor_pointer()
                                .h(px(36.))
                                .px(px(10.))
                                .gap(px(10.))
                                .rounded(px(8.))
                                .flex()
                                .items_center()
                                .text_size(px(13.))
                                .text_color(content(0.75))
                                .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
                                .child(icon("globe", 16.).text_color(content(0.75)))
                                .child("Open folder on a machine…")
                                .on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(ProjectPicked::Remote)),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod switcher_tests {
    use super::*;

    /// No connected machines: every name lookup misses.
    fn unknown(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn a_project_here_reads_this_mac_and_its_home_relative_path() {
        let place = project_place_in("/Users/al/repo/ae", Some("/Users/al"), unknown);
        assert_eq!(
            place,
            ProjectPlace {
                other_machine: false,
                machine: THIS_MACHINE.into(),
                path: "~/repo/ae".into()
            }
        );
        // The home folder itself, and a trailing slash on HOME.
        assert_eq!(
            project_place_in("/Users/al", Some("/Users/al/"), unknown).path,
            "~"
        );
    }

    #[test]
    fn a_neighbouring_home_is_not_mistaken_for_ours() {
        // `/Users/alex` starts with `/Users/al` but is not inside it.
        assert_eq!(
            project_place_in("/Users/alex/ae", Some("/Users/al"), unknown).path,
            "/Users/alex/ae"
        );
        assert_eq!(project_place_in("/srv/ae", None, unknown).path, "/srv/ae");
        assert_eq!(
            project_place_in("/srv/ae", Some(""), unknown).path,
            "/srv/ae"
        );
    }

    #[test]
    fn a_project_on_a_connected_machine_carries_that_machines_name() {
        let path = gespan_core::remote::remote_path("env1", "/home/ubuntu/farm/ae");
        let mut asked = None;
        let there = project_place_in(&path, Some("/Users/al"), |environment| {
            asked = Some(environment.to_owned());
            Some("devbox".into())
        });
        assert_eq!(
            asked.as_deref(),
            Some("env1"),
            "looked up by its environment"
        );
        assert_eq!(
            there,
            ProjectPlace {
                other_machine: true,
                machine: "devbox".into(),
                path: "~/farm/ae".into()
            }
        );
        // Same project name here: the chips tell the two apart.
        let here = project_place_in("/Users/al/repo/ae", Some("/Users/al"), unknown);
        assert_ne!(here.machine, there.machine);
    }

    #[test]
    fn an_unknown_or_blank_machine_name_falls_back_to_other_machine() {
        let path = gespan_core::remote::remote_path("gone", "/home/ubuntu/ae");
        // Disconnected since: no name to show.
        assert_eq!(
            project_place_in(&path, None, unknown).machine,
            OTHER_MACHINE
        );
        // A name of only spaces says nothing either; a padded one is trimmed.
        assert_eq!(
            project_place_in(&path, None, |_| Some("  ".into())).machine,
            OTHER_MACHINE
        );
        assert_eq!(
            project_place_in(&path, None, |_| Some(" devbox ".into())).machine,
            "devbox"
        );
        // This computer is never looked up.
        let local = project_place_in("/srv/ae", None, |_| panic!("not remote"));
        assert_eq!(local.machine, THIS_MACHINE);
    }

    #[test]
    fn the_machine_filter_splits_projects_by_where_they_live() {
        let here = "/Users/al/repo/ae";
        let there = gespan_core::remote::remote_path("env1", "/home/ubuntu/ae");
        assert!(MachineFilter::All.keeps(here) && MachineFilter::All.keeps(&there));
        assert!(MachineFilter::Here.keeps(here) && !MachineFilter::Here.keeps(&there));
        assert!(!MachineFilter::Elsewhere.keeps(here) && MachineFilter::Elsewhere.keeps(&there));
        // Something only named like a remote path is still here.
        assert!(MachineFilter::Here.keeps("/work/remote:/ae"));
    }

    #[test]
    fn a_remote_home_is_guessed_from_the_usual_places_only() {
        let remote = |host: &str| {
            project_place_in(
                &gespan_core::remote::remote_path("env1", host),
                None,
                unknown,
            )
            .path
        };
        assert_eq!(remote("/Users/dev/code/ae"), "~/code/ae");
        assert_eq!(remote("/root/ae"), "~/ae");
        assert_eq!(remote("/root"), "~");
        assert_eq!(remote("/home/ubuntu"), "~");
        // Anywhere else keeps its whole path, and `/home/` alone has no user.
        assert_eq!(remote("/srv/farm/ae"), "/srv/farm/ae");
        assert_eq!(remote("/rootless/ae"), "/rootless/ae");
        assert_eq!(remote("/home/"), "/home/");
        // A Windows host keeps its drive.
        assert_eq!(remote("C:/work/ae"), "C:/work/ae");
    }

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn pinned_lead_then_recent_without_repeats_and_capped() {
        let projects = paths(&["/a", "/b", "/c", "/d", "/e", "/f", "/g", "/h"]);
        let groups = switcher_groups(
            &projects,
            &paths(&["/c", "/a"]),
            &paths(&["/a", "/h", "/b"]),
        );
        assert_eq!(groups[0], ("Pinned", paths(&["/c", "/a"])));
        // Recent: visited newest first, then the rest in the user's order,
        // never repeating a pin, up to five.
        assert_eq!(
            groups[1],
            ("Recent", paths(&["/h", "/b", "/d", "/e", "/f"]))
        );
    }

    #[test]
    fn removed_projects_drop_out_and_empty_groups_hide() {
        let projects = paths(&["/a"]);
        let groups = switcher_groups(&projects, &paths(&["/gone", "/a"]), &paths(&["/gone"]));
        assert_eq!(groups, [("Pinned", paths(&["/a"]))]);
    }
}
