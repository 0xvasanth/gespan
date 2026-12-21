//! Settings › Git › Code review (V3 E1): a table of repos, each with the
//! one project folder that reviews it, when it reviews and its switch, then
//! a reviewer card for each project whose review exists
//! (`code_reviewer`). Turning a repo on makes its review; its settings are
//! the review automation's, which Automations shows too.
mod reviewer;

use crate::{
    settings::{SettingsEvent, SettingsView, quiet},
    theme::*,
};
use gespan_core::automations::system::which_choices;
use gespan_core::code_review::RepoFolder;
use gpui::{AnyElement, Context, Div, Entity, Role, SharedString, div, prelude::*, px};
use reviewer::{CardRow, when_words};
pub(crate) use reviewer::{CodeReviewRow, ReviewTune};

/// The table's columns after the repo: the folder, then what reviews do.
const FOLDER_SHARE: f32 = 1.2;
const STATUS_WIDTH: f32 = 160.;

/// Where a repo reviews.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// One folder reviews it.
    Folder(String),
    /// Several clones point at it and none is picked: one must be chosen.
    Choose(usize),
    /// No open project points at it yet.
    NeedsProject,
}

impl Place {
    /// A repo's place: the folder picked, else the one its review runs in
    /// (so a review keeps its switch while a second clone reopens the
    /// choice, or its project is closed), else a choice to make, else a
    /// project to open.
    pub(super) fn of(repo: &RepoFolder, review: Option<&CodeReviewRow>) -> Self {
        match (&repo.folder, review, repo.folders.len()) {
            (Some(folder), _, _) => Self::Folder(folder.clone()),
            (None, Some(review), _) => Self::Folder(review.cwd.clone()),
            (None, None, 0) => Self::NeedsProject,
            (None, None, n) => Self::Choose(n),
        }
    }
}

/// What the Reviews column says for a repo. When reviews start (a request,
/// a comment command) is the automation's trigger, set in Automations, so
/// this says only whether it runs, and where when that is not the folder
/// shown.
pub(super) fn status(place: &Place, review: Option<&CodeReviewRow>) -> String {
    match (place, review) {
        (Place::NeedsProject, _) => "Needs a project".into(),
        (Place::Choose(_), _) => "Off until one is chosen".into(),
        // Its project closed and another clone is the one open: it keeps
        // running where it was until switched off and on here.
        (Place::Folder(folder), Some(r)) if r.enabled && !same_folder(&r.cwd, folder) => format!(
            "Runs in {}: switch off and on to move here",
            folder_name(&r.cwd)
        ),
        (Place::Folder(_), Some(r)) if r.enabled => "On".into(),
        // Made by the Review button: off, but its reviewer still learns.
        (Place::Folder(_), Some(r)) if r.learns => "When I press Review".into(),
        (Place::Folder(_), Some(_) | None) => "Off".into(),
    }
}

/// One folder however it is spelled, as `repo_folders` matches them.
fn same_folder(a: &str, b: &str) -> bool {
    gespan_core::files::path_key(a) == gespan_core::files::path_key(b)
}

/// "GitHub · acme/app" split into its host label and name.
fn host_and_name(key: &str) -> (&'static str, &str) {
    let (host, name) = key.split_once(':').unwrap_or(("", key));
    (gespan_core::inbox::provider_label(host), name)
}

/// A folder's last part, as projects are named.
pub(super) fn folder_name(path: &str) -> String {
    std::path::Path::new(path.trim_end_matches('/'))
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.into())
}

