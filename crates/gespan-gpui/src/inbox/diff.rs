//! Provider patches use the same virtualized native review as local changes.
use crate::diff_view::DiffFile;
use gespan_core::{
    diff::{Block, Line, LineKind},
    inbox::Diff,
    review_draft::diff_map::DiffMap,
};
use gpui::SharedString;
use std::{collections::HashMap, sync::Arc};

/// The path the forge lists a section's file under, from the lines above its
/// first hunk: the old path for a removed file, and the new path for the rest.
fn section_path(section: &str) -> Option<String> {
    let header = section.split("\n@@").next().unwrap_or(section);
    let file = DiffMap::parse(&format!("diff --git {header}"))
        .files
        .pop()?;
    let removed = header.contains("\n+++ /dev/null");
    Some(if removed {
        file.old_path
    } else {
        file.new_path
    })
}
fn hunk_start(value: &str) -> u32 {
    value
        .trim_start_matches(['+', '-'])
        .split(',')
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
}
fn blocks(section: &str) -> Vec<Block> {
    let (mut old, mut new) = (0, 0);
    let mut lines = vec![];
    let mut in_hunk = false;
    for raw in section.lines() {
        if raw.starts_with("@@ ") {
            let mut parts = raw.split_whitespace().skip(1);
            old = hunk_start(parts.next().unwrap_or("-1"));
            new = hunk_start(parts.next().unwrap_or("+1"));
            in_hunk = true;
            lines.push(Line {
                kind: LineKind::Hunk,
                text: raw.into(),
                old_number: None,
                new_number: None,
                chunk: None,
            });
            continue;
        }
        if !in_hunk {
            continue;
        }
        let (kind, old_number, new_number) = match raw.as_bytes().first() {
            Some(b'+') => {
                let n = new;
                new += 1;
                (LineKind::Add, None, Some(n))
            }
            Some(b'-') => {
                let n = old;
                old += 1;
                (LineKind::Del, Some(n), None)
            }
            Some(b' ') => {
                let (o, n) = (old, new);
                old += 1;
                new += 1;
                (LineKind::Context, Some(o), Some(n))
            }
            _ => continue,
        };
        lines.push(Line {
            kind,
            text: raw[1..].into(),
            old_number,
            new_number,
            chunk: None,
        });
    }
    if lines.is_empty() {
        vec![]
    } else {
        vec![Block::Hunk { lines, chunk: None }]
    }
}
pub(super) fn models(diff: &Diff) -> Vec<DiffFile> {
    // By path only: a file the forge sends no patch for has no section, so
    // positions don't line up. Sections with the same path are all shown, as a
    // type change has two, so none can hide another's hunks.
    let mut sections: HashMap<_, Vec<_>> = HashMap::new();
    let patch = diff.patch.replace("\r\n", "\n");
    for section in patch
        .strip_prefix("diff --git ")
        .unwrap_or(&patch)
        .split("\ndiff --git ")
    {
        if let Some(path) = section_path(section) {
            sections.entry(path).or_default().push(section);
        }
    }
    diff.files
        .iter()
        .map(|file| {
            let sections = sections.get(&file.path).map_or(&[][..], Vec::as_slice);
            let blocks = sections
                .iter()
                .flat_map(|section| blocks(section))
                .collect::<Vec<_>>();
            // Only a marker line of its own, without hunks: a name or a hunk may
            // hold these words too.
            let binary = blocks.is_empty()
                && sections.iter().any(|section| {
                    section
                        .lines()
                        .skip(1)
                        .any(|line| line.starts_with("Binary files ") || line == "GIT binary patch")
                });
            DiffFile {
                id: SharedString::from(format!("inbox-diff-{}", file.path)),
                path: file.path.clone(),
                label: file.path.clone(),
                binary,
                too_large: diff.truncated && sections.is_empty(),
                empty_message: if sections.is_empty() && !diff.truncated {
                    Some("No textual diff".into())
                } else {
                    None
                },
                additions: file.additions.max(0).min(u32::MAX as i64) as u32,
                deletions: file.deletions.max(0).min(u32::MAX as i64) as u32,
                blocks: Arc::new(blocks),
                can_stage: false,
                can_discard: false,
                can_stage_hunk: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gespan_core::inbox;

    fn diff(paths: &[&str], patch: &str, truncated: bool) -> Vec<DiffFile> {
        models(&Diff {
            files: paths
                .iter()
                .map(|path| inbox::DiffFile {
                    path: path.to_string(),
                    additions: 1,
                    deletions: 1,
                })
                .collect(),
            patch: patch.into(),
            truncated,
            ..Diff::default()
        })
    }
    /// The hunk lines a file shows, without the `@@` lines.
    fn shown(file: &DiffFile) -> Vec<&str> {
        file.blocks
            .iter()
            .flat_map(Block::lines)
            .filter(|line| line.kind != LineKind::Hunk)
            .map(|line| line.text.as_str())
            .collect()
    }
    fn changed(path: &str, text: &str) -> String {
        format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n+{text}\n")
    }
    fn removed(path: &str, text: &str) -> String {
        format!(
            "diff --git a/{path} b/{path}\ndeleted file mode 100644\n--- a/{path}\n+++ /dev/null\n@@ -1 +0,0 @@\n-{text}\n"
        )
    }

    #[test]
    fn a_file_left_out_of_the_patch_shows_no_other_files_hunks() {
        let patch = changed("a.rs", "a") + &changed("b.rs", "b");
        let files = diff(&["Cargo.lock", "a.rs", "b.rs", "z.png"], &patch, true);
        assert!(files[0].blocks.is_empty());
        assert!(files[0].too_large, "the patch is missing files");
        assert_eq!(files[0].empty_message, None);
        assert_eq!(shown(&files[1]), ["a"]);
        assert_eq!(shown(&files[2]), ["b"]);
        assert!(files[3].blocks.is_empty() && files[3].too_large);
        assert!(!files[1].too_large && !files[2].too_large);
    }

    #[test]
    fn a_file_left_out_of_a_whole_patch_says_it_has_no_textual_diff() {
        let files = diff(&["moved.rs", "a.rs"], &changed("a.rs", "a"), false);
        assert!(files[0].blocks.is_empty() && !files[0].too_large);
        assert_eq!(files[0].empty_message.as_deref(), Some("No textual diff"));
        assert_eq!(files[1].empty_message, None);
        let none = diff(&["a.rs"], "", false);
        assert_eq!(none[0].empty_message.as_deref(), Some("No textual diff"));
    }

    #[test]
    fn a_removed_file_after_a_gap_shows_its_own_lines() {
        let patch = removed("gone.rs", "gone") + &changed("last.rs", "last");
        let files = diff(&["Cargo.lock", "gone.rs", "last.rs"], &patch, true);
        assert!(files[0].blocks.is_empty());
        assert_eq!(shown(&files[1]), ["gone"]);
        assert_eq!(shown(&files[2]), ["last"]);
    }

    /// GitHub and git send these without `---` and `+++` lines, and Azure
    /// DevOps builds the binary one.
    #[test]
    fn sections_without_path_lines_are_matched_by_their_other_headers() {
        let patch = "diff --git a/logo b/x.png b/logo b/x.png\nBinary files a/logo b/x.png and b/logo b/x.png differ\n\
            diff --git a/old.png b/old.png\ndeleted file mode 100644\nindex 1..0\nBinary files a/old.png and /dev/null differ\n\
            diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n\
            diff --git a/from b/one.rs b/to b/two.rs\nsimilarity index 100%\nrename from from b/one.rs\nrename to to b/two.rs\n"
            .to_string()
            + &changed("a.rs", "a");
        let files = diff(
            &[
                "Cargo.lock",
                "a.rs",
                "to b/two.rs",
                "run.sh",
                "old.png",
                "logo b/x.png",
            ],
            &patch,
            true,
        );
        assert!(files[0].too_large && !files[0].binary);
        assert_eq!(shown(&files[1]), ["a"]);
        for file in &files[2..4] {
            assert!(file.blocks.is_empty() && !file.binary, "{}", file.path);
            assert!(!file.too_large, "{} is in the patch", file.path);
        }
        assert!(files[4].binary && files[5].binary);
    }

    #[test]
    fn gits_quoted_and_tab_ended_paths_are_matched() {
        let patch = "diff --git \"a/caf\\303\\251.rs\" \"b/caf\\303\\251.rs\"\n--- \"a/caf\\303\\251.rs\"\n+++ \"b/caf\\303\\251.rs\"\n@@ -1 +1 @@\n+edit\n\
            diff --git \"a/gar\\303\\247on.rs\" \"b/gar\\303\\247on.rs\"\ndeleted file mode 100644\n--- \"a/gar\\303\\247on.rs\"\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone\n\
            diff --git \"a/th\\303\\251 \\\"1\\\".png\" \"b/th\\303\\251 \\\"1\\\".png\"\nBinary files differ\n\
            diff --git a/my file.rs b/my file.rs\n--- a/my file.rs\t\n+++ b/my file.rs\t\n@@ -1 +1 @@\n+space\n";
        let files = diff(
            &[
                "Cargo.lock",
                "my file.rs",
                "thé \"1\".png",
                "garçon.rs",
                "café.rs",
            ],
            patch,
            true,
        );
        assert!(files[0].too_large);
        assert_eq!(shown(&files[1]), ["space"]);
        assert!(files[2].binary);
        assert_eq!(shown(&files[3]), ["gone"]);
        assert_eq!(shown(&files[4]), ["edit"]);
    }

    #[test]
    fn gitlab_renames_and_removals_are_matched() {
        let patch = "diff --git a/old.rs b/new.rs\nrename from old.rs\nrename to new.rs\n--- a/old.rs\n+++ b/new.rs\n@@ -1 +1 @@\n+moved\n\
            diff --git a/added.rs b/added.rs\nnew file mode 100644\n--- /dev/null\n+++ b/added.rs\n@@ -0,0 +1 @@\n+added\n"
            .to_string()
            + &removed("gone.rs", "gone");
        let files = diff(&["big.json", "gone.rs", "added.rs", "new.rs"], &patch, true);
        assert!(files[0].too_large);
        assert_eq!(shown(&files[1]), ["gone"]);
        assert_eq!(shown(&files[2]), ["added"]);
        assert_eq!(shown(&files[3]), ["moved"]);
    }

    /// A hunk may hold text that looks like headers, as a patch fixture does.
    #[test]
    fn header_text_inside_a_hunk_is_not_a_header() {
        let patch = "diff --git a/fix.patch b/fix.patch\n--- a/fix.patch\n+++ b/fix.patch\n@@ -1,2 +1,3 @@\n--- a/gone.rs\n+diff --git a/a.rs b/a.rs\n+++ b/a.rs\n+tail\n"
            .to_string()
            + &removed("gone.rs", "gone");
        let files = diff(&["a.rs", "fix.patch", "gone.rs"], &patch, false);
        assert!(files[0].blocks.is_empty());
        assert_eq!(
            shown(&files[1]),
            [
                "-- a/gone.rs",
                "diff --git a/a.rs b/a.rs",
                "++ b/a.rs",
                "tail"
            ]
        );
        assert_eq!(shown(&files[2]), ["gone"]);
    }

    /// git writes a file turned into a symlink as a removal then an addition.
    #[test]
    fn a_type_change_shows_both_sections() {
        let patch = removed("link", "text")
            + "diff --git a/link b/link\nnew file mode 120000\n--- /dev/null\n+++ b/link\n@@ -0,0 +1 @@\n+target\n";
        assert_eq!(
            shown(&diff(&["link"], &patch, false)[0]),
            ["text", "target"]
        );
    }

    /// A reviewer must see every hunk, whatever else the pull request adds.
    #[test]
    fn another_files_section_never_hides_a_files_hunks() {
        // git ends a name with a space in a tab.
        let patch = changed("a.rs", "real")
            + "diff --git a/a.rs  b/a.rs \n--- a/a.rs \t\n+++ b/a.rs \t\n@@ -1 +1 @@\n+decoy\n";
        let files = diff(&["a.rs", "a.rs "], &patch, false);
        assert_eq!(shown(&files[0]), ["real"]);
        assert_eq!(shown(&files[1]), ["decoy"]);

        // A name with a tab, in a patch built without git's quoting.
        let patch = changed("a.rs", "real") + &changed("a.rs\tx", "decoy");
        assert_eq!(shown(&diff(&["a.rs"], &patch, false)[0]), ["real", "decoy"]);

        let patch = changed("a.rs", "real")
            + "diff --git a/a.rs b/a.rs\nBinary files a/a.rs and b/a.rs differ\n";
        let file = &diff(&["a.rs"], &patch, false)[0];
        assert_eq!(shown(file), ["real"]);
        assert!(!file.binary);

        let file = &diff(&["a.rs"], &changed("a.rs", "Binary files "), false)[0];
        assert!(!file.binary, "the words are in a hunk");
    }

    #[test]
    fn a_binary_file_whose_name_ends_in_a_space_is_matched() {
        let patch = "diff --git a/x.png  b/x.png \nBinary files a/x.png  and b/x.png  differ\n";
        let files = diff(&["x.png", "x.png "], patch, false);
        assert!(!files[0].binary);
        assert!(files[1].binary);
    }

    #[test]
    fn a_name_holding_the_binary_words_is_not_binary() {
        let patch = "diff --git a/Binary files x b/Binary files x\nold mode 100644\nnew mode 100755\n\
            diff --git a/GIT binary patch b/GIT binary patch\nold mode 100644\nnew mode 100755\n\
            diff --git a/real.png b/real.png\nindex 1..2\r\nGIT binary patch\r\nliteral 1\n";
        let files = diff(
            &["Binary files x", "GIT binary patch", "real.png"],
            patch,
            false,
        );
        assert!(!files[0].binary && !files[1].binary);
        assert!(files[2].binary);
    }

    #[test]
    fn a_windows_line_ending_patch_keeps_each_files_hunks() {
        let patch = (changed("a.rs", "a") + &removed("b.rs", "b")).replace('\n', "\r\n");
        let files = diff(&["a.rs", "b.rs"], &patch, false);
        assert_eq!(shown(&files[0]), ["a"]);
        assert_eq!(shown(&files[1]), ["b"]);
    }
}
