use super::*;
use crate::inbox::Check;

fn pr(provider: &str, number: i64, updated: &str) -> Item {
    Item {
        provider: provider.into(),
        kind: "pr".into(),
        number,
        title: format!("PR {number}"),
        url: format!("https://example.com/acme/app/pull/{number}"),
        state: "open".into(),
        updated_at: updated.into(),
        repo: "acme/app".into(),
        project_path: "/repo".into(),
        ..Default::default()
    }
}
fn said(id: &str, kind: &str, author: &str, body: &str) -> Comment {
    Comment {
        id: id.into(),
        kind: kind.into(),
        author: author.into(),
        permission: "write".into(),
        body: body.into(),
        created_at: "2026-11-11T10:00:00Z".into(),
        url: format!("https://example.com/c/{id}"),
        ..Default::default()
    }
}
#[test]
fn a_comment_item_is_timed_by_the_comment_not_the_pull_request() {
    // A reviewer's posting window compares this time with when its
    // review ran, so it must be when the comment was made, on either
    // forge, however recently the pull request itself changed.
    for provider in ["github", "gitlab"] {
        let pr = pr(provider, 7, "2026-11-28T17:00:00Z");
        let item = comment_items(&pr, &[said("c1", "comment", "alice", "x")], "").remove(0);
        assert_eq!(item.updated_at, "2026-11-11T10:00:00Z", "{provider}");
        assert_eq!(
            item.updated_ms(),
            crate::inbox::timestamp_ms("2026-11-11T10:00:00Z"),
            "{provider}"
        );
    }
}
fn watch(provider: &str, event: &str, since: i64) -> Watch {
    Watch {
        provider: provider.into(),
        event: event.into(),
        cwd: "/repo".into(),
        since,
    }
}

