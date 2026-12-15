//! What each page is: one table, read by the title strip, the rail, the
//! window that owns a page and the saved workspace. Its name is saved to
//! disk, so a page is a closed enum and its facts are data, not branches.
//! What a page does on screen is `shell::pages::Page`.
use serde::{Deserialize, Serialize};

/// Declares the pages once: the enum and `AppView::ALL` come from one list,
/// in the rail's order, so a page cannot be in one and missing from the
/// other. Only the names are saved, so the order here is free to change.
macro_rules! pages {
    ($($page:ident),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub(crate) enum AppView {
            $($page),+
        }

        impl AppView {
            /// Every page, in the rail's order.
            pub(crate) const ALL: [AppView; [$(stringify!($page)),+].len()] = [$(Self::$page),+];
        }
    };
}

pages!(Home, MyTasks, Inbox, Automations, Flows, Board, Notes);

pub(crate) struct PageSpec {
    pub(crate) label: &'static str,
    pub(crate) icon: &'static str,
    /// It runs work on a schedule, which the first window owns.
    pub(crate) primary_window_only: bool,
    /// Older builds reject an unknown page and with it the whole saved
    /// workspace, so pages added since stay unsaved.
    pub(crate) saved: bool,
    /// Drawn cached: it redraws when it changes, not on every shell notify.
    pub(crate) cached: bool,
}

const fn page(label: &'static str, icon: &'static str) -> PageSpec {
    PageSpec {
        label,
        icon,
        primary_window_only: false,
        saved: true,
        cached: false,
    }
}

impl AppView {
    pub(crate) const fn spec(self) -> PageSpec {
        match self {
            Self::Home => PageSpec {
                saved: false,
                ..page("Home", "home")
            },
            // Cached: each streamed token in any chat notifies the shell,
            // as does the 1 s tick while an approval waits.
            Self::MyTasks => PageSpec {
                saved: false,
                cached: true,
                ..page("My tasks", "circle-alert")
            },
            Self::Inbox => page("Pull requests", "git-pull-request"),
            Self::Notes => page("Notes", "note"),
            Self::Automations => PageSpec {
                primary_window_only: true,
                ..page("Automations", "zap")
            },
            Self::Flows => PageSpec {
                primary_window_only: true,
                saved: false,
                ..page("Flows", "git-merge")
            },
            Self::Board => page("Board", "kanban"),
        }
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }

    pub fn icon(self) -> &'static str {
        self.spec().icon
    }
}
