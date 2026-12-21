//! Whose plan usage a surface shows: Home and a chat's Overview read it here.
use super::*;

impl Accounts {
    /// The usage last read for `profile`. A Pi profile bills several
    /// providers, so the chat's model picks one, as the usage footer does;
    /// without a reading for it, any reading for the profile stands in.
    pub(crate) fn plan_snapshot(
        &self,
        kind: Kind,
        profile: &Profile,
        model: Option<&str>,
    ) -> Option<&Snapshot> {
        let exact = self.usage.get(&Key::new(kind, profile.clone(), model));
        exact
            .and_then(|cached| cached.snapshot.as_ref())
            .or_else(|| {
                self.usage
                    .iter()
                    .filter(|(key, _)| key.kind == kind && key.profile == *profile)
                    .find_map(|(_, cached)| cached.snapshot.as_ref())
            })
    }
    /// The usage of the account `project` has chosen for `kind`.
    pub(crate) fn project_snapshot(&self, kind: Kind, project: &str) -> Option<&Snapshot> {
        self.plan_snapshot(kind, &self.selected(kind, project), None)
    }
    /// What a chat's Overview shows for `kind`: the chat's own provider bills
    /// the account and model the chat runs with; every other provider, the
    /// account its project has chosen.
    pub(crate) fn chat_snapshot(&self, kind: Kind, chat: &ChatAccount) -> Option<&Snapshot> {
        if kind == chat.kind {
            self.plan_snapshot(kind, &chat.profile, chat.model.as_deref())
        } else {
            self.project_snapshot(kind, &chat.project)
        }
    }
}

/// Whose plan a chat runs on.
pub(crate) struct ChatAccount {
    pub kind: Kind,
    pub profile: Profile,
    pub model: Option<String>,
    pub project: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(percent: f64) -> Cached {
        Cached {
            snapshot: Some(Snapshot {
                windows: vec![usage::Window {
                    used_percent: percent,
                    minutes: 300,
                    resets_at: None,
                    scope: None,
                    amount: None,
                }],
                ..Snapshot::default()
            }),
            ..Cached::default()
        }
    }

    #[gpui::test]
    fn each_project_reads_the_account_it_chose(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let accounts =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        accounts.update(cx, |accounts, _| {
            let work = accounts.book.add(Kind::Codex, "Work").unwrap();
            let home = accounts.book.add(Kind::Codex, "Home").unwrap();
            accounts
                .book
                .select(Kind::Codex, "/repo/a", &work.id)
                .unwrap();
            accounts
                .book
                .select(Kind::Codex, "/repo/b", &home.id)
                .unwrap();
            for (id, percent) in [(&work.id, 70.), (&home.id, 20.)] {
                let key = Key::new(Kind::Codex, accounts.profile(id), None);
                accounts.usage.insert(key, used(percent));
            }
            let first = |snapshot: Option<&Snapshot>| snapshot.map(|s| s.windows[0].used_percent);
            let home_profile = accounts.profile(&home.id);
            assert_eq!(
                first(accounts.project_snapshot(Kind::Codex, "/repo/a")),
                Some(70.)
            );
            assert_eq!(
                first(accounts.project_snapshot(Kind::Codex, "/repo/b")),
                Some(20.)
            );
            assert_eq!(
                first(accounts.plan_snapshot(Kind::Codex, &home_profile, None)),
                Some(20.)
            );
            // A Codex chat signed in as Home reads Home even in project a,
            // while its other providers follow the project.
            let chat = ChatAccount {
                kind: Kind::Codex,
                profile: home_profile.clone(),
                model: None,
                project: "/repo/a".into(),
            };
            assert_eq!(first(accounts.chat_snapshot(Kind::Codex, &chat)), Some(20.));
            assert_eq!(first(accounts.chat_snapshot(Kind::Claude, &chat)), None);
            // Another provider's usage is never borrowed.
            assert_eq!(
                first(accounts.project_snapshot(Kind::Claude, "/repo/a")),
                None
            );
        });
    }

    #[gpui::test]
    fn a_pi_chat_reads_the_plan_its_model_bills(cx: &mut gpui::TestAppContext) {
        let store = Arc::new(std::sync::Mutex::new(
            gespan_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let accounts =
            cx.new(|cx| Accounts::new(PathBuf::from("/fixture"), Book::default(), store, cx));
        accounts.update(cx, |accounts, _| {
            let profile = Profile::default();
            for (model, percent) in [("anthropic/claude", 70.), ("openai/gpt", 20.)] {
                let key = Key::new(Kind::Pi, profile.clone(), Some(model));
                accounts.usage.insert(key, used(percent));
            }
            let read = |model| {
                accounts
                    .plan_snapshot(Kind::Pi, &profile, Some(model))
                    .map(|s| s.windows[0].used_percent)
            };
            assert_eq!(read("openai/gpt-5"), Some(20.));
            assert_eq!(read("anthropic/claude-opus"), Some(70.));
        });
    }
}