#[test]
fn every_kind_of_comment_and_reply_is_its_own_event() {
    let mut thread = said("t1", "review_comment", "alice", "Rename this");
    thread.path = "src/login.rs".into();
    thread.line = Some(42);
    thread.replies = vec![said("t2", "review_comment", "bob", "Agreed")];
    let mut approved = said("r1", "review", "carol", "");
    approved.state = "APPROVED".into();
    let mut silent = said("r2", "review", "carol", "  ");
    silent.state = "COMMENTED".into();
    let mut stranger = said("c9", "comment", "mallory", "Hi");
    stranger.permission = "read".into();
    let comments = [
        said("c1", "comment", "alice", "Looks good"),
        thread,
        approved,
        silent,
        said("", "comment", "alice", "No id"),
        said("c2", "comment", "Gespan-Bot", "Pushed a fix"),
        stranger,
    ];
    let items = comment_items(&pr("github", 7, ""), &comments, "@gespan-bot");
    let seen: Vec<_> = items
        .iter()
        .map(|item| {
            let o = item.occurrence.as_ref().unwrap();
            (
                o.id.as_str(),
                o.author.as_str(),
                o.body.as_str(),
                o.mine,
                o.trusted,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("c1", "alice", "Looks good", false, true),
            (
                "t1",
                "alice",
                "On src/login.rs:42:\nRename this",
                false,
                true
            ),
            ("t2", "bob", "Agreed", false, true),
            ("r1", "carol", "Approved these changes.", false, true),
            ("c2", "Gespan-Bot", "Pushed a fix", true, true),
            ("c9", "mallory", "Hi", false, false),
        ]
    );
    let first = &items[0];
    assert_eq!(
        first.occurrence.as_ref().unwrap().event,
        GITHUB_COMMENT_EVENT
    );
    assert_eq!(first.kind, "pr");
    assert_eq!(first.url, "https://example.com/c/c1");
    assert_eq!(first.created_at, "2026-11-11T10:00:00Z");
    assert_eq!(first.project_path, "/repo");
    assert_eq!(first.key(), "github:acme/app:pr:7:pull_request_comment:c1");
    assert_ne!(first.key(), pr("github", 7, "").key());
    // On GitLab the same comment raises GitLab's event.
    let gitlab = comment_items(&pr("gitlab", 7, ""), &comments[..1], "");
    assert_eq!(
        gitlab[0].occurrence.as_ref().unwrap().event,
        GITLAB_COMMENT_EVENT
    );
    // A comment without a link points at the pull request; a huge one is cut.
    let mut long = said(
        "c3",
        "comment",
        "alice",
        &"x".repeat(MAX_OCCURRENCE_TEXT * 2),
    );
    long.url.clear();
    let item = comment_items(&pr("github", 7, ""), &[long], "").remove(0);
    assert_eq!(item.url, "https://example.com/acme/app/pull/7");
    assert_eq!(
        item.occurrence.unwrap().body.chars().count(),
        MAX_OCCURRENCE_TEXT
    );
    // Event items survive being saved for a retry; old ones have none.
    let saved: Item = serde_json::from_str(&serde_json::to_string(first).unwrap()).unwrap();
    assert_eq!(&saved, first);
    assert_eq!(serde_json::from_str::<Item>("{}").unwrap().occurrence, None);
    assert!(!serde_json::to_string(&pr("github", 7, ""))
        .unwrap()
        .contains("occurrence"));
}

#[test]
fn only_failing_checks_raise_events_named_by_workflow_and_commit() {
    let checks = Checks {
        head_oid: "abc1234def".into(),
        checks: vec![
            Check {
                name: "test".into(),
                workflow: "CI".into(),
                state: "fail".into(),
                completed_at: Some("2026-11-11T09:05:00Z".into()),
                ..Default::default()
            },
            Check {
                name: "deploy/preview".into(),
                state: "fail".into(),
                started_at: Some("2026-11-11T09:02:00Z".into()),
                url: Some("https://deploy.example/1".into()),
                ..Default::default()
            },
            Check {
                name: "lint".into(),
                state: "pending".into(),
                ..Default::default()
            },
            Check {
                name: "build".into(),
                state: "pass".into(),
                ..Default::default()
            },
        ],
    };
    let items = check_failed_items(&pr("github", 7, "2026-11-11T08:00:00Z"), &checks);
    let seen: Vec<_> = items
        .iter()
        .map(|item| {
            let o = item.occurrence.as_ref().unwrap();
            (
                o.id.as_str(),
                o.body.as_str(),
                item.created_at.as_str(),
                item.url.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (
                "abc1234def:CI / test",
                "Check \"CI / test\" failed on commit abc1234.",
                "2026-11-11T09:05:00Z",
                "https://example.com/acme/app/pull/7"
            ),
            (
                "abc1234def:deploy/preview",
                "Check \"deploy/preview\" failed on commit abc1234.",
                "2026-11-11T09:02:00Z",
                "https://deploy.example/1"
            ),
        ]
    );
}

#[test]
fn a_review_command_comment_raises_the_command_event_on_both_forges() {
    for (provider, comment_event, command_event) in [
        ("github", GITHUB_COMMENT_EVENT, GITHUB_REVIEW_COMMAND_EVENT),
        ("gitlab", GITLAB_COMMENT_EVENT, GITLAB_REVIEW_COMMAND_EVENT),
    ] {
        let mut inline = said("c4", "review_comment", "alice", "/gespan review");
        inline.path = "src/a.rs".into();
        inline.line = Some(3);
        let comments = [
            said("c1", "comment", "alice", "/gespan review"),
            said(
                "c2",
                "comment",
                "alice",
                "\n  /GESPAN Review focus on auth\nthanks",
            ),
            said("c3", "comment", "alice", "Please /gespan review this"),
            said("c5", "comment", "alice", "/gespan reviewer"),
            said("c6", "comment", "alice", "/gespan"),
            said("c7", "comment", "alice", "/review"),
            inline,
        ];
        let items = comment_items(&pr(provider, 7, ""), &comments, "");
        let events: Vec<(&str, &str)> = items
            .iter()
            .map(|i| {
                let o = i.occurrence.as_ref().unwrap();
                (o.id.as_str(), o.event.as_str())
            })
            .collect();
        assert_eq!(
            events,
            [
                ("c1", command_event),
                ("c2", command_event),
                ("c3", comment_event),
                ("c5", comment_event),
                ("c6", comment_event),
                ("c7", comment_event),
                ("c4", command_event),
            ],
            "{provider}"
        );
        // The asker's note stays in the body as data.
        assert!(items[1]
            .occurrence
            .as_ref()
            .unwrap()
            .body
            .contains("focus on auth"));
    }
}

#[test]
fn comments_are_read_when_only_the_review_command_is_watched() {
    let since = crate::inbox::timestamp_ms("2026-11-11T09:00:00Z");
    let watches = [
        watch("github", GITHUB_REVIEW_COMMAND_EVENT, since),
        watch("gitlab", GITLAB_REVIEW_COMMAND_EVENT, since),
    ];
    // An old row has no provider: it is GitHub's.
    let listed = [("github", 1), ("gitlab", 3), ("", 5)]
        .map(|(host, number)| pr(host, number, "2026-11-11T10:00:00Z"));
    let mut fake = Fake::default();
    for (number, id) in [(1, "a"), (3, "b"), (5, "c")] {
        fake.comments.insert(
            number,
            Ok(vec![said(id, "comment", "alice", "/gespan review")]),
        );
    }
    let out = watch_events(&watches, &listed, &HashMap::new(), &mut fake);
    assert_eq!(
        out.items.iter().map(Item::key).collect::<Vec<_>>(),
        [
            "github:acme/app:pr:1:pull_request_review_command:a",
            "gitlab:acme/app:pr:3:merge_request_review_command:b",
            "github:acme/app:pr:5:pull_request_review_command:c"
        ]
    );
}

/// Answers from memory and records what it was asked.
#[derive(Default)]
struct Fake {
    comments: HashMap<i64, Result<Vec<Comment>, String>>,
    open: Vec<(Item, Checks)>,
    review: Vec<(Item, Checks)>,
    merged: Vec<(Item, String, String)>,
    assigned: Vec<Item>,
    asked: Vec<String>,
}
impl EventSource for Fake {
    fn login(&mut self, provider: &str, project: &str) -> Result<String, String> {
        self.asked.push(format!("login {provider} {project}"));
        Ok("gespan-bot".into())
    }
    fn comments(&mut self, item: &Item) -> Result<Vec<Comment>, String> {
        self.asked
            .push(format!("comments {} {}", item.provider, item.number));
        self.comments
            .get(&item.number)
            .cloned()
            .unwrap_or(Ok(Vec::new()))
    }
    fn open_pull_requests(
        &mut self,
        _provider: &str,
        project: &str,
        repo: &str,
        review_requested: bool,
    ) -> Result<Vec<(Item, Checks)>, String> {
        self.asked
            .push(format!("open {project} {repo} review={review_requested}"));
        Ok(if review_requested {
            self.review.clone()
        } else {
            self.open.clone()
        })
    }
    fn merged_pull_requests(
        &mut self,
        _provider: &str,
        project: &str,
        repo: &str,
    ) -> Result<Vec<(Item, String, String)>, String> {
        self.asked.push(format!("merged {project} {repo}"));
        Ok(self.merged.clone())
    }
    fn assigned_issues(
        &mut self,
        _provider: &str,
        project: &str,
        repo: &str,
    ) -> Result<Vec<Item>, String> {
        self.asked.push(format!("assigned {project} {repo}"));
        Ok(self.assigned.clone())
    }
}

#[test]
fn comments_are_read_only_for_changed_open_pull_requests_and_failures_are_retried() {
    let since = crate::inbox::timestamp_ms("2026-11-11T09:00:00Z");
    let watches = [
        watch("github", GITHUB_COMMENT_EVENT, since),
        watch("gitlab", GITLAB_COMMENT_EVENT, since),
    ];
    let mut merged = pr("github", 4, "2026-11-11T10:00:00Z");
    merged.state = "merged".into();
    let mut elsewhere = pr("github", 5, "2026-11-11T10:00:00Z");
    elsewhere.project_path = "/other".into();
    let mut issue = pr("github", 6, "2026-11-11T10:00:00Z");
    issue.kind = "issue".into();
    let listed = vec![
        pr("github", 1, "2026-11-11T10:00:00Z"),
        pr("github", 2, "2026-11-11T10:00:00Z"),
        pr("gitlab", 3, "2026-11-11T10:00:00Z"),
        merged,
        elsewhere,
        issue,
        pr("github", 7, "2026-11-11T08:00:00Z"),
    ];
    let mut fake = Fake::default();
    fake.comments
        .insert(1, Ok(vec![said("a", "comment", "alice", "Hi")]));
    fake.comments.insert(2, Err("GitHub is unreachable".into()));
    fake.comments
        .insert(3, Ok(vec![said("b", "comment", "alice", "Hallo")]));
    let mut read = HashMap::new();
    let out = watch_events(&watches, &listed, &read, &mut fake);
    assert_eq!(
        out.items.iter().map(Item::key).collect::<Vec<_>>(),
        [
            "github:acme/app:pr:1:pull_request_comment:a",
            "gitlab:acme/app:pr:3:merge_request_comment:b"
        ]
    );
    assert_eq!(out.errors, ["GitHub is unreachable"]);
    assert_eq!(
        out.read
            .iter()
            .map(|(key, _)| key.as_str())
            .collect::<Vec<_>>(),
        [listed[0].key(), listed[2].key()]
    );
    assert_eq!(
        fake.asked,
        [
            "login github /repo",
            "comments github 1",
            "comments github 2",
            "login gitlab /repo",
            "comments gitlab 3"
        ],
        "the account is looked up once per forge and project"
    );
    // Nothing else is watched, so no list calls were made.
    read.extend(out.read);

    // Next refresh: only the one that failed is asked again, until
    // another one changes.
    let mut fake = Fake::default();
    watch_events(&watches, &listed, &read, &mut fake);
    assert_eq!(fake.asked, ["login github /repo", "comments github 2"]);
    let mut changed = listed.clone();
    changed[0] = pr("github", 1, "2026-11-11T11:00:00Z");
    let mut fake = Fake::default();
    watch_events(&watches, &changed, &read, &mut fake);
    assert_eq!(
        fake.asked,
        [
            "login github /repo",
            "comments github 1",
            "comments github 2"
        ]
    );
    // With nobody watching, nothing is asked at all.
    let mut fake = Fake::default();
    let out = watch_events(&[], &listed, &HashMap::new(), &mut fake);
    assert!(out.items.is_empty() && fake.asked.is_empty());
}

#[test]
fn list_events_are_asked_once_per_watched_repository_and_land_in_its_project() {
    let watches = [
        watch("github", CHECK_FAILED_EVENT, 0),
        watch("github", REVIEW_REQUESTED_EVENT, 0),
        watch("github", MERGED_EVENT, 0),
        watch("github", ISSUE_ASSIGNED_EVENT, 0),
    ];
    // The list gives the repository (an old row's is GitHub); gh's items have no project.
    let bare = |number: i64, kind: &str| Item {
        kind: kind.into(),
        number,
        title: format!("Item {number}"),
        updated_at: "2026-11-11T10:00:00Z".into(),
        repo: "acme/app".into(),
        ..Default::default()
    };
    let failing = Checks {
        head_oid: "abc".into(),
        checks: vec![Check {
            name: "test".into(),
            state: "fail".into(),
            ..Default::default()
        }],
    };
    let mut fake = Fake {
        open: vec![(bare(1, "pr"), failing.clone())],
        review: vec![(bare(2, "pr"), failing)],
        merged: vec![(bare(3, "pr"), "2026-11-11T10:00:00Z".into(), "alice".into())],
        assigned: vec![bare(4, "issue")],
        ..Default::default()
    };
    let mut other = pr("gitlab", 9, "2026-11-11T10:00:00Z");
    other.repo = "acme/gl".into();
    let listed = vec![
        pr("", 10, "2026-11-11T10:00:00Z"),
        pr("github", 11, "2026-11-11T10:00:00Z"),
        other,
    ];
    let out = watch_events(&watches, &listed, &HashMap::new(), &mut fake);
    assert_eq!(
        fake.asked,
        [
            "open /repo acme/app review=false",
            "open /repo acme/app review=true",
            "merged /repo acme/app",
            "login github /repo",
            "assigned /repo acme/app"
        ],
        "one repository, asked once, however many of its items are listed"
    );
    let seen: Vec<_> = out
        .items
        .iter()
        .map(|item| {
            (
                item.provider.as_str(),
                item.project_path.as_str(),
                item.number,
                item.occurrence.as_ref().unwrap().event.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("github", "/repo", 1, CHECK_FAILED_EVENT),
            ("github", "/repo", 2, REVIEW_REQUESTED_EVENT),
            ("github", "/repo", 3, MERGED_EVENT),
            ("github", "/repo", 4, ISSUE_ASSIGNED_EVENT),
        ]
    );
    // A project nobody watches for these is not asked.
    let mut fake = Fake::default();
    let mut elsewhere = pr("github", 10, "2026-11-11T10:00:00Z");
    elsewhere.project_path = "/other".into();
    watch_events(&watches, &[elsewhere], &HashMap::new(), &mut fake);
    assert!(fake.asked.is_empty());
}

#[test]
fn an_author_whose_permission_cannot_be_found_is_not_trusted_and_not_asked_again() {
    // An old row with no provider is GitHub, and shares GitHub's answers.
    for provider in ["github", ""] {
        let mut live = LiveEvents::new(Service {
            data_dir: std::env::temp_dir(),
            cwd: std::env::temp_dir(),
        });
        // A project on another machine cannot be asked through this machine's
        // gh, and a bot's login is not one GitHub's permission lookup takes.
        let item = Item {
            provider: provider.into(),
            repo: "acme/app".into(),
            project_path: "remote://box/work/app".into(),
            ..Default::default()
        };
        let mut comment = said("c1", "comment", "alice", "Hi");
        comment.permission.clear();
        comment.author_association = "OWNER".into();
        live.mark_permission(&item, &mut comment);
        assert_eq!(comment.permission, "");
        assert!(
            !comment_items(&pr("github", 7, ""), &[comment.clone()], "")[0]
                .occurrence
                .as_ref()
                .unwrap()
                .trusted
        );
        // The answer is kept for the refresh, so the next comment by the same
        // author is not looked up again.
        assert_eq!(
            live.access
                .get(&("github".into(), "acme/app".into(), "alice".into())),
            Some(&String::new())
        );
    }
}

#[test]
fn a_project_on_another_machine_is_not_asked_through_this_machines_gh() {
    let mut live = LiveEvents::new(Service {
        data_dir: std::env::temp_dir(),
        cwd: std::env::temp_dir(),
    });
    let error = live
        .open_pull_requests("github", "remote://box/work/app", "acme/app", false)
        .unwrap_err();
    assert!(error.contains("on another machine"), "{error}");
    assert!(live.login("github", "remote://box/work/app").is_err());
}
