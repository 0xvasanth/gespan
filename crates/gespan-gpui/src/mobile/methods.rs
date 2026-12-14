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
    Changes,
    Worktrees,
    Files,
    File,
    Search,
    FileHighlight,
    Git,
    GitAction,
    Start,
    Send,
    Cancel,
    Rename,
    Delete,
    Archive,
}

impl PhoneMethod {
    pub(crate) const ALL: [Self; 19] = [
        Self::Read,
        Self::Older,
        Self::Models,
        Self::Usage,
        Self::Configure,
        Self::Changes,
        Self::Worktrees,
        Self::Files,
        Self::File,
        Self::Search,
        Self::FileHighlight,
        Self::Git,
        Self::GitAction,
        Self::Start,
        Self::Send,
        Self::Cancel,
        Self::Rename,
        Self::Delete,
        Self::Archive,
    ];

    /// Its name on the wire.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Read => "conversation.read",
            Self::Older => "conversation.older",
            Self::Models => "models.list",
            Self::Usage => "accounts.usage",
            Self::Configure => "session.configure",
            Self::Changes => "project.changes",
            Self::Worktrees => "project.worktrees",
            Self::Files => "project.files",
            Self::File => "project.file",
            Self::Search => "project.search",
            Self::FileHighlight => "project.fileHighlight",
            Self::Git => "project.git",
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
        Self::ALL.into_iter().find(|method| method.name() == name)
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
        let mut names: Vec<&str> = PhoneMethod::ALL.map(PhoneMethod::name).to_vec();
        let mut accepted = gespan_core::mobile::host::APP_METHODS.to_vec();
        names.sort_unstable();
        accepted.sort_unstable();
        assert_eq!(
            names, accepted,
            "a handled method the host never lets through"
        );
        assert_eq!(PhoneMethod::parse("pilot.reset"), None);
    }
}