/// The table's columns, so the header and every row line up. Narrow, each
/// row stacks them instead, as other settings rows stack their controls.
fn columns(
    narrow: bool,
    repo: impl IntoElement,
    folder: impl IntoElement,
    status: impl IntoElement,
) -> Div {
    let base = div().flex_1().min_w_0().flex().gap(px(16.));
    if narrow {
        return base
            .flex_col()
            .gap(px(6.))
            .child(repo)
            .child(div().min_w_0().overflow_hidden().child(folder))
            .child(status);
    }
    base.items_center()
        .child(div().flex_1().min_w_0().child(repo))
        .child(
            div()
                .flex_grow(FOLDER_SHARE)
                .flex_basis(px(0.))
                .min_w_0()
                .overflow_hidden()
                .child(folder),
        )
        .child(div().w(px(STATUS_WIDTH)).flex_none().child(status))
}

impl SettingsView {
    /// The Code review table and a reviewer card per review.
    pub(super) fn code_review_group(
        &self,
        git: &crate::inbox::GitSettings,
        inbox: &Entity<crate::inbox::Inbox>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = self.narrow();
        let mut rows: Vec<AnyElement> = Vec::new();
        if git.review_repos.is_empty() {
            rows.push(
                quiet::row(true)
                    .debug_selector(|| "settings-review-no-repos".into())
                    .child(quiet::wrap(
                        "Open a project with a GitHub or GitLab remote to review its pull requests.",
                    ))
                    .into_any_element(),
            );
        } else if !narrow {
            // Narrow rows stack, so there are no columns to head.
            let head = |t: &'static str| {
                div()
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(content(0.5))
                    .child(t)
            };
            rows.push(
                div()
                    .debug_selector(|| "settings-review-head".into())
                    .px(px(16.))
                    .pb(px(6.))
                    .flex()
                    .gap(px(24.))
                    .child(columns(
                        false,
                        head("Repo"),
                        head("Project folder"),
                        head("Reviews"),
                    ))
                    .child(div().w(px(30.)))
                    .into_any_element(),
            );
        }
        let mut reviewers = Vec::new();
        for (ix, repo) in git.review_repos.iter().enumerate() {
            let review = self.ctx.code_reviews.iter().find(|r| r.repo == repo.repo);
            rows.push(self.repo_row(ix, repo, review, inbox, cx));
            if let Some(review) = review {
                reviewers.push(self.reviewer_card(ix, repo, review, cx));
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(self.glass_group(
                Some("git-code-review"),
                "Code review",
                Some("Repos and their project: Gespan matches each repo to the project whose git remote points at it. Turning a repo on makes its review: a system automation you can tune in Automations but not delete.".into()),
                None,
                None,
                rows,
            ))
            .children(reviewers)
            .into_any_element()
    }

    /// One repo: its name and host, its folder (or the clones to choose
    /// from), what reviews do, and its switch.
    fn repo_row(
        &self,
        ix: usize,
        repo: &RepoFolder,
        review: Option<&CodeReviewRow>,
        inbox: &Entity<crate::inbox::Inbox>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = review.is_some_and(|r| r.enabled);
        let (host, name) = host_and_name(&repo.repo);
        let place = Place::of(repo, review);
        let folder: AnyElement = match &place {
            Place::Folder(path) => quiet::label_with(
                folder_name(path),
                Some(quiet::path(path.clone()).truncate()),
            )
            .into_any_element(),
            Place::NeedsProject => div()
                .child(quiet::line("No project yet"))
                .child(
                    quiet::button(
                        ("settings-review-open-folder", ix),
                        "Clone or open a folder…",
                        quiet::Weight::Ghost,
                    )
                    .debug_selector(move || format!("settings-review-open-folder-{ix}"))
                    .aria_label(format!("Open a folder that clones {name}"))
                    .mt(px(2.))
                    .on_click(|_, window, cx| {
                        // The app's own Open project flow: once a folder
                        // whose remote points here opens, the row has it.
                        window.dispatch_action(Box::new(crate::shell::OpenProject), cx)
                    }),
                )
                .into_any_element(),
            Place::Choose(n) => {
                quiet::label(format!("{n} folders point here"), None).into_any_element()
            }
        };
        // Several clones: one chip per folder, the picked one lit. Shown
        // while a pick stands too, so it can change.
        let chips = (repo.folders.len() > 1).then(|| {
            div().mt(px(4.)).flex().flex_wrap().gap(px(6.)).children(
                repo.folders.iter().enumerate().map(|(fx, folder)| {
                    let picked = repo.folder.as_deref() == Some(folder.as_str());
                    let (key, folder) = (repo.repo.clone(), folder.clone());
                    let inbox = inbox.clone();
                    crate::glass::chip(
                        SharedString::from(format!("settings-review-folder-{ix}-{fx}")),
                        folder_name(&folder),
                        picked,
                    )
                    .debug_selector(move || format!("settings-review-folder-{ix}-{fx}"))
                    .role(Role::Button)
                    .aria_label(format!("Review {name} in {folder}"))
                    .aria_selected(picked)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        inbox.update(cx, |inbox, cx| {
                            inbox.pick_review_folder(key.clone(), folder.clone(), cx)
                        });
                        // A review that runs moves with the pick.
                        if on {
                            cx.emit(SettingsEvent::CodeReview {
                                repo: key.clone(),
                                folder: folder.clone(),
                                on: true,
                            });
                        }
                    }))
                }),
            )
        });
        // The switch, once there is a folder to review in.
        let switch = match &place {
            Place::Folder(folder) => Some(self.review_switch(ix, name, &repo.repo, folder, on, cx)),
            Place::Choose(_) | Place::NeedsProject => None,
        };
        quiet::row(ix == 0)
            .debug_selector(move || format!("settings-review-row-{ix}"))
            .child(columns(
                self.narrow(),
                quiet::label(name.to_owned(), Some(host.into())),
                div().child(folder).children(chips),
                self.reviews_cell(ix, &repo.repo, &place, review, cx),
            ))
            .child(div().w(px(30.)).flex_none().children(switch))
            .into_any_element()
    }

    /// A repo's review switch.
    fn review_switch(
        &self,
        ix: usize,
        name: &str,
        repo: &str,
        folder: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (key, folder) = (repo.to_owned(), folder.to_owned());
        quiet::switch(
            SharedString::from(format!("settings-review-{ix}")),
            format!("Review pull requests of {name}"),
            on,
        )
        .debug_selector(move || format!("settings-review-{ix}"))
        .cursor_pointer()
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(SettingsEvent::CodeReview {
                repo: key.clone(),
                folder: folder.clone(),
                on: !on,
            })
        }))
        .into_any_element()
    }

    /// The Reviews column: when a running review starts, as a picker of
    /// the choices its host offers, else what reviews do.
    fn reviews_cell(
        &self,
        ix: usize,
        repo: &str,
        place: &Place,
        review: Option<&CodeReviewRow>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let which = review
            .filter(|r| r.enabled && matches!(place, Place::Folder(f) if same_folder(&r.cwd, f)))
            .and_then(|r| r.settings.as_ref())
            .map(|s| s.which);
        let Some(which) = which else {
            return quiet::wrap(status(place, review)).into_any_element();
        };
        let choices = which_choices(repo);
        let options = choices
            .iter()
            .map(|&choice| {
                let (id, label) = when_words(choice);
                (id.to_string(), SharedString::from(label), None)
            })
            .collect();
        let current = when_words(which).0;
        let repo = repo.to_owned();
        self.select(
            format!("review-when-{ix}"),
            "Reviews",
            current,
            options,
            Some(STATUS_WIDTH),
            cx,
            move |_, value, cx| {
                if let Some(&which) = choices.iter().find(|&&w| when_words(w).0 == value) {
                    cx.emit(SettingsEvent::TuneCodeReview {
                        repo: repo.clone(),
                        tune: ReviewTune::When(which),
                    })
                }
            },
        )
    }

    /// "Reviewer for <project>": the review's system automation and system
    /// Pilot, then its settings, one [`CardRow`] each.
    fn reviewer_card(
        &self,
        ix: usize,
        repo: &RepoFolder,
        review: &CodeReviewRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (_, name) = host_and_name(&repo.repo);
        // Named for where the review runs: a pick made while it was off
        // saves the pick but leaves the review in its folder.
        let project = folder_name(&review.cwd);
        let mut card = quiet::card()
            .debug_selector(move || format!("settings-reviewer-{ix}"))
            // Named by its repo too: two projects can share a folder name.
            .child(
                quiet::head(format!("Reviewer for {project}")).child(quiet::path(name.to_owned())),
            );
        let mut first = true;
        for row in CardRow::ALL {
            if let Some(row) = self.reviewer_row(row, first, ix, review, cx) {
                card = card.child(row);
                first = false;
            }
        }
        card.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(folders: &[&str], folder: Option<&str>) -> RepoFolder {
        RepoFolder {
            repo: "github:acme/app".into(),
            folders: folders.iter().map(|f| f.to_string()).collect(),
            folder: folder.map(str::to_owned),
        }
    }

    fn review(enabled: bool, learns: bool) -> CodeReviewRow {
        CodeReviewRow {
            repo: "github:acme/app".into(),
            id: "r".into(),
            cwd: "/work/app".into(),
            enabled,
            learns,
            reviewer: None,
            settings: None,
            runs_this_week: 0,
            rules: 0,
        }
    }

    #[test]
    fn a_repo_reviews_in_its_folder_or_asks_for_one() {
        let one = repo(&["/work/app"], Some("/work/app"));
        assert_eq!(Place::of(&one, None), Place::Folder("/work/app".into()));
        // Two clones and no pick: a choice to make.
        let two = repo(&["/work/app", "/work/app-fork"], None);
        assert_eq!(Place::of(&two, None), Place::Choose(2));
        // A second clone reopened the choice: the review keeps its folder,
        // and so its switch, until another is picked.
        assert_eq!(
            Place::of(&two, Some(&review(true, true))),
            Place::Folder("/work/app".into())
        );
        // A picked clone stands while the others still show.
        let picked = repo(&["/work/app", "/work/app-fork"], Some("/work/app-fork"));
        assert_eq!(
            Place::of(&picked, None),
            Place::Folder("/work/app-fork".into())
        );
        // Its project closed: a review keeps its folder, so it can go off.
        let closed = repo(&[], None);
        assert_eq!(
            Place::of(&closed, Some(&review(true, true))),
            Place::Folder("/work/app".into())
        );
        assert_eq!(Place::of(&closed, None), Place::NeedsProject);
    }

    #[test]
    fn the_reviews_column_says_what_reviews_do() {
        let folder = Place::Folder("/work/app".into());
        assert_eq!(status(&folder, Some(&review(true, true))), "On");
        // Made by the Review button: off, but it still learns.
        assert_eq!(
            status(&folder, Some(&review(false, true))),
            "When I press Review"
        );
        // Off in Settings: off, and learning stopped with it.
        assert_eq!(status(&folder, Some(&review(false, false))), "Off");
        assert_eq!(status(&folder, None), "Off");
        assert_eq!(status(&Place::Choose(2), None), "Off until one is chosen");
        assert_eq!(status(&Place::NeedsProject, None), "Needs a project");
        // The folder shown is another clone than the one it runs in: say so.
        let moved = Place::Folder("/work/app-new".into());
        assert_eq!(
            status(&moved, Some(&review(true, true))),
            "Runs in app: switch off and on to move here"
        );
        // The same folder spelled with a trailing slash is not a move.
        let slashed = Place::Folder("/work/app/".into());
        assert_eq!(status(&slashed, Some(&review(true, true))), "On");
        // Off, turning it on runs it in the folder shown.
        assert_eq!(status(&moved, Some(&review(false, false))), "Off");
    }

    #[test]
    fn a_folder_is_named_by_its_last_part() {
        assert_eq!(folder_name("/Users/me/work/gespan/"), "gespan");
        assert_eq!(folder_name("~/Developer/rebase"), "rebase");
    }
}
