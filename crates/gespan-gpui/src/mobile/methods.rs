//! The phone's methods the shell answers: one variant each, so routing a
//! request is an exhaustive match and a method can't be accepted unhandled.

/// A method the host lets through to the shell (its `APP_METHODS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhoneMethod {
    Read,
    Older,
    Models,
    Usage,
    Configure,
    /// A read of a project's files or git state, answered off the main thread.
    Project(ProjectQuery),
    FileHighlight,
    GitAction,
    Start,
    Send,
    Cancel,
    Rename,
    Delete,
    Archive,
}

/// What the phone reads from a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectQuery {
    Changes,
    Worktrees,
    Files,
    File,
    Search,
    Git,
}

impl ProjectQuery {
    pub(crate) const ALL: [Self; 6] = [
        Self::Changes,
        Self::Worktrees,
        Self::Files,
        Self::File,
        Self::Search,
        Self::Git,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Changes => "project.changes",
            Self::Worktrees => "project.worktrees",
            Self::Files => "project.files",
            Self::File => "project.file",
            Self::Search => "project.search",
            Self::Git => "project.git",
        }
    }
}

impl PhoneMethod {
    const OTHERS: [Self; 13] = [
        Self::Read,
        Self::Older,
        Self::Models,
        Self::Usage,
        Self::Configure,
        Self::FileHighlight,
        Self::GitAction,
        Self::Start,
        Self::Send,
        Self::Cancel,
        Self::Rename,
        Self::Delete,
        Self::Archive,
    ];

    /// Every method, project queries included.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        Self::OTHERS
            .into_iter()
            .chain(ProjectQuery::ALL.map(Self::Project))
    }

    /// Its name on the wire.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Read => "conversation.read",
            Self::Older => "conversation.older",
            Self::Models => "models.list",
            Self::Usage => "accounts.usage",
            Self::Configure => "session.configure",
            Self::Project(query) => query.name(),
            Self::FileHighlight => "project.fileHighlight",
            Self::GitAction => "project.gitAction",
            Self::Start => "session.start",
            Self::Send => "conversation.send",
            Self::Cancel => "session.cancel",
            Self::Rename => "session.rename",
            Self::Delete => "session.delete",
            Self::Archive => "session.archive",
        }
    }

    pub(crate) fn parse(name: &str) -> Option<Self> {
        Self::all().find(|method| method.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_accepted_method_is_dispatched() {
        // The host lets through exactly APP_METHODS; each must parse to a
        // variant, which the shell's exhaustive match routes to a handler.
        for name in gespan_core::mobile::host::APP_METHODS {
            assert!(PhoneMethod::parse(name).is_some(), "{name} has no handler");
        }
        let mut names: Vec<&str> = PhoneMethod::all().map(PhoneMethod::name).collect();
        let mut accepted = gespan_core::mobile::host::APP_METHODS.to_vec();
        names.sort_unstable();
        accepted.sort_unstable();
        assert_eq!(
            names, accepted,
            "a handled method the host never lets through"
        );
        assert_eq!(PhoneMethod::parse("pilot.reset"), None);
    }

    #[test]
    fn every_project_read_parses_to_its_query() {
        for query in ProjectQuery::ALL {
            assert_eq!(
                PhoneMethod::parse(query.name()),
                Some(PhoneMethod::Project(query))
            );
        }
        assert_eq!(
            PhoneMethod::parse("project.gitAction"),
            Some(PhoneMethod::GitAction)
        );
    }
}
