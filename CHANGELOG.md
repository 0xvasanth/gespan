# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.6] - 2026-11-30

### Added

- **Code review per repository:** Settings › Git › Code review lists each
  GitHub and GitLab repository you have open. Turning one on makes a system
  review automation: you choose when it reviews, the reviewer and where
  findings go, and Gespan keeps its prompt, folder and read-only mode. The
  pull request header has a Review button that runs it, once, without
  turning it on.
- **A reviewer Pilot that learns:** each reviewed repository gets a locked
  reviewer Pilot with Learned and Reviews tabs. When you, or someone who can
  push, comment on a pull request it reviewed, a separate run turns the
  correction into a rule that later reviews carry. A pull request's author
  can't teach it, unless the author is you, and its text is never learned.

### Changed

- **Review automations set to Post now comment on lines:** Gespan places
  each finding on its file and line and submits the review at once, where
  Post used to leave one comment. This applies to existing Post automations.
  GitLab and Pi/Omp ones, which used to keep findings in Gespan, now post
  too. If submitting fails, the draft waits in My tasks.
- **The project switcher says which machine a project is on:** a chip beside
  every project names this computer or the remote machine, and the project's
  folder shows under its name.
- **The tab tooltip hangs under its tab:** it shows the project, branch and
  whether the tab is working, needs you or is idle.

### Fixed

- **A message sent as Claude finishes gets its answer in the same turn:** the
  answer streams with "Answering your follow-up…" instead of appearing on
  the next send, every such message is waited for, and an agent that still
  owes an answer isn't reused for your next message.
- **A late answer no longer shows twice:** it isn't repeated under a "From
  terminal" marker on the next send.
- **A queued message on a remote project isn't marked "not accepted" after
  it was delivered:** once the host confirms it, it stays delivered.
- **Review agents can read the pull request:** they are told the exact reads
  they're allowed, which were refused before.
- **Long pull requests open in Files:** GitHub refuses a diff past 20,000
  lines, so Files showed an HTTP 406 error. The diff now loads file by
  file, and a file GitHub sends no patch for says it's too large.
- **A reply in Files says who it answers:** the reply box in a review
  thread reads "Reply to …, in this thread", where it showed the file path
  and cut the name off.
- **Review threads in Files look as designed:** a "Prompt for AI agents"
  block opens in one click and shows its code, cards run across the pane,
  Show more is a link, and review bots' pictures load.
- **Reviewing a long pull request with Pi or omp:** Gespan reads its files
  one by one when GitHub refuses the whole diff, where the review failed to
  start.

## [0.3.5] - 2026-11-28

### Changed

- **Git is now called Pull requests:** the rail, the page, its tab, Home's
  tile, the app menu and Settings say Pull requests.
- **Review comments on a range of lines, inline as on GitHub:** in a pull
  request's Files, the "+" beside a line opens the comment box under it
  instead of a popover. Drag from the "+" across lines, or shift-click
  another line's "+", to comment on a range. Saved comments stay under their
  lines as pending cards with Edit and Delete until the review is sent, and
  ranges reach GitHub, GitLab and Azure DevOps.
- **Review threads in Files read and reply like GitHub:** a thread under
  its line shows avatars and rendered Markdown, folds a `<details>` block
  to its summary and clamps a long comment with Show more. Reply opens the
  same box as a review comment, Tone and Polish included, inside the
  thread, and posts at once instead of with your review; Resolve sits on
  the thread. Resolved threads start folded to one line, any thread folds
  by hand, an outdated one sits at the top of its file saying where it
  was, and several threads on a line say which is which. Lines with
  threads light their number, and each file counts its open threads.
  GitLab and Azure DevOps threads now show in Files too.
- **Reply right under the comment:** every comment on a pull request's
  Overview has Reply. The box opens under that comment with Tone and
  Polish, not in the composer at the bottom. Review threads, GitLab
  discussions and Azure DevOps threads take the reply in the thread; a
  GitHub general comment gets a quote reply, a new comment that quotes it
  and mentions its author. Several boxes can be open at once. A reply shows
  under its thread while it sends, and keeps Retry and Edit there if it
  fails. Threads can be resolved and reopened on GitHub, GitLab and Azure
  DevOps; resolved threads fold to one line, long threads fold their
  earlier replies, and runs of bot comments fold together.
- **Polish works quietly in the background:** a review comment's rewrite
  no longer opens the Ask panel or adds a turn to the pull request's Ask
  chat. It's a one-off request with no tools and no session; the rewrite
  just appears in the comment box. Use and Keep mine leave the cursor in
  the comment, so ⌘↩ saves it straight away, and a comment box in a narrow
  diff puts its buttons on a second row instead of past its edge.
- **Tone and Polish on every review comment:** each comment box in Files has
  its own Direct / Friendly / Suggestion tone and Polish, and the rewrite
  shows in that box to Use, Try again or Keep mine.
- **Submit review, as on GitHub:** the bar under Files is a slim line with
  what's drafted and Submit review. Its panel takes an optional summary
  (with tone and Polish) and the verdict: Comment, Approve or Request
  changes.
- **Existing review comments show on their lines:** the pull request's own
  review threads appear in Files under the lines they're on, with their
  replies, and a refresh button syncs the diff and comments with GitHub.

### Fixed

- **Linked GitHub activity no longer uses up the GitHub rate limit:** when
  one issue or pull request linked to a session had been deleted, moved or
  made private, the check for new activity threw away the whole answer and
  asked GitHub about every linked item one by one, every minute, from every
  running Gespan. That spent the hour's 5,000 requests in under half an
  hour. It now keeps the items GitHub found, never asks item by item, skips
  feeds that are gone until their item changes, and after a timeout or rate
  limit waits 2, 4, 8 and then 15 minutes before asking again.
- **Pull requests no longer time out on large repositories or burn the
  GitHub rate limit:** the list asks GitHub once per repository for review
  fields and check counts instead of every check of every pull request,
  which made GitHub answer 504 on repositories like n8n. It fetches open
  pull requests only, skips repositories GitHub says haven't changed (a free
  conditional request), and backs off for 1 to 15 minutes after a timeout or
  rate limit, keeping the last list on screen. Remote projects ask the same
  way.
- **The view tabs no longer truncate to "Ne… 0":** the list opens at 420px,
  never narrower than 400px, and below 440px Filters shrinks to its icon.

## [0.3.4] - 2026-11-27

### Changed

- **The selected tab stays readable in a crowded top nav:** with many tabs
  open, the selected tab keeps the full tab width for its icon, project,
  title and close button while the others share the rest.
- **Every tab has a tooltip:** resting on a tab shows its whole title, its
  project in the project's colour, its branch and whether it's working.

### Fixed

- A workspace saved with the old "grouped" or "this project" top bar choice
  now loads and saves as all projects, which is what the top bar shows.

## [0.3.3] - 2026-11-27

### Added

- **Shared tools in first-run setup:** a new Tools step finds the MCP servers
  your agents already use and moves them into Gespan's shared catalogue in one
  step, with the MCP hub on by default for new installs. Each server lists the
  variables and headers it will get, servers that can't move are named, and
  servers an agent had off stay off.
- **Pilots ask with a decision card:** a Pilot can ask a question with one to
  four one-tap answers. Until it's answered the Pilot shows as needing you in
  the rail, My tasks and its title-bar tab.
- **Pilot turns show live:** every message appears as it arrives, with its
  time. Steps and background jobs show as a trace that folds to one line when
  the turn ends ("Worked for 4m 10s · 7 steps · 3 sessions started").
- **Git line comments land on their lines:** a comment on a diff line is
  drafted on that line and sent with the review as a real review comment on
  GitHub, GitLab and Azure DevOps.

### Changed

- **A two-zone left nav:** an Everywhere card (Search, Home, My tasks, Git,
  Automations) and a This project card (switcher, New thread, Pilots, Now and
  Sessions). Every session shows once, and the running card is always shown.
- **One flat top nav:** every project's tabs sit side by side, each led by its
  project's icon in the project's colour. Projects with no colour get the
  least-used one, so open projects no longer share a colour.
- **Runs moves into Automations:** All runs is the first pane of Automations,
  with running runs on top and a card for each failing automation.
- **Inbox is now Git, a review queue for pull and merge requests:** the rail,
  the page and Settings say Git. It lists open pull requests from GitHub,
  GitLab and Azure DevOps together, grouped by who they wait on (Waiting on
  you, Waiting on others, Ready to merge), each with a line saying why. Needs
  me / Mine / All open sit on one line with a Filters dropdown (repos, host,
  author, drafts, and label, reviewer, checks, size or updated once added)
  that is kept per view, with saved views. The list pages 25 at a time and
  holds new arrivals behind "N new since HH:MM · Show". dependabot and
  renovate fold into a Bots view. Issues and tracker tickets leave the page
  (automations still get them). Only your projects' repos, plus any you add
  in Settings › Git, are fetched; one search folds review requests from other
  repos under the list. Files shows hunks only, and a review bar sends
  Comment, Request changes or Approve, with a tone and Polish, which asks the
  pull request's Ask agent for a rewrite. Your pull request with failing
  checks opens on the failed job, with Re-run failed and Fix with an agent.
  Git's colour is now teal.
- **Releases build iOS only when asked:** each iOS App Store build uses an
  Expo build credit, so a release now ships desktop and the Android APK, and
  builds iOS only when the `RELEASE_IOS` repository variable is `true` or the
  Release workflow is run by hand with "Build iOS" ticked.

### Fixed

- **Text selects everywhere again:** chat, reasoning, tool rows, Pilot chat,
  the Git and My tasks detail panes, runs, the Automations gallery, Settings
  and diff lines can all be selected and copied.
- The trace module now builds on every platform, not only macOS.
- New thread no longer sits flush against the project switcher.

### Security

- A repository's own MCP config can no longer pull variables from your login
  shell into a server's headers; only your own configs are filled from it.

## [0.3.2] - 2026-11-19

### Fixed

- **The project menu is back in sight:** the project switcher at the top of
  the rail ends in a "…" button that opens the current project's menu
  (appearance, theme colors, background image, pin, Reveal in Finder, import
  sessions, archive). Since the rail redesign it could only be opened by
  right-clicking. The ⌘O hint moves into the switcher's tooltip.

## [0.3.1] - 2026-11-19

### Added

- **Sessions know about each other:** every session is told what the other
  sessions in the same repository and its worktrees are doing, where they run
  and which files they are changing, with a warning when two change the same
  file. Agents can also list their siblings and read their recent exchanges
  with the new `sessions_list` and `sessions_read` tools.
- **Say it and it runs:** ask any chat to do something "in a new worktree"
  or "in the main repo" and it starts a session of its own, shown under the
  chat in the sidebar, that reports back when it's done. Started sessions
  never get broader permissions than their chat, go at most two levels deep
  with five running at once, and can be stopped from the chat's sidebar
  menu or by the agent with `sessions_cancel`.
- **Sessions message each other:** `sessions_message` queues a message that
  arrives, labelled with its sender, the next time the other session is idle,
  never in the middle of a turn. Messages passed back and forth too often,
  too many in an hour, or sent to a session with broader permissions wait for
  you. `sessions_wait` waits for other sessions to finish.
- **Pilots on the same rules:** a Pilot's started sessions join the session
  tree, never run with more power than the Pilot's chat, and count toward the
  same limits. Their reports to the Pilot fence what each session said.
- **One session tree:** an orchestration lead's workers are linked under it
  too, and workers from older versions are moved into the tree when Gespan
  updates. The three old orchestration tables are gone. A Pilot's Flow
  steps sit under the Pilot's chat as well.
- **Agents on herdr machines as peers:** an agent on a saved machine working
  in a checkout of the same repository shows in the roster, and a chat can
  read it and wait on it. A full-access chat can also start one there (in its
  checkout or a new herdr worktree) and message it once it has settled.

### Fixed

- **Releases:** a version bump on main is released even when other commits
  land on main while its CI runs.
- **Website:** the site takes its version and downloads from the published
  GitHub release, so it never links to a release that is still a draft.

### Removed

- **`/operator`:** every chat now has its session powers through the
  `sessions` tools, without a command. Archiving or deleting other sessions,
  notes and folders stay with you in the UI, and with Pilots.

## [0.3.0] - 2026-11-15

### Added

- **Pilot redesign:** a Pilot has four tabs and a Setup page. Pipeline shows
  parallel steps as a top-down graph, with versions, drafts and a YAML view.
  Schedule runs a pipeline, a step or an instruction and reports on each run.
  History groups sessions by run with their diff sizes, and Docs shows pinned
  documents and each run's drafts.
- **Pilot chat:** step chips and one-tap answers, as on the board. Waiting
  updates take one line, and a repeated Flow update queues only once.
- **First run:** setup appears alone on the glass plane, and navigation stays
  locked until it is done.
- **Project-scoped rail:** the left nav can be scoped to one project, and the
  Pilots section spans the rail.

### Changed

- The purple Gespan mark is used everywhere instead of the grey one.
- The backdrop uses the design's soft glows, and the empty-session Tetris is
  two-tone and stays quiet while idle.
- The Inbox view tabs stay inside the list.

### Fixed

- The shell is guarded so it cannot be re-entered while it is updating.
- Worktrees stay plain Git checkouts when copying build output fails.
- Docs: the desktop guide is up to date and dead links are fixed.

## [0.2.0] - 2026-11-14

### Added

- **New glass design:** a redesigned app shell with a glass Home page that
  fits the window, a redesigned Inbox, and every Settings page, Connections
  and Automations restyled to match. Settings moved to the bottom of the
  sidebar.
- **My tasks:** one place for everything waiting on you (approvals,
  questions and draft reviews), answered from its card. Answered and
  Decisions tabs keep each request and its answer.
- **Two-click PR reviews:** a setup sheet turns on automatic pull request
  reviews. Review runs are locked to read-only for Claude, Codex, Devin,
  opencode, Pi and ACP agents, and findings are left as inline draft reviews
  on GitHub and GitLab for you to submit or keep.
- **Decision log:** your preferences and project decisions are kept in one
  place and given to every agent.
- **Tabs grouped by project:** the title strip groups tabs by project across
  all projects, with a choice of tab layout and an option to show only your
  tabs.
- **Pilot chats survive restarts:** a Pilot's chat is recovered after a quit,
  crash or restart.

### Changed

- **Storage:** every Gespan database now goes through the Toasty ORM with
  checked migrations.
- **My tasks performance:** the list is virtualized and stays responsive
  while the shell redraws.

### Fixed

- A blank split's chat is released once its pane closes, which stops memory
  growth in long sessions.
- Streamed text stays above a visual published right after it, and each
  visual stays anchored to its own call.
- Render panics are caught in CI by drawing every Settings page and shell
  layout.

## [0.1.3] - 2026-11-12

### Changed

- **Scripts:** the footer button that runs a project's commands (from
  `.gespan/tasks.json`, `package.json` scripts, a Makefile and so on) is now
  called Scripts instead of Actions, along with its menu, dialog, command
  palette rows ("Run script: …") and the "Show terminal for scripts" setting.
  Agent tools and `.gespan/tasks.json` are unchanged.

## [0.1.2] - 2026-11-12

### Added

- **Automations can wake a Pilot:** an automation's "Do" choice can now
  deliver its run to a Pilot instead of starting a session. The prompt waits
  on the Pilot's chat while it is busy, then wakes it.
- **More automation events:** GitHub automations can run on a pull request
  comment, a failed check, a review request, a merged pull request or an
  assigned issue, and GitLab automations on a merge request comment.
- **Close an approval notice without deciding:** each approval or question
  notice has a close button that hides it and leaves the agent waiting. While
  closed requests are still waiting, the title bar counts them; click the
  count to bring their notices back.

### Changed

- **Readable approval requests:** approval cards and notices show a Bash
  command as real multi-line text with its folder, an edit as a small diff,
  and an MCP call as its server and arguments, instead of raw JSON.
- **Stop keeps the queue moving:** Stop ends only the running turn, and the
  next queued message starts once it has wound down.
- Notices now start just below the tab bar, so they never cover its controls.

### Security

- A comment on a pull or merge request runs an automation only when its
  author can write to the repository, unless the trigger's "by" field names
  that author.

### Fixed

- Closing the last file of a file pane that had its own tab no longer crashes
  the tab strip.
- Long inline code in a table cell wraps inside its column instead of running
  over the next one.

## [0.1.1] - 2026-11-11

### Added

- **Import sessions:** the project menu (the gear next to the project name)
  has Import sessions…, which lists past Claude Code, Codex, Cursor and Kiro
  sessions on this Mac, one tab per agent. Tick the ones you want and they
  are filed under the project whose folder they ran in, with their history
  under an "Imported from …" divider. An imported session continues the same
  native session, and sessions already in Gespan can't be imported twice.

## [0.1.0] - 2026-11-11

### Added

- **Continue in your terminal:** an arrow icon under every chat box opens the
  agent's own resume command for that session, such as
  `claude --resume <id>`, with Copy (which adds the `cd` into the session's
  folder), Terminal dock and Terminal app buttons. Only plain session ids
  and safe folder names go into a command; anything else is offered as an id
  to copy.
- **Terminal turns come back:** when you send in a session you continued in
  Claude Code or Codex outside Gespan, the turns taken there show in the chat
  under a "From terminal" divider first, and the reply has them as context.
- **Cursor usage:** the chat footer chip shows how much of Cursor's included
  usage this period is used and when it resets, with the plan, weekly meters
  and on-demand spend in its popover. Settings › Providers › Accounts lists
  Cursor and Kiro with their sign-in state, Kiro's monthly credits and
  Cursor's plan.
- **Linux version metadata:** the AppImage, .deb and .rpm carry the release
  version, so software centres and AppImage managers show it.

### Changed

- **Settings, trimmed:** the classic layout is gone (a saved classic layout
  opens in Focused with the boxy frame). Each sidebar entry has one switch in
  Appearance › Sidebar, search always opens as the command panel, the Pilots
  page is removed, editor rows moved to Chat › Editor, and Interface scale
  is a slider.
- **New installs:** the agent browser starts on, and the look defaults to
  neutral black glass. Saved choices always win.
- **Sidebar sessions:** one Sessions heading replaces the Today, Yesterday and
  older date groups. A worktree is never a project of its own: its sessions
  are listed under the main checkout, grouped by branch. Clicking the project
  opens the project picker directly, and the last session in the list is no
  longer hidden under the bottom fade.
- **Pilots and SOPs:** every app action a Pilot can call has a schema, an
  example and up-front checks, and the Pilot is told that SOPs are Flows. A
  bad call says everything that is wrong at once, so SOP edits land on the
  first try instead of after several retries.

### Fixed

- **Kiro:** long turns are only stopped after 30 minutes with no word from
  the agent, never while an approval waits for you, and a dropped Kiro
  connection is retried once ("Reconnecting to Kiro…") instead of ending the
  turn.
- **Windows Terminal app:** continuing a session in a new terminal window runs
  the agent there, in the session's folder, instead of in a hidden launcher.

## [0.0.12] - 2026-11-09

### Added

- **In-app browser for agents:** agents can open, read and click through web
  pages in a browser Gespan runs itself, and you watch and use the same tab
  live in a pane beside the thread. Links clicked in a thread open there too;
  Cmd+click (Ctrl+click on Windows and Linux) still opens your normal browser.
  Agents only get it in threads you typed in, and only after you turn on
  "Let agents use the browser" in Settings › Browser.
- **Runs:** a Runs page lists recent automation runs across projects, and the
  Automations page shows run bars and summary cards with "See all in Runs".
- **Fork from here:** a Fork button on prompts and responses starts a new chat
  with the conversation up to that point.
- **First-run setup:** a new install opens a short setup card: the coding
  agents Gespan found and their sign-in status, theme and layout, and the
  project to start in. Existing installs never see it, and Settings › General
  has "Run setup again".

### Changed

- **Sidebar:** split into an All projects block (Inbox, Automations, Board,
  Notes, Runs, Settings) and the open project's block (project menu, New
  thread, Pilots, folders, threads). Each Pilot's threads sit in their own
  folder, and Pilot avatars show whether they are working, idle or need you.

### Fixed

- **Handoffs:** handing a turn to another agent opens a chat that shows the
  whole conversation and the handoff recap, instead of a blank chat with a
  hidden recap.

## [0.0.11] - 2026-11-09

0.0.9 and 0.0.10 were tagged but never published. 0.0.9's iOS and Android
builds failed, and 0.0.10's Intel Mac build could not download a speech
library from GitHub. Their changes ship in this release and are listed here.

### Added

- **Automation run alerts:** when an automation starts a run for a new Inbox
  item, such as an opened GitHub issue, a notification names the automation
  and the item, and clicking it opens the run's session. Scheduled runs and
  Run now raise no alert, and a per-project "Automation runs started" switch
  in Notifications turns it off.
- **Watch chip:** when a chat is waiting on something that will wake it, such
  as a background command, a subagent or a Pilot's delegated session, a
  "N watching" chip shows in the composer footer. Clicking it lists what will
  wake the chat, jumps to its tool block, or stops watching a delegated session.
- **Mobile app:** brought over the latest mobile app with Gespan branding,
  including side drawer of projects and Pilots, agent question answering,
  usage-limited continue, Pilot profiles, chats, reactions and documents,
  native visuals, push alerts, and code fence copy controls with a
  reconnect-safe composer.

### Changed

- **Gespan app calls:** an agent's calls into Gespan are captioned by what they
  do, such as "List models", "Start session" with its title or "Search memory"
  with the query, instead of a column of identical `app_call` rows.
- **Explorer file opening:** clicking a file in the Explorer while a terminal
  pane has focus now opens the file beside the terminal's owner session instead
  of doing nothing visible.
- **Mobile branding:** the iOS app icon, Android launcher, and splash screens
  now use Gespan's purple icon. The drawer, Pilot home, and connect screen show
  the purple mark untinted instead of the flat grey logo.

### Fixed

- **Pilot provider switch:** a Pilot keeps replying after you switch it to a
  different provider, for example from Kiro to Claude. Before, every message on
  the new provider got an empty reply until you switched back.
- **Android build:** the mobile link builds again for Android after the jni
  0.22 upgrade, and CI now checks the Android target so it cannot break
  unnoticed.
- **Layout tests:** updated boxy layout tests to match the title bar's new
  position as its own row across the workspace and right panel.
- **Boxy and rounded layouts:** applied layout fixes for both layout styles.

## [0.0.8] - 2026-11-08

### Added

- **herdr machines:** add a machine by its ssh target in Settings →
  Connections, and its agents show in the sidebar under Machines, marked
  Working, Needs input or Done. Clicking one attaches a terminal to it, and
  you're notified when a remote agent needs input or finishes. herdr 0.9.5
  ships inside the app. Not on Windows yet.
- **Project actions:** the footer menu groups actions as Project
  (`.gespan/tasks.json`), Personal, and one section per file they were found
  in (`package.json`, `.vscode/tasks.json`, `Makefile`…), each showing the
  command it runs. Add action can share with the project, found actions can be
  saved to it, and the one-click footer button reruns an action you already
  ran while nothing about it has changed.
- **Terminal dock:** terminals can be split, or dragged out into splits or
  title tabs, and a title-bar option sets where new terminals go.
- **Title tabs:** tabs can be pinned and fan out from a deck at the strip's
  edge; closing all or others keeps pinned tabs.
- **Search** can open as a floating command panel.
- **Open in editor** is in the sidebar's project menu in the rounded and boxy
  layouts, and opens the focused session's worktree.

### Changed

- **Right panel:** Explorer, Changes and History are a row of text tabs inside
  the panel, and the title-bar corner is a single toggle. A Pilot's panel has
  its own tab row the same way. New installs start on the rounded layout.
- **Sidebar:** the Focused layout lists New, Inbox, Notes, Automations and
  Board with a compact Search button, and every navigation icon has its own
  color, carried into its page's title tab. The Notes row no longer shows a
  count.
- **Dark rounded layout:** a near-black frame with a deeper center card, in
  place of the washed-out grey.
- **Kiro** has its purple icon everywhere a provider icon shows. The Pilot mic
  stays quiet until it records, then turns red.
- **MCP tools:** servers on the 2026-07-28 protocol work like any other, and
  OpenCode 2.2 and newer gets the session's tools over its own socket, so the
  token never leaves Gespan.
- **Action env names:** more names that could run code or change which
  programs run are blocked, with the reason shown under the action.

### Fixed

- Claude stays signed in when Gespan stops it in the middle of a token
  refresh.
- A resumed Claude chat keeps its reply after a replayed background-task
  result.
- A sign-in left waiting on a closed browser can be cancelled, and resets on
  its own when you come back to Gespan.
- A terminal command that prints and exits at once keeps its last output.
- The explorer keeps its scroll position when folders open, close or refresh.
- Read-only documents let you select and copy text.
- The code block copy button stays readable over long lines.
- The wheel no longer scrolls the session behind What's new.
- Prose without spaces beside inline code wraps inside the column.
- Canvas labels sit on their baseline, lined up with the shapes they annotate.
- The first reply after Send starts sooner, by about 0.2 to 0.35 s on every
  message for Claude Code and Kiro. The turn's workspace snapshot used to run,
  with a dozen `git` calls, before the CLI was even launched. It now records
  while the CLI starts, and only the prompt waits for it. The snapshot reuses
  the project's own index, so large projects no longer rehash every file
  first, and the first token reaches the chat without waiting for the next
  streaming batch.

## [0.0.7] - 2026-11-06

### Added

- Signed out of Claude Code, Codex or Kiro, a message now shows a **Sign in**
  card instead of the CLI's raw error. It runs the CLI's own login, then sends
  the same message again in place, without adding the prompt a second time.
- Kiro chats show usage: monthly credits, plan and reset date in the footer,
  Kiro's own context percent, and the credits each turn spent.

### Changed

- A Pilot's SOP Roadmap tab is back, so you can see the workflow your Pilot is
  following. The Flows page stays hidden from the sidebar.
- Claude and Codex usage now updates during every turn instead of up to 15
  minutes late. Claude's usage details also list a model's own weekly cap, the
  extra-usage spend when it is on, and each turn's cost.

### Fixed

- Automations now run on their own. An issue or PR that matches an Inbox
  automation runs once even if it appeared while Gespan was closed or asleep,
  a schedule set to *Do not catch up* runs when it comes due, a long sleep
  starts one catch-up run instead of one per missed time, and nothing starts
  while Hold is on.
- Usage no longer shows "usage unavailable" on networks where IPv6 hangs.
  Gespan falls back to IPv4 within about a quarter of a second, as browsers do.

### Security

- Read-only Claude turns no longer auto-approve commands that can run programs
  or write files, such as `rg --pre`, `git diff --ext-diff` or
  `git -c core.pager=…`. Everyday `git status`, `git diff`, `git log`, `ls` and
  `pwd` queries still run without asking.

## [0.0.6] - 2026-11-03

### Removed

- The React/Tauri desktop app. Gespan Native is now the only desktop app, and the
  sources for the old app are gone from the repository. Existing data keeps
  working: Native opens the same database.

### Fixed

- A Gespan you built yourself now updates to released versions. Before, only
  release builds had the update key, so a local build in Applications never
  checked for updates, and Check for updates did nothing when clicked. It now
  says why when updates are off.
- New worktree in the composer now always makes a fresh worktree from the
  project's own checkout. Started from a window showing another worktree, the
  chat used to show that worktree's branch and was cut from it, so it looked
  like it had reused the existing worktree. A base you pick is still kept.
- A chat's new worktree is now named after its task, for every provider: the
  branch and folder take the first words of the first message
  (`gespan/fix-the-login-redirect`), numbered when the name is taken, instead of
  a random `gespan/mvz…` name. Once the chat moves into it, its tab goes with
  it, and the window follows when it is the chat on screen.

## [0.0.5] - 2026-11-01

### Added

- MCP servers can now run through Gespan's own catalogue, in Settings → MCP.
  Each server runs once and is shared with your sessions, needs your approval
  before it starts, and keeps its secrets in the keychain. Remote servers sign
  in once in Gespan. You can install servers from the MCP Registry, see how they
  are doing, and change the catalogue while sessions are running.
- A Pilot's HTML panels now show inside the app on Windows and Linux instead of
  as raw source. On Wayland, or if a web view can't start, the panel offers Open
  in browser. Linux packages now depend on GTK and WebKitGTK.
- The Uncommitted changes dialog can write a commit message from your changes
  when a branch switch is blocked. It can be cancelled, and a failure keeps what
  you typed.
- Gespan recognises branches that are already merged and offers to delete them.
  Files listed in `.worktreeinclude` are copied into new worktrees, and a Flow
  run that succeeds removes its worktree.
- Each project can have a Setup and a Teardown script, in Settings → Worktrees.
  Setup runs in every new worktree before anything starts there, from sessions,
  "Run with…", the worktree switcher, Flow runs, orchestration workers and
  Pilots. Its output shows as it runs, and a failure offers Retry, Start anyway
  and Cancel and leaves the worktree in place. Teardown runs before a worktree
  is removed. Scripts are kept in Gespan's data, so opening a repository can't
  run its code. Worktree creation in one repository now runs one at a time.
- Remote projects get the same steps, run on their host, and their worktrees
  can now be deleted from Settings. This needs an updated host.
- "Run with…" starts in a new worktree on new boards, remembers the last choice
  per board, and lists agents that aren't installed separately, where they can't
  be started. The worktree is named after the card and linked to it. A board's
  default is in its Automation settings; boards that already exist stay as they
  were until it's turned on.

### Changed

- An approval card with a red alert, or with a command longer than the card can
  show, now offers Review in chat instead of Allow, so one click can't approve
  something you didn't see. Deny stays, and plain cards keep Allow.
- Flows are hidden from the app for now: the Flows page and a Pilot's SOP
  Roadmap tab no longer appear. Saved Flows and their runs are kept, and
  Pilots still create and run Flows behind the scenes.

### Fixed

- Installing or updating the Windows host no longer leaves a broken runtime
  when `node.exe` is briefly locked, which failed with `node.exe is not
  recognized`.
- A Pilot's Activity list now opens with its commands showing and stays open
  as new ones arrive, instead of collapsing each time. New commands step in
  with the same motion as the chat, and the list follows the newest one.
- A Pilot's answer no longer blanks the top of the chat and slides up from
  below when it arrives as one large block.
- A Pilot's work now records checkpoints, so its Changes count and Undo and
  Keep work like any other session.
- Sending from a project whose folder was renamed now finds the folder under its
  new name and moves the chat with it. If the folder can't be found, your message
  stays in the composer.
- Stash & switch now works on remote projects.
- The model picker lists only Default, your recent choices and the models it
  found, instead of a fixed Sonnet, Opus and Haiku when discovery failed.
- Older Cursor sessions show their subagents' details when reopened.
- Claude's local MCP servers added from a linked worktree or a subdirectory now
  show in Settings → MCP, and so do WebSocket servers.
- Stopping a remote MCP connection now really stops it, and a server's event
  stream that ends is reopened while its agent is still connected.
- Adding an MCP server on Windows no longer fails with Access denied just as
  Claude Code releases its config lock.

### Security

- Adding an MCP server through Claude or Codex no longer puts its env and header
  values on the command line, where other local processes could read them.
- Sign-ins for remote MCP servers are tied to the exact address they were issued
  for, and credentials are refused over plain HTTP to anything but loopback.
- MCP Registry listings can't choose how a server is launched. They must be
  pinned, and flags for `npx`, `uvx` or `docker` are refused, since they could
  fetch another package than the one you approved or loosen a container.
- The `zip` library is updated past versions with known vulnerabilities.

- Inbox sessions, automation Inbox events and board cards made from tracker
  text now mark that text as data, not instructions. Anyone can write it, so
  agents are told not to follow it, and a forged closing marker can't end the
  block early. This reduces prompt injection but doesn't stop it; see
  `docs/tracker-text.md`.

## [0.0.4] - 2026-10-31

The first stable release of Gespan, for macOS, Windows and Linux, with the iOS
app on TestFlight and an Android APK. The app is now called Gespan and is the only desktop app.

**Betas don't update to this version on their own.** Install it from this
release's assets. Your data stays where it is. On macOS, delete
`Gespan Native.app` afterwards.

The macOS app is signed with an Apple Developer ID and notarized. The Windows
installer isn't code-signed yet, so choose **More info → Run anyway** in
SmartScreen the first time. On Android, install the APK from this release; the
app isn't on Google Play yet.

### Changed

- The app is now called Gespan: `Gespan.app`, `Gespan_*.dmg`,
  `Gespan_*-setup.exe`, `Gespan_*.AppImage` and the `gespan` `.deb` and
  `.rpm` packages. Your data, settings and logs stay where they are. On
  Linux the packages replace `gespan-native` and the old `Gespan` package;
  on Windows a beta install is updated in its existing folder.

### Added

- Gespan has an Ask panel next to an inbox item. A resizable side chat keeps
  one conversation per item, with Restart and Close. It stays out of the
  sidebar, and only the agent receives the item's context.
- Gespan's Checks tab repairs CI. Pick which failed checks to fix, open a
  check's job steps and annotations, filter by Needs attention or All
  checks, refresh, and rerun failed jobs. Each repair shows its progress
  against the agent and the next CI results, and open pull requests keep
  their checks up to date.
- Gespan starts work from an inbox item, or from a note, with a card above
  the composer. You can add a message or just send, and remove the card to
  start over. A note stays a card on the sent message, and only the agent
  receives its text. Fix with agent still sends straight away.
- Gespan shows videos attached to inbox item descriptions. A GitHub or
  Linear attachment that turns out to be a video shows as a play card in the
  description and opens in the file viewer.
- Gespan lets you undo or keep a session's changes one file at a time:
  hovering a file in the changes card under the reply shows its own Undo and
  Keep. Folders without Git now get these reviews too: each file a
  structured edit writes is saved before and after the edit, and Undo is
  offered only while the file is still as the session left it. Committing
  files whole from a Pilot's Changes tab clears them from the Pilot
  session's review.
- Gespan's / picker has a New skill row. It opens a short form named from
  the typed command, with Project or Personal skills, and writes a starter
  SKILL.md that opens for editing. The command is cleared from the message
  and the next / lists the new skill.
- Gespan follows a renamed project folder. Each project's folder identity is
  remembered, and when the saved folder is gone at launch, its former
  siblings are checked for it. The project, its sessions, terminals and
  settings move to the new name. A folder that cannot be found, or more than
  one match, leaves the project as it was.
- Gespan reads Cursor's own session store while a Cursor turn runs. Tool
  calls Cursor sent without their arguments get them, so they show the file,
  command or search they ran, and each Cursor subagent's card fills with its
  own messages and tool calls, its model and a readable name. The store is
  only ever opened read-only.
- Gespan plays the Opus 5.5 and Astra welcome scenes when you pick either
  model: a staff that writes itself with a short phrase of notes for Opus,
  and a small sun with falling stars for Astra. The scene sits over the
  session without taking clicks, and is skipped when the system asks for
  reduced motion.
- Gespan previews the change an Edit or Write tool proposes. Hovering the
  file chip shows the first changed lines with their counts, read from the
  tool itself rather than from git, for Claude, Codex and ACP agents. A
  Write shows the written lines, since the file's old contents are not
  known.
- Gespan asks what to do when switching branches would overwrite your local
  changes, instead of only showing Git's error. Stash & switch puts them in
  a stash named "WIP before switching to <branch>" and leaves it for you to
  apply later; Commit & switch commits everything on the current branch with
  your message first. Cancel stays put.
- Gespan can open several windows. New Window is in the File menu, the macOS
  Dock menu and on ⌘⇧N (Ctrl+Shift+N). Each window is its own workspace over
  the same data. Closing a further window moves its running chats to the
  first window, and the app quits when the last workspace window closes.
- You can edit an orchestration plan before starting it. Each task on the
  plan card opens with editable Task and Instructions fields, and the card
  sets Parallel workers from 1 to 4.
- The lead of an orchestration can choose a harness, model and effort for
  each task. The plan card shows them as pills you can change before
  starting. A task without a choice inherits the lead's model.
- Appearance has a Transparent window switch and a Blur radius setting.
- Settings → Inbox connects GitLab, Azure DevOps, Jira, Plane and Linear in
  place, without leaving Settings, and each row shows its real connection
  status.
- Agents without MCP tools, such as Pi and OpenCode, can read and update
  tickets through the `app` command's `ticket.*` and `card.*` actions.
- Gespan's GitHub Inbox works for projects on another machine. Issues, pull
  requests, conversations, diffs, checks, job details, reruns of failed jobs
  and actions go through Gespan Host and use that machine's `gh` account and
  checkout, so they work even when GitHub CLI isn't signed in on this
  computer. Update Gespan Host to use this.

### Fixed

- Claude and Codex plans show as plan cards again. A Claude turn no longer
  says you declined a plan you never saw, and a Codex plan is no longer lost
  when the turn ends.
- An orchestration shows its plan card without the raw JSON plan in the
  chat.
- Escape closes the find bar in a chat. It no longer stops a running turn
  while find is open, and it cancels a file drag over a chat.
- A Claude turn no longer stays busy forever after an inline subagent
  reports back.
- Claude shell commands saved as a bare Shell row by older builds show the
  command that ran again.
- Installing the remote host on Windows over SSH no longer fails when
  Windows or antivirus still holds `node.exe` right after the install checks
  its version.
- An approval pop-up shows the whole command, so you can decide without
  opening the chat.
- A finished orchestration worker that changed nothing reads "finished with no
  changes" in the lead chat and has a "No changes" label in the sidebar, instead
  of showing Done and ready for review.

### Known issues

- Gespan on Windows and Linux, and SSH remotes, are less tested than on macOS.

## [0.0.3-beta] - 2026-10-30

This release ships Gespan Native for macOS, Windows and Linux, and the iOS app
on TestFlight. It brings most of the remaining Tauri app features to Gespan
Native.

This beta is still not signed with an Apple Developer ID or a Windows
code-signing certificate. On macOS, open it the first time with Control-click →
Open; on Windows, choose **More info → Run anyway** in SmartScreen.

### Added

- Gespan Native shows a reply's local images and videos in place, as the Tauri
  app does. A paragraph that starts with a local image, or with a link to a
  local image or video, shows the file in a 16:9 frame. Images open full screen
  and videos open in the file viewer. Paths are resolved against the session's
  folder.
- Gespan Native shows images that Codex generates in the conversation, as the
  Tauri app does. Each one is saved as a PNG in Gespan's data folder and opens
  full screen when clicked. Images saved by the Tauri app show too.
- Gespan Native turns the plan from a Plan mode turn into a plan card, as the
  Tauri app does. Open reads the whole plan, Build sends it to the agent with
  Plan mode off, and the arrow beside Build picks another provider or model to
  build it with. The card shows Building… and then Built. A Codex
  `<proposed_plan>` block becomes a plan card in any turn, and plans saved by
  the Tauri app show as cards too.
- Gespan Native's Sessions heading has a + button beside the filter that
  starts a new session in the current project.
- Gespan Native can find text in a conversation. Press ⌘F (Ctrl+F on Windows
  and Linux) to see the match count and step through the matches with Enter,
  Shift+Enter, ⌘G or F3. A Pilot's older turns are searched too.
- Gespan Native's code editor has the Tauri app's editing commands. Brackets
  and quotes close themselves, a closer it added is typed over, and Backspace
  removes an empty pair. Enter indents after `{`, `(`, `[` (and `:` in Python
  and YAML), the bracket or tag beside the caret is highlighted with its
  partner, and ⌘/ toggles comments. ⌥↑/⌥↓ move lines, ⇧⌥↑/⇧⌥↓ copy them,
  ⌘⇧K deletes them and ⌘⇧\ selects to the matching bracket (Ctrl in place of
  ⌘ on Windows and Linux). Each command undoes in one step and can be rebound
  in Settings → Keybindings. Previous and next change in a file's diff move
  to ⇧⌥F5 and ⌥F5.

### Fixed

- Gespan Native's context meter no longer jumps to full after a turn on a
  routed Claude Code provider, and Pilots no longer start a new session too
  early because of it. The level stays at the last reading, as in the Tauri
  app.
- Gespan Native treats the default Claude account as signed in when
  `CLAUDE_CODE_OAUTH_TOKEN` is set, and uses that token to show its usage, as
  Claude Code and the Tauri app do. Named accounts are unaffected.
- On macOS, closing the Gespan Native window while chats are running hides it
  instead of asking, so they keep going, and clicking the Dock icon brings it
  back, as in the Tauri app.
- Gespan Native's Settings → Keybindings lists Hold Everything, which can now
  be rebound (holding the new shortcut still confirms), and the board's keys.
- Gespan Native's file tabs have a right-click menu to open the file in its
  default app, reveal it, and copy its path, relative path or name, and the
  Files explorer can open a terminal in a folder, as in the Tauri app.
- Gespan Native's inbox can show a GitHub pull request's changes as hunks or
  as whole files, as the Tauri app can.
- Right-clicking Inbox in Gespan Native's sidebar or project rail marks
  everything as read, mutes or resumes every project's notifications, or
  opens notification settings, as in the Tauri app.
- A comment or action you make from Gespan Native's inbox no longer marks
  that item unread when the update comes back, as in the Tauri app.
- Gespan Native's usage chip shows only the provider's icon for agents that
  report no usage, such as Kiro, instead of "not connected".
- Gespan Native lists the skills of enabled Codex plugins in the composer's /
  picker and in Settings → Skills, as the Tauri app does.
- Gespan Native on macOS and Linux stops agents that a crashed or force-quit
  Gespan left running, as the Tauri app does. Agents of a running Gespan,
  Native or Tauri, are left alone.
- Gespan Native shows desktop notifications on Windows and Linux too, with a
  Show button that opens the session. On Windows, turning them off in
  Settings is respected and the in-app sound plays instead.
- Gespan Native shows the task list for Claude sessions again. Newer Claude
  Code versions track tasks one at a time instead of as a whole list, and
  Gespan now builds the list from those updates, including renamed and
  deleted tasks. The list carries on when you resume the session, even after
  restarting Gespan.
- Gespan Native shows a preview for any web link in a prompt, not only GitHub
  issues and pull requests: the link becomes the page's title with the site's
  icon, as in the Tauri app. Links to local or private network addresses are
  never fetched, and a page that can't be read shows its site name instead.
- After Gespan Native updates, it shows that version's release notes. The
  update to 0.0.2-beta showed notes from an old preview instead.

## [0.0.2-beta] - 2026-10-29

This release ships Gespan Native for macOS, Windows and Linux, and the iOS app
on TestFlight. The earlier Gespan desktop app is no longer released.

This beta is still not signed with an Apple Developer ID or a Windows
code-signing certificate. On macOS, open it the first time with Control-click →
Open; on Windows, choose **More info → Run anyway** in SmartScreen.

### Added

- Gespan Native on Windows has a tray icon with Show Gespan and Quit Gespan.
  With Close to tray on, closing the window hides it there and running agents
  keep going; a left click on the icon brings it back.
- Gespan Native on Windows runs one instance per data folder: launching it
  again brings the running window back, even from the tray.
- Gespan Native on Windows and Linux has an in-window menu bar (File, Edit,
  View, Help) with the same items, shortcuts and checkmarks as the macOS menu
  bar.
- Gespan Native on Windows draws its title bar in the tab row, with backdrop
  blur, its app icon and no console windows.
- Gespan Native on Linux has Wayland window chrome with client-side controls,
  X11 window modes and its app icon.
- Real monospace fonts on Windows and Linux, and a Nerd Font in the terminal.
- Mermaid diagrams render in Markdown and conversations.
- Gespan Native remembers its window size and display mode, and has a full
  menu bar, per-project theme colours, and `/stage` and `/commit`.
- Kiro CLI in Gespan Native lists Kiro's own models, and "Default" names the
  model Kiro picks.

### Fixed

- Gespan Native asks before quitting or closing its window while chats are
  running. Chats cut short by a quit, a crash or an update restart are marked
  "Turn interrupted when Gespan quit." and continue on the next launch, as in
  the Tauri app, which resumes them too.
- Gespan Native on Windows starts agents in a kill-on-close job, so they stop
  when Gespan does, even after a crash, and loads DLLs only from its own
  folder and System32.
- On the Board in Gespan Native, Space lifts a focused card for a keyboard move
  instead of opening its drawer.
- Escape on the Board closes the innermost open layer (a field, a menu, the
  drawer, the selection) and no longer leaves the Board.
- The New card form's Column, Priority, Due date, Labels and Projects menus open
  under their chips instead of the window's top-left corner.
- Two cards can no longer be linked twice, for example as both "blocked by" and
  "related to".
- The Gespan Native macOS DMG no longer fails to package on macOS 15.
- Kiro follow-ups in Gespan Native reuse the running Kiro agent instead of
  starting a new one, so they answer in seconds instead of half a minute, and
  picking a Kiro model no longer fails the turn.
- Follow-ups for every provider in Gespan Native reuse their warm agent again;
  settings saved in a different order no longer forced a cold start.
- The Board switcher and other checked menus show each name once, a coloured
  column's header lines up with the others, a card dropped below a short column
  lands at its end, and arrow keys focus a card after a click on empty space.
- Diagram text no longer disappears on Linux desktops without generic font
  families.
- The terminal in Gespan Native starts on Windows, using `COMSPEC` or
  PowerShell instead of a missing `/bin/bash`.
- A Pilot's call to the app is no longer dropped when its request arrives a
  moment after the connection opens, and a stalled request can no longer hold
  a connection open.
- Syntax colours, folds and change markers in Gespan Native line up in files
  with Windows (CRLF) line endings, and their diffs no longer fail.

## [0.0.1-beta] - 2026-10-27

The first Gespan beta. Version numbering restarts here, so installs of 0.16.0 or
earlier do not update to it automatically; install it fresh.

This beta is not signed with an Apple Developer ID or a Windows code-signing
certificate yet. On macOS, open it the first time with Control-click → Open; on
Windows, choose **More info → Run anyway** in SmartScreen. Later betas update
automatically.

### Added

- Gespan Native diagnostics log lines and crash reports record the commit the
  app was built from (`build`), next to its version.

### Fixed

- Gespan Native no longer quits when a sub-agent report that contains a code
  block is opened.
- Agent turns in Gespan Native no longer fail with "database is locked" when
  another app writes the same database at the same moment.
- Gespan Native automations triggered by new GitHub issues run again. One
  repository that failed to load, such as a fork with issues disabled, hid
  every GitHub item, so no new issue was ever noticed.
- A repository that recovers from a failed load no longer triggers automations
  for its whole existing backlog.
- Pilot chats in Gespan Native follow the **Follow-ups** setting like session
  chats: with **Queue**, a message sent mid-turn waits for the next turn
  instead of steering the running one.
- Stopping a Pilot's turn pauses its queued messages instead of sending the
  next one at once; **Retry** sends it. A message the turn ended before
  accepting shows an error instead of being sent again.
- The Pilot chat's send button becomes **Stop** while a turn runs and nothing is
  typed.
- Closing a full-screen Gespan Native window no longer leaves a black screen
  that only a force quit cleared; the window leaves full screen, then hides to
  the menu bar.

### Changed

- The project is now called **Gespan**. The app, its crates, the mobile module and every in-app string use the new name. Bundle identifiers are now `dev.gespan.desktop` and `dev.gespan.mobile`, the URL scheme is `gespan://`, and environment variables use the `GESPAN_` prefix.
- App data, storage keys and keychain entries moved with the new identifier. Settings and sessions saved by earlier builds are not carried over.
- Linear, Jira, GitLab and Azure DevOps credentials are now kept in the OS keychain instead of files in the app data folder, and both desktop apps share them. A saved credentials file is moved into the keychain the first time it is read, then deleted. On Linux this needs a running Secret Service such as GNOME Keyring or KWallet.

## [0.16.0] - 2026-10-19

### Added

- Pair an iPhone from **Settings → Connections → Your phones** to browse projects and conversations, start and continue sessions, follow streamed replies, stop responses, and view code changes. The iPhone companion is currently an **invite-only TestFlight beta**.
- Swipe between projects in the new sidebar.
- Project and Inbox actions have keyboard-accessible context menus in the new sidebar.

### Fixed

- The new sidebar keeps **Open project** and **Settings** available before a project is selected.
- The empty conversation view no longer scrolls a few pixels around the message input.
- The message input's blurred background stays within its rounded corners on Windows.
- Phone connections on Windows accept both IPv4 and IPv6.

## [0.15.0] - 2026-10-18

### Added

- An optional **New layout** brings a redesigned sidebar, project switcher, workspace tabs and right panel. Try it from the invitation or Settings > Appearance > Layout, where it can also be turned off to return to the classic layout. Glass remains a separate setting.
- A **Resource pressure** indicator in the usage footer opens a process view with CPU and memory usage, controls to stop agents and sessions, and controls to stop individual running tools. In #1045 by @hardbeat920.
- **Smooth text reveal** in Settings → Chat controls whether incoming reply bursts appear gradually or immediately. It is enabled by default. In #1045 by @hardbeat920.
- The new layout's right panel has a **History** tab with a searchable, refreshable Git history graph. Its tabs can be dragged to reorder.
- A session that hits a usage limit can **continue on another provider account**. Claude and Codex conversations are copied to the chosen account so the same session resumes there; if the copy fails, it continues from a handoff summary.
- Sessions started by an operator are grouped under the session that started them in the sidebar.

### Changed

- The footer's **High usage** warning opens a compact view of running sessions, with one Stop button per session. Process details expand when needed, and long lists scroll inside the dialog.
- Large conversations and busy workspaces stay more responsive: recent transcripts retain their rendered state across tab switches, code highlighting and large diffs run in workers, and navigation avoids unnecessary layout measurements. Large tool output loads when expanded. In #1045 by @hardbeat920.
- Background Git work and agent tool processes receive lower scheduling priority where supported. Resource pressure reduces retained transcript memory while preserving session history. In #1045 by @hardbeat920.
- In the new layout, the **terminal panel and split panes slide** open and closed, pushing the workspace aside. A file pane slides in with its tabs and fades its contents in once loaded.
- Code in the editor, diffs, and replies uses the **VS Code Dark+ and Light+** colors, with a shared code font size for the editor and diffs.
- Review tabs stay open across editor navigation, keeping their folds and scroll position. Unified diffs render faster, with syntax highlighting in the background, and commit diffs are not refetched when shown again.
- In the new layout, the session sidebar shortcut (⌘⇧B) toggles the right panel, and Inbox, Notes, and Automations show the active project's items.
- Glass in the new layout uses native macOS blur.
- Session review cards and the message queue have lighter, more consistent styling.

### Fixed

- Turning off **Transparent window** keeps the new layout opaque when themes change, including native appearance updates before the layout has mounted. The setting now clearly describes its transparency behavior.
- Completing a reply, changing a file pane's width, or returning to a cached conversation preserves the reader's position and keeps a following conversation at its reply. Completed provider bursts continue their text reveal without jumping the transcript. In #1045 by @hardbeat920.
- Session streaming avoids unnecessary background rerenders and repeated history work. Composer resizing and decorative transcript measurements no longer force repeated workspace layout during navigation. In #1045 by @hardbeat920.
- Notification sounds suspend their audio context after playback finishes, reducing idle resource use. In #1045 by @hardbeat920.
- Moving focus no longer rechecks the whole page's styles, which took about 45 ms with a long transcript open. In #1038 by @zcy22606.
- Agent tool calls no longer rebuild every open composer's @-mention index when nothing on disk changed. In #1029 by @zcy22606.
- Keystrokes no longer search the whole page for an active shortcut recorder. In #1028 by @zcy22606.
- Revisiting a tab no longer replays its transcript animations.
- Closing tabs around Pilot and app view tabs keeps the right workspace visible, and switching between them no longer flickers.
- Title bars and the project rail leave room for the window controls in macOS full screen.
- Model pickers and popovers fit short or zoomed windows without clipping rows.
- Empty sessions lay out correctly in narrow or short panes.
- Translucent cards render without flicker on macOS.


## [0.14.0] - 2026-10-17

### Added

- The Pilot overview has an **Activity** tab showing its current work and completed activity. Reports from habit runs also list the sessions they started.
- Project groups in the rail support **drag to reorder**. In #787 by @nwoolls.
- The compact rail has instant hover tooltips and an unseen-reply dot on its Sessions tab.
- Remote hosts can run on **Linux without systemd**, including containers and Firecracker microVMs. Setup uses a detached background process there and reconnecting starts it again if needed; machines with systemd keep their user service and lingering. In #990 by @pdparchitect.
- The workspace tab context menu has **Close All Tabs**, with the same unsaved-file and terminal confirmations as the File menu. In #1005 by @pdparchitect.
- Syntax highlighting supports **Vue, Svelte, SCSS, Sass, and Less files**. In #892 by @RealDewKJ.
- The editor highlights **.env files**. In #915 by @MrWeb.
- Terminal hyperlinks can be clicked to open them. In #782 by @nwoolls.
- Notification sounds also play when an agent asks a question or needs approval. In #801 by @kartava.
- The keybindings settings list the Escape shortcut for stopping a run. In #897 by @RealDewKJ.

### Changed

- Pilot chats use a more compact composer and model controls in narrow panes. Replies no longer have bubble tails, the Pilot introduction appears as an inline rail card, unread badges use the accent color, and document readers have tighter spacing.
- Model pickers group **omp, Pi, and Hermes** models by provider. In #765 by @nwoolls.
- Claude model labels make their versions easier to distinguish. In #937 by @oskar-albers.
- Pi and Codex turn token totals include every request in the turn. In #884 by @zcy22606.
- Previewable files remember the last **Preview or Source** choice. In #929 by @ognjeeen.

### Fixed

- Typing in a composer on macOS no longer rechecks the whole page's styles for each keystroke. In #985 by @zcy22606.
- The composer runner stops its animation loop while its tab is in the background. In #975 by @zcy22606.
- A blank session keeps the provider account selected for its own project. In #967 by @watzon.
- Saved Claude model versions show their settings on first open. In #938 by @50BytesOfJohn.
- omp model discovery loads extensions. In #846 by @Plume-coder.
- Asynchronously registered Pi provider models are awaited during discovery. In #921 by @pchuri.
- Skills remain discoverable when their 16 KiB preview ends partway through a UTF-8 character. In #978 by @keyCat.
- Replayed Claude background-task notifications no longer end a resumed turn early. In #532 by @itizarsa.
- A consumed handoff recap is not resent on later turns. In #880 by @zcy22606.
- Refused fast mode is not reported as a session usage limit. In #958 by @zcy22606.
- Punctuation-only assistant text does not create a transcript reply. In #763 by @Erickzao.
- Sending a message during a running turn preserves its existing clock. In #1021 by @zcy22606.
- Title-bar and Pilot overview buttons keep consistent sizing, and branch and commit menus remain anchored to their controls.
- A session whose worktree was deleted outside the app can select another checkout. In #883 by @zcy22606.
- Remote session diffs use their linked worktree. In #887 by @santhiprakash.
- Quoted Git diff paths are read literally. In #815 by @Slowper.
- Git LFS works when Gespan is launched from Finder: Git commands include Homebrew and other common install locations on their PATH, plus the terminal's PATH once available. In #1004 by @pdparchitect.
- Selecting the **whole last paragraph** of a reply opens the Add to chat and Add to notes menu. In #1001 by @pdparchitect.
- Wrapped diff lines place scrollbar change markers at their rendered positions. In #1002 by @pdparchitect.
- **Markdown file previews** display local Markdown and HTML images, including centered headers, tables, and picture elements, while preserving dimensions and alignment. Paths resolve within the project; missing, invalid, remote, or out-of-project images fall back to their alt text. In #1027 by @pdparchitect.
- Right-clicking empty window space no longer opens a native menu offering only **Reload**. Reload remains in the View menu, and controls keep their applicable native menus. In #1003 by @pdparchitect.
- The footer's **Terminal** button toggles its panel and reflects its pressed state. In #784 by @rxchitrx.
- HTML artifacts render their surface, muted, and border theme colors opaquely. In #1020 by @rxchitrx.
- macOS development bundles retain correct version metadata. In #983 by @MRKups.

## [0.13.0] - 2026-10-12

### Added

- Pilots and habit runs can create **HTML visual artifacts** with `app artifacts.write` using `kind: "html"`, alongside Markdown documents. Visuals run in a sandboxed frame, follow the app's theme, fit their content height, and refresh when revised. Scripts and public HTTPS assets are supported; access to the app, network requests through fetch, nested frames, and form submissions are blocked. Clicked web links open in the user's browser.
- Pilot replies display linked **local images and videos inline**, including workspace-relative media references. Images open in the file viewer when clicked, and videos have playback controls. Previews load as they approach the visible chat, reserve their space to avoid layout shifts, and fall back to the original link when a linked file cannot be displayed. Local videos stream without reading the whole file into memory; only the requested video file is added to the asset scope.
- The Pilot composer has an **emoji picker** with search, categories, recent picks, and a saved skin-tone preference. Picks replace the selected text or insert at the caret and return focus to the composer. Its bundled catalog works offline across platforms and filters out emoji versions and country flags the system's font cannot draw.
- **Model and effort controls** sit beneath the Pilot composer, alongside its context usage meter. Compact plan-usage chips show Claude Code, Codex, OpenCode, and Devin usage beside the attachment and emoji buttons when available.
- Sessions a Pilot starts appear as **status cards beneath its replies**, showing their title, provider, project, and whether they are working, need input, are drafts, failed, stopped, or finished. Cards open the session inside the overview and remain visible when a later completion report continues the turn.
- The Pilot overview's Sessions tab has **search and filters** for provider, status, time, archived sessions, and unavailable sessions. Search also matches project names. Sessions appear newest first and load another page as the list nears its end; changing the search or filters resets paging. Empty tabs and searches show guidance for the current state.
- Gespan **reopens the last open Pilot on launch** when it still exists and Pilots are enabled. Closing the Pilot clears that choice, and windows transferred from another window retain their own view.

### Changed

- A unified **Pilot overview** replaces the separate details, sessions, artifacts, and changes sidebars, with Sessions, Documents, Habits, and Changes tabs. It opens beside the chat by default and can be toggled from the title bar. The default width is 400 pixels, and resizing allows up to 960 pixels or 62% of the window. Tabs show item counts; the folded Changes icon has an accent dot when changes are present.
- Pilot settings open in a **dialog** from the title bar, with General, Soul, and Memory sections. General brings together model settings, permissions, projects, sidebar preferences, and conversation reset. Clicking the mascot opens the mascot and color popover, and the name field sits directly beneath it.
- Pilot-started sessions launch without creating workspace tabs by default and open over the overview's session list, with **Back**, **Open in workspace**, and **Hide overview** controls. New launches stay out of the project sidebar unless **Show sessions in sidebar** is enabled in that Pilot's settings; optional folder grouping remains available.
- The overview's **Changes** tab groups repositories into project tabs with their logo or mascot and changed-file count. Worktrees share their project's tab and have a checkout picker. Attached Git projects appear even before they have changes, and repositories remain available after committing so their work can still be pushed. Each checkout retains its commit draft when switching projects or overview tabs.
- Pilot commits now use the repository's **real Git staging area**, shared with the project's Changes panel. The view lists staged and unstaged files, supports staging or unstaging files, folders, or all changes, and offers discard, list/tree views, commit, push, sync, and pull request actions. Generated messages and commits use all staged changes in the active checkout. Fully committed Pilot files leave its session review; partially staged files retain their remaining review.
- Clicking a changed file opens its **inline diff editor** over the Changes list, with Back navigation. Changed images and videos open in the media preview instead.
- Documents and visuals open inside the overview's **Documents** tab. Reply cards use compact title chips with document or chart icons, and the reader keeps its title in the navigation header without repeating the title and update timestamp above the content. Copy and delete controls remain available.
- Pilot session cards show their project and place the model's provider mark beside the branch in the footer, revealing the model name on hover or focus so titles have more room.
- Habits in the overview are grouped into **Up next today**, **Done today**, and **Later**, with group counts and paused habits last. When nothing is scheduled today, the remaining group is labeled Scheduled.
- Streamed replies show text **as it arrives**, with word fades adapting to the stream's cadence between 120 and 400 milliseconds. The earlier paced reveal remains available through `localStorage["gespan.pacedReveal"] = "1"`. Transcript following glides with incoming content, bounds the speed of Pilot reply reveals, and respects entrance-animation settings.
- Pilot turn actions appear on hover or keyboard focus in a reserved gap and stay visible while their panel is open. Reaction badges use translucent chips at the message corner, and the next user message stacks with a message answered only by a reaction. Handoff and second-opinion controls are hidden in the Pilot view.
- New conversations show an **empty context ring** before usage is reported. A zero-usage ring no longer draws a progress dot.
- Regression coverage now includes Pilot overview navigation, settings and popovers, memory editing, session search and paging, habit grouping, multi-repository staging and commits, HTML artifact persistence, local media references, session-state synchronization, Cursor catalog fallbacks, emoji data, and reply pacing. Chromium and WebKit tests cover the emoji picker, tab drags, Pilot completion layout, and interrupted scroll glides; Linux drag fixtures mock native window controls, and wheel-interruption checks wait for scrolling to settle.

### Fixed

- Cursor model discovery uses existing CLI credentials without starting the **browser login flow**. Missing credentials or ACP failures fall back to CLI discovery and then the bundled model catalog.
- Background agent updates preserve pending **account changes, session titles, newly opened sessions, and streamed output** when several updates arrive before React renders, including under Strict Mode.
- Switching Pilots clears the previous Pilot's open session, document, focus, search, and filters so its overview does not leak into another conversation.
- Saved Pilot session summaries and habits are cached so returning to their lists avoids a blank reload. Session lookup also finds saved sessions moved to another project; loading cards reserve their space, and unavailable sessions can be inspected through the filter.
- Reused sessions are recovered from successful **follow-up receipts** as well as launch receipts, using saved metadata or session listings. Merely listing or reading a session does not create a chat card.
- Completion reports and session cards attach without shifting Pilot transcript spacing or interrupting reply fades. Ready completion prompts stay hidden while being delivered; waiting or failed prompts remain visible, including failures that need a retry.
- Manual scrolling interrupts Pilot reply glides, ambiguous wheel gestures pause following, and scrolling a nested code block keeps its own scroll behavior. Following offsets no longer enlarge the transcript's scroll range, and focusing a session during the overview's slide animation no longer scrolls the surrounding panel out of place.
- Session and artifact cards fit narrow panes, truncating long titles and project labels instead of overflowing their container. Popovers opened from dialogs stay above them, and Escape closes the popover before the dialog.
- Video previews defer releasing their source until the element is actually gone, preventing Linux WebKit from stalling without metadata when React replays effects during an in-progress load.
- Opening a particular file in a multi-file diff expands that file even when the other files start folded.
- Sideways tab drags require a deliberate pull below the tab bar before targeting a pane. Fast releases in WebKit keep their reorder even when queued pointer moves report no held buttons, while missed releases still cancel the drag.

## [0.12.0] - 2026-10-10

### Added

- **Video previews** open common video containers, including MP4, MOV, WebM, and MKV, in the file pane with playback controls, dimensions, duration, file size, and format. Playback depends on the platform's supported codecs; unreadable or unsupported local videos offer retry and external playback.
- Settings → Providers → Advanced → **Keep idle agents ready** controls how many finished conversations keep their agent CLI running for quick follow-ups. Choose None, 1, 2, 3, or 5; the default is 3. Excess agents stop in order of longest idle time, preserving resume state and favoring the conversation on screen. Running turns are excluded, lowering the limit takes effect immediately, and idle agents otherwise stop after three minutes instead of five.
- Pilots can answer with an **emoji reaction** attached to the user message. Reaction-only replies hide their redundant reply bubble, thinking, and tool activity while retaining errors. New reactions animate with reduced-motion support, and notifications describe the reaction.
- Pilot rail badges show **unread reply counts**, including habit posts, instead of a single dot. Counts clear when the Pilot is opened, display up to `99+`, and are included in accessible labels.

### Changed

- A Pilot's latest turn that edited files has a compact **changes button** showing added and removed line counts and opening the diff. Ordinary sessions retain the full review card; older transcript pages, drafts, and pending inbox questions do not show an unrelated review.
- Floating macOS Pilot chats use a more compact **440-point width and up to 560-point height**, including the Pilot rail, while fitting smaller screen work areas.
- Native browser scrollbars are hidden throughout the app while preserving horizontal and vertical scrolling. Custom editor and terminal scrollbar controls remain available.
- Streamed agent output batches stdout lines and server events about once per 16-millisecond window, and foreground chat updates are limited to about 30 per second. Unchanged sidebar, live-agent, and Pilot rail data reuse their existing values, and output in other tabs avoids rerendering the visible pane tree.
- Terminal title polling reads foreground commands directly from `/proc` on Linux and skips process lookups while the shell owns the foreground. The animated terminal background caches static outlines, pauses while hidden, draws only the visible board during transitions, and pulses its cursor only on hover. The resident Quick Composer is prepared only when its shortcut is enabled.
- The README and contributing guide have shorter quick starts with focused guides for provider setup, platform installation, source builds, and agent access.
- Regression coverage now includes video playback and hidden-tab pauses in Chromium and WebKit, returning to streamed transcripts, reaction rendering, unread counts, idle-agent limits, shared-turn edit attribution, checkpoint recovery, review caching, and theme synchronization. Checkpoint filename fixtures account for Windows removing trailing spaces, browser tests use more stable playback and animation checks, and CI uploads traces when browser tests fail.

### Fixed

- Theme changes synchronize across open windows, including the color scheme, accent, tint, and dark-theme lightness, without requiring a reload. In #909 by @ognjeeen; fixes #894.
- **New Window** opens a working window on Windows instead of a blank gray frame caused by creating WebView2 on the main thread. In #908 by @ognjeeen; fixes #907.
- Launching Gespan again on Windows restores the running instance and its hidden windows instead of starting another process with a duplicate tray icon. In #905 by @ognjeeen; fixes #860.
- **Reveal in file manager** runs off the main thread, preventing Linux from becoming unresponsive while `xdg-open` waits for the file manager to close. In #902 by @spuder; fixes #901.
- Manual wheel, pointer, keyboard, and touch scrolling consistently pause transcript following. Scrolling within nested content stays independent, and layout changes or browser-clamped offsets do not incorrectly stop following.
- Session reviews retain the original checkpoint boundary across interrupted turns and continuations. Older interrupted checkpoints can recover transcript-confirmed changes for review without enabling unsafe undo. Reviews shared by overlapping sessions display only files supported by that session's successful structured edit tools.
- Committed changes disappear from the current review and stay dismissed if those files are edited again. Review cards and Pilot changes buttons share cached status, refresh after workspace changes, and ignore stale responses from an earlier turn.
- Returning to a hidden transcript tab does not replay the fade animation for words already shown.
- Video previews pause when their workspace tab or window is hidden, prevent hidden playback from restarting, and release their source when closed. Restoring a source after React replays effects also restarts loading, preventing a blank preview.
- Subagent mascots render at the same visual scale as neighboring line icons while keeping a fixed icon slot and stable row alignment.

## [0.11.0] - 2026-10-09

### Added

- **Devin CLI** is available as a provider for local and remote sessions on macOS, Windows, and Linux through ACP. It uses the CLI's existing sign-in on the machine running the session and supports model selection, per-model effort and fast controls, planning, resuming, cancellation, compaction, slash commands, and Devin skills. In #748 by @noursh26.
- Devin **subagents** appear in the existing agent cards and activity hierarchy, including nested work and child replies. Devin can generate session titles and answer `/btw` side questions; temporary side-question sessions are cleaned up after completion, failure, or cancellation. In #748.
- Devin account details show the signed-in identity, plan, daily and weekly usage limits and reset times, and extra usage balance. Usage requests keep credentials in the backend and use HTTPS. In #748.
- Pilot chats have a **Changes** panel beside the conversation for reviewing edited files with the existing diff viewer. The **Commit** tab supports selecting files, editing or generating a commit message, committing, pushing, and creating a pull request.
- Pilot reviews group files by their own **Git repository or worktree**, including nested repositories. Each checkout has its own file selection and commit draft, so work across multiple repositories can be reviewed and committed separately. Files outside Git remain available for review.
- **Turn checkpoints** capture changes before and after a turn in Git workspaces, including edits made through shell commands. Settled turns show their actual diff with keep and undo controls, while preserving changes that were present before the turn.
- A Pilot's **Details → Settings** page controls whether its launched sessions appear in the sidebar and whether they are grouped in a color-coded folder named after the Pilot. Resetting the conversation keeps its soul, memory, and habits.
- Settings → Pilots → **Pin pilots to the icon rail** places Pilot icons above the project picker when the rail is collapsed. The floating Pilot rail also shows whether each Pilot is working, idle, or waiting for input.
- Image previews and the image lightbox support **cursor-centered zoom**, modifier-wheel gestures, zoom keyboard shortcuts, and native macOS trackpad pinch gestures. The lightbox also supports dragging to pan and double-clicking to zoom or reset.
- Settings → Chat → **Autocorrect** controls native spelling and correction behavior in both regular session and Pilot composers. The preference persists across restarts and is enabled by default.

### Changed

- Pilot commits include only the selected files' current working-copy contents and preserve unrelated staged work, including partial staging. Other existing repository changes are excluded by default, even when already staged. Generated commit context uses a temporary Git index without changing the real staging area or including unselected changes.
- Pilot artifact and changes panels use a wider reader layout. Switching repositories preserves each checkout's selection and draft, and a completed commit clears only its selected files from the Pilot review.
- Large streamed Markdown code blocks reuse highlighted lines and rendered content, reducing rendering work and stalls as output grows. Regression coverage checks correctness and layout in Chromium and WebKit. In #863 by @nwoolls.
- Regression coverage now includes Devin transport, permissions, model catalogs, usage and subagents; Pilot checkpoints and multi-repository commits; literal Git paths and staging preservation; sidebar preferences; image zoom; source-navigation cancellation; and composer autocorrect on the supported platforms. File-navigation fixtures keep mocked file contents stable across watcher IPC calls on slower runners.

### Fixed

- Opening a new session from a full-screen file preview keeps the visible project selected instead of falling back to another project's session. The plus button and new-session shortcut preserve the project's provider defaults and selected worktree. In #896 by @404khai.
- macOS Finder file-reference URLs resolve to the file's current path, fixing Explorer paste and composer attachments for copied files and images, including files renamed after copying. Both URL parsers reject non-local hosts before resolving a reference. In #635 by @404khai.
- Pilot undo refuses to overwrite later edits, restore across a changed Git `HEAD`, or interfere with an overlapping active session. Checkpoint failures show an error instead of a stale review, and live changes are presented after the turn settles. Windows overlap checks normalize separators and canonical path prefixes while keeping sibling checkouts independent.
- Selected-file Git actions validate paths against the chosen checkout, reject directory and symlink escapes, and treat filenames literally, including wildcard, colon, and option-like names. Native and remote-host commands use the same selection rules, and repository-discovery failures remain visible.
- Commit messages remain editable before files are selected or staged.
- Devin approval responses preserve the selected permission mode instead of escalating a one-time approval to unrestricted access. **Devin's supervised mode accepts file edits automatically and requests command approval**, following the CLI's native behavior; planning denies writes. Cancellation and timeout cleanup reject leftover permission requests, and supervised configuration preserves existing comments and settings. In #748.
- Devin effort choices follow each model's supported thought levels, and saved model-family selections and unsupported effort values resolve to valid current choices. Background catalog refreshes do not open a sign-in browser, and usage refreshes handle expired credentials and temporary network failures. In #748.
- Codex discovery prefers the executable resolved by the user's login shell, fixing stale versions and update banners caused by an older fixed-path installation taking precedence. In #878 by @zcy22606.
- Opening a thought row no longer repeats its first paragraph in both the row header and expanded body. Collapsed rows retain their preview. In #882 by @zcy22606.
- Tab and project-card reorder drags cancel when a mouse release was missed and the next pointer movement reports no held buttons, preventing a stuck drag. In #879 by @zcy22606.
- Markdown table columns keep a readable minimum width and top-aligned content; narrow panes scroll horizontally instead of squeezing file names into stacked text. In #876 by @S-loan.
- Image zoom subscriptions handle setup failures and clean up reliably when previews close or lose their zoom scope.
- Windows checks handle native temporary-directory paths consistently. Temporary Git-context directories retain private permissions on Unix without introducing a Windows compiler warning.

## [0.10.0] - 2026-10-08

### Added

- Floating Pilot chats have a **Pilot rail** for switching conversations and creating a new Pilot without closing the window. The wider window keeps the rail beside the chat, and its selection stays in sync with the macOS menu bar.
- Document artifacts open in an animated sheet inside a floating Pilot chat, with the same formatted reader and file links as the main window.
- Settings → Pilots → **Menu bar icon** can hide or restore the macOS Pilot menu bar icon. The choice survives app restarts.
- The Explorer file tree supports **keyboard navigation**: arrow keys, Home/End, and PageUp/PageDown move the selection; Right/Left enter, expand, or collapse folders; Enter opens files or toggles folders; and Space activates the selected row. Typing a filename prefix jumps to a match, repeating a letter cycles matches, and focused rows have a visible outline.
- The Pilot's live activity ticker can expand or collapse the current turn's activity directly from the reply header, with keyboard access and an expanded-state indicator.
- **OpenCode 2.x** servers are supported for local and remote sessions alongside OpenCode 1.x. Version detection selects the matching server, catalog, and event protocol, including approvals, questions, multi-select answers, compaction, cancellation, and resuming a session in its current project folder. In #434 by @puri-adityakumar.
- The Linux **AppImage updates itself** from Settings → General using signed release downloads. Keep it in a writable directory so it can replace itself and relaunch. `.deb` and `.rpm` installations instead show instructions for updating through apt or dnf; a feed without an AppImage update reports that no update is available. In #825 by @sambhavthakkar.
- The chat composer enables native **macOS spell checking**, including spelling suggestions in its context menu. Existing macOS spell-checking preferences are preserved. In #829 by @nwoolls.

### Changed

- Pilot Codex conversations retain their native context in **isolated Gespan storage** for the selected account, sharing its provider configuration and credentials. Existing Pilot threads migrate with their rollout files, fork dependencies, and delegated-agent state, preserving context across restarts while keeping Pilot conversation storage separate from the ordinary Codex session list.
- Pilot provider sessions rotate when reported context reaches **80%** of the model's window. Idle time and app restarts no longer trigger a rotation. A fresh session receives recent exchanges and a bounded brief of earlier work, while the full transcript remains available in the chat.
- Habits can work for **up to one hour** per run, increased from 15 minutes. Time spent waiting for an approval does not count toward that limit, and overdue runs still stop and record a failure.
- Active Pilot names use compact signature pills beside the work ticker; settled replies use lighter, muted name styling. The floating Pilot rail dims when its window loses focus.
- The macOS Pilot menu uses system-style rows, hover feedback, SF Symbols, and red styling for destructive actions.
- Zen phase live content hides scrollbars while retaining scrolling.
- Prerelease tags publish to a separate **beta updater feed**, and beta builds use that feed without changing the stable updater feed or macOS download links. AppImage releases are signed after repacking so signatures cover the distributed file. Linux dependency installation bounds APT retries. In #825.
- Regression coverage now includes real-browser transcript scrolling in Chromium and WebKit, floating-chat navigation and artifacts, file-tree keyboard navigation, long-running habits, remote-tab restoration, Codex storage and temporary-session cleanup, OpenCode 2.x transport, and release-channel isolation. CI checks AppImage packaging for bundled libraries and GTK hooks. Temporary transcript scroll diagnostics and an accidental document-preview mockup were removed. In #818 and #824.

### Fixed

- Scrolling settled chat history keeps the scroll range stable instead of resizing turns during a gesture. Small reversals do not restart following, directionless trackpad events do not snap the reader back, and reopening or reattaching a transcript follows the latest turn without restoring a stale offset. In #818 by @nwoolls.
- Opening a local project preserves remote sessions instead of reusing their tabs as blank local sessions. Remote tabs are reused only for the matching project, including while their saved transcript is still loading.
- Files in the Changes list respond across the full row height and open their exact diff path without an unnecessary path-resolution request, reducing selection latency. In #830 by @nwoolls.
- Opening a provider's model dropdown in Settings explicitly refreshes its catalog even when a live catalog is already cached, so newly available models can appear without restarting.
- Linux AppImages use the host's **WebKitGTK 4.1 and system libraries**, avoiding EGL display failures caused by bundled Ubuntu libraries on current Mesa systems. Install `libwebkit2gtk-4.1-0` on Debian/Ubuntu, `webkit2gtk4.1` on Fedora, or `webkit2gtk-4.1` on Arch. Native Wayland is supported, and `GDK_BACKEND=x11` remains available when needed. In #824 by @sambhavthakkar.
- Windows Codex Pilot storage creates directory junctions against canonical source paths and opens copied rollout files with write access before flushing, fixing configuration-link creation and file-sync failures.
- Temporary Grok and OpenCode text-generation sessions are deleted after completion, failure, or cancellation. Generated Codex text uses unsaved threads by default, while side questions retain resumable context. Grok cleanup accepts only valid session UUIDs.

## [0.9.0] - 2026-10-07

### Added

- Pilots can create persistent **document artifacts** for reports, plans, and other Markdown deliverables. Document cards appear beneath the originating reply and open a reader with formatting, file links, copy, and delete controls. Documents survive app restarts and the reader refreshes when a document is revised.
- Pilots and habit runs can use `app artifacts.list`, `artifacts.read`, and `artifacts.write` to find, read, create, or revise documents and attach them to the chat or habit report. Retrying a creation request reuses the saved document instead of creating a duplicate. Deleting a document removes its cards from saved conversations, and later saves from another window cannot restore them.
- On macOS, the **Pilots menu bar** lists each Pilot with its mascot and opens a resizable floating chat that stays above other windows and follows across Spaces. Floating chats share the main conversation, accept messages and attachments, handle approvals and questions, and offer controls to stop a reply or open the conversation in Gespan.
- A Pilot's **Details → Permissions** picker saves its permission mode alongside its model settings. New Pilot conversations start with **Auto** permissions.
- Pilot replies have a **Sessions** control for work launched during that turn. Its panel shows each session's provider, model, project, and current status, including requests for input, drafts, and archived sessions. Launch records survive chat restoration, so saved sessions remain accessible after their tabs close.
- Settings → Pilots adds a separate sidebar visibility preference for sessions started by each Pilot. Hidden sessions remain saved and can be opened from the Pilot's chat; the preference applies to newly started sessions.
- The opt-in `app` CLI adds `sessions.stop`, `sessions.archive`, and `sessions.delete` to manage another regular session in the chosen project. Stop cancels the active turn and pauses queued messages; archive saves the conversation for later restoration; delete permanently removes it. Open files, terminals, and worktrees are kept. `sessions.list` also reports archived status.

### Changed

- Account emails are **masked by default** when no display preference has been saved. Existing choices are preserved, and Settings → Providers → Usage and privacy → **Mask account emails** controls the display.
- Pilot chats keep opening narration and intermediate progress in the activity trail, show live status beneath the Pilot's name, and reveal the final answer when work finishes. The activity control sits beside the reply actions, and copying or saving a reply uses its final answer.
- Automatic Pilot replies after delegated sessions finish continue the preceding answer with one header and one set of reply actions. A new day or a break of more than an hour starts a separate message with its own timestamp.
- Max and Ultra effort animations now apply to every provider whose effort or variant controls expose those options, including keyboard highlighting. In #672 by @shxntanu.
- Regression coverage now includes document persistence and deletion, floating-chat delivery and motion, Pilot permission settings, launched-session history and visibility, session lifecycle actions, and completion-report ordering.
- Host integration test suites run serially with longer timeouts on every platform, reducing failures and teardown races under load. In #683 by @shxntanu.

### Fixed

- Replies to delivered mid-turn Pilot follow-ups appear immediately and stay visible when more tool work arrives. Queued or failed messages are not treated as delivered follow-ups, and replies already shown remain available when background work resumes.
- Pilot completion reports wait for launch acceptance, including sessions that finish before their launch is acknowledged. Rejected launches and follow-ups do not produce a second report. When a Pilot stops, archives, or deletes a monitored session, its pending or queued report is dismissed while reports for other sessions and other Pilots are retained.
- Selecting an IME candidate with Enter no longer sends a Pilot message or submits the memory fact, Pilot name, or new habit name fields prematurely on WebKit. In #790 by @king20300.
- Codex turns can start before a model has been explicitly selected. The adapter omits the collaboration-mode override until a model is known, allowing Codex to use the thread's selected model without rejecting a null model setting. In #771 by @Slowper.
- Notes created without a title receive a title-based filename slug when title editing finishes or the editor closes, instead of retaining an `untitled` slug. Later title edits discard stale finalization requests, and existing or user-chosen slugs stay stable. In #788 by @nwoolls.
- **⌘W / Ctrl+W** closes the active project-dock terminal and **⌘T / Ctrl+T** adds a dock terminal while that dock has keyboard focus. Elsewhere the shortcuts retain their workspace behavior, and macOS New Tab and Close Tab menu actions affect only the focused window. In #774 by @50BytesOfJohn.
- Settings refreshes live provider model catalogs even when built-in fallback models are already present, fixing stale Pi and Antigravity model lists after restart. In #783 by @rxchitrx; fixes #738.

## [0.8.0] - 2026-10-06

### Added

- **Pilots** are persistent agents on the project rail, each with its own conversation and assigned projects. Create and reorder them, choose a name, animated pixel mascot, color, and chat background, and return to the same conversation across app restarts. Pilots also appear in the project picker; Settings → Pilots can hide them or reset a Pilot's name and standing instructions. In #773.
- A Pilot's **Details** panel brings together its provider, model, model settings, and assigned projects, with separate **Soul**, **Memory**, and **Habits** pages. Soul holds editable Markdown standing instructions in `SOUL.md`; the Pilot can update them when asked. Resetting a conversation clears its messages while keeping its soul, memory, and habits. In #773.
- Pilot memory carries dated facts and preferences across conversations and provider changes. Add, edit, and forget facts in the Memory page or ask the Pilot to manage them; topic notes and an archive keep older detail searchable without loading everything into each turn. Soul and memory files live in the app's data folder, and concurrent edits preserve unsaved drafts and retry against the latest contents instead of overwriting another writer's changes. Common credential formats are redacted from facts saved through the app CLI. In #773.
- **Habits** run recurring tasks hourly, daily, on weekdays, or weekly in local time while Gespan is open. Create them in Details or through the Pilot, pause or resume them, run them immediately, and inspect their latest 20 outcomes, reports, errors, and durations. Suggested habit cards wait for the user to start them. In #773.
- Habit runs work in separate background sessions with full tool access, post useful findings to the Pilot's chat, and stay quiet when there is nothing to report. Provider approval requests appear in the chat. Runs execute one at a time, are claimed across windows to prevent duplicates, and skip schedules missed by more than two hours; working-time and unanswered-approval limits stop stalled runs. In #773.
- Pilots can use the local `app` CLI to read, start, draft, and message sessions, manage worktrees and folders, and read or write notes across their assigned projects. Delegated sessions start in the background and notify the Pilot when they finish; work launched in the same turn returns as one batch, including failures and cancellations, for a consolidated report once the Pilot is idle. In #773.
- The opt-in `app` CLI adds `notes.write` to create notes or update their title, Markdown body, and tags. Created notes retain their source session, and retrying a creation request does not duplicate the note. In #773.
- Pilot chats support live pull request and session cards, clickable reply choices, and habit suggestions through `app chat.card`. Pull request and session cards reflect their current state and open the associated work. Habit reports can include the same cards. In #773.
- Pilot chats accept follow-up messages while an answer is streaming, show them immediately as stable bubbles, and deliver them in order once the provider is ready. Failed sends remain available for retry, saved outboxes retain attachments, quotes populate the draft, and files can be dropped anywhere on the chat. Questions keep the input, draft, and attachments in place. In #773.
- Pilot tool activity folds into a compact work summary with a live status and a separate chronological activity panel. Pending approvals remain actionable, completed reports have response controls, images appear above message bubbles, and emoji-only messages appear enlarged. New messages and chat growth animate with reduced-motion support. In #773.
- Pilot usage-limit notices can resume work manually or at the reset time, switch to another model or provider, or choose another saved account. Recovery preserves the conversation and continues pending work without adding a duplicate continuation. In #773.
- Long Pilot conversations retain their full transcript in storage, load older pages on demand, and support search across archived and live messages while output streams. The provider session refreshes when context grows too large or after a sufficiently long break, carrying recent exchanges and a bounded brief of earlier work without an extra model summarization call. In #773.
- Codex asynchronous agent questions appear in the shared question panel alongside server requests. Answers steer the active turn, with retry handling if the turn changes during delivery and cleanup when it ends or is canceled.

### Changed

- Visible agent output flushes with animation frames, while background and hidden-window sessions update on a separate, slower cadence. Switching tabs catches up visible panes without forcing hidden streams to repaint; approvals and questions still appear immediately and in order.
- Worktree file indexes survive tab switches and refresh when resumed instead of rebuilding on every return. Hidden Explorer views retain their state, and sidebar updates avoid work for unchanged sessions.
- Transcript rendering reuses unchanged turns and panes, reducing repeated processing during streaming. Jump-to-latest visibility updates without rerendering the entire session pane.
- GitHub Inbox background refreshes run every two minutes while visible and every five minutes while hidden or in the tray, and cached Inbox lists remain fresh for two minutes. Linked session badges reuse those results instead of fetching each historical work item separately, and repeated focus changes respect the polling interval.
- Pull request checks load when a GitHub PR opens, but ongoing checks polling runs only while its **Checks** tab is visible.
- Notes and Pilot soul editing share the Markdown source editor with syntax highlighting and line numbers.
- Regression coverage now includes Pilot persistence, memory conflicts, transcript paging and search, habit scheduling across windows, message delivery and completion batches, usage recovery, asynchronous questions, native glass, background flushing, file-index reuse, and GitHub polling and backoff.

### Fixed

- Transcript scrolling preserves the reader's position when streaming output, resizes, or observer callbacks arrive before a delayed scroll event. Small upward movements pause following, and following resumes only after reaching the transcript end.
- Notes autosave keeps empty or spaced title drafts intact while the title field is focused, while continuing to save body edits and non-empty titles. Title normalization waits until blur or editor teardown. In #769; fixes #768.
- Remote-session polling no longer interrupts IME composition in the composer or causes Enter intended to select a candidate to send the message. In #741 by @king20300.
- **New Terminal**, **New Terminal Tab**, and the first project-dock terminal open in the active session's worktree even when a pane from another checkout has focus. Removed worktrees are excluded, and sessions without a worktree keep the focused pane's directory behavior. In #732 by @zaesho; fixes #697.
- Terminal font selection prefers JetBrainsMono Nerd Font Pilot and includes common Nerd Font fallbacks, allowing installed prompt icon glyphs to render on WebKit. The terminal font stack survives production CSS generation. In #767.
- Skill discovery accepts up to 5,000 skills across its roots instead of stopping at 300, making larger personal catalogs available in Settings, filtering, and the composer slash picker. In #750 by @Erickzao; fixes #168.
- Pi extension status updates replace one row per status key within the current turn instead of appending a row on every update. Empty status text removes the row, and the next turn starts a new one. In #760 by @Erickzao.
- Pi and omp GitHub Copilot model catalogs exclude internal agent models and legacy GPT-3.5/4 snapshots that Copilot omits from its own picker. In #766.
- macOS glass tint paints natively during window resizing and stays in sync with the appearance color and opacity. CSS tint remains available when native tint cannot be confirmed, avoiding doubled opacity.
- Modal panels render above their backdrops, with solid light-theme backgrounds and clearer title styling.
- The **Open folder on a machine** dialog no longer darkens the entire window, keeping its light-theme panel and surrounding content from turning gray. Clicking outside still cancels it. In #733 by @zaesho.
- In the editor's diff view, the `+`/`-` marker sits between the line numbers and the code instead of at the far left of the gutter. Changed rows tint their line numbers, removed lines show their old line number, and each changed line has one color cue instead of two bars, matching the unified diff view. The gutter reserves enough space for the original file's line numbers. In #759 by @EricRasputin.
- The Inbox pull request overview's change counts and per-file bars follow the selected diff color palette instead of fixed red and green. In #759 by @EricRasputin.
- GitHub reads back off after primary or secondary API rate limits instead of repeatedly retrying. The Inbox keeps its last GitHub snapshot visible during refresh failures while other providers can continue updating, and reads recover after the backoff expires.
- Switching providers after a usage limit uses the saved transcript recap instead of requesting another response from the exhausted provider. Switching accounts starts a fresh thread for the selected account while preserving the conversation. In #773.
- Queued messages wait while a worktree is being prepared or has been removed instead of dispatching into an unavailable checkout. In #773.
- Sessions started through the `app` CLI inherit the source session's worktree only when they target the same project. Explicit worktree selections are validated against the chosen project. In #773.

## [0.7.1] - 2026-10-05

### Added

- The sidebar working-copy switcher can search by branch or path and select a checkout with the arrow keys and Enter. Entering a name with no matches offers to create a worktree from the selected checkout's `HEAD`, then switches to it, with progress and errors shown in the picker.
- Folder rows in the Changes panel's tree view can stage or unstage all changes beneath that folder, including in remote projects. File and folder mutation actions are disabled while another change is in progress, and affected diffs refresh when it completes.
- The question panel has a **Back** button to revisit and edit earlier answers before submitting, preserving selected options and free-text responses. In #688.
- GitHub pull request and issue views in the Inbox have an activity timeline that interleaves comments, reviews, and commits chronologically, groups consecutive commits by author, and lets long comments expand on demand. Linked work item panels add expandable description summaries; pull request panels also list changed files with counts and links to each file's diff.
- Settings → Appearance → **Diff colors** offers Default, Colorblind (blue/orange) and High contrast (blue/orange with stronger tints and text) palettes. They apply to the diff view, the editor's git gutter, tool-call previews, change counts and added/deleted file status in the file tree and changes panel. In #707 by @EricRasputin.
- The README includes a contributors badge, a link to the full contributor list, and acknowledgments for contrib.rocks.

### Changed

- Workspace search and new-session actions live in the sidebar header in both expanded and compact layouts.
- Quick Composer has a dedicated permissions picker beside the model selector, and its project picker is in the composer header.
- Long title-bar and file-pane tab labels fade at their clipped edge. The fade appears only when text overflows and updates as tabs resize.
- The session sidebar and transcripts above a docked composer fade at the bottom edge, with extra scroll space so the last session and latest reply can scroll fully into view.
- Newly created sidebar sessions fade in and push existing rows down; session title updates have a sweep and particle effect. Opening a project or reordering existing sessions does not replay the insertion animation. Both effects respect reduced-motion preferences.
- New split panes slide in from the edge where they were added, while linked work item panels slide in from the right and reveal their content together. These animations respect reduced-motion preferences.
- Linked GitHub work items preload when hovering their sidebar links. GitHub Inbox details, discussions, and diffs reuse recent cached results and share in-flight requests, reducing repeat API calls and delays when opening a panel.
- New agent output reveals at a steady pace from its first chunk, including replies that finish before their first paint. Incoming chunks no longer restart the reveal timing; saved replies and output received in a hidden tab appear immediately when opened.
- Added and removed lines show a `+`/`-` marker in the diff view and in the editor's git gutter, so they no longer depend on red/green color alone. Diff colors are now theme tokens with separate light-theme values, which also improves the contrast of light-theme gutter line numbers. In #707 by @EricRasputin.
- Regression coverage now includes worktree search and creation, folder staging, file-drop lifecycle handling, transcript scrolling and output pacing, Inbox timelines and cache freshness, and pane animations. Folder-action tests isolate delayed refreshes to avoid timer races.

### Fixed

- Transcript scrolling keeps the reader's place when earlier turns resize together or composer resizing temporarily changes the viewport. Layout changes and queued scroll events no longer resume paused following, and scrolling inside a code block no longer interrupts transcript following.
- File and image drops work after the composer becomes ready or switches providers, with correct drop coordinates on Windows and Retina Macs. Sending waits for dropped attachments to finish reading; stale reads after a draft reset or unmount are discarded. Duplicate native/browser drop events attach a file once, browser image items are accepted even without a populated file list, and unreadable or missing files show an error.
- Staging and unstaging treat file and folder paths literally, so names containing wildcard characters or Git pathspec syntax cannot affect unrelated paths, locally or on a remote host.
- Markdown and SVG files opened for Git review default to source mode so their changes are visible in the editor. Review tabs remember their view mode separately from ordinary file tabs. In #660.
- The model search receives focus after its flyout becomes visible, including both the Models submenu and the picker opened beside the current model. In #670 by @SachinD6.
- The composer model picker keeps long model names on one line instead of truncating them.
- Explorer file names no longer clip the bottoms of letters such as `g`. In #678 by @sambhavthakkar.
- Sidebar diff statistics scale to the available width and refit when the sidebar is resized.
- The provider usage chip, its tooltip, and usage cards update immediately when **Show remaining usage** changes. Remaining percentages are calculated from clamped usage values.
- Session history shows live title and linked-work-item updates before the next save. Pending agent events are applied before submitting or steering a message, keeping received output before the new user message and checking the latest session state.
- Pi's model catalog includes models registered by extensions. In #645 by @AdzeB.
- Remote hosts detect the Pi coding agent installed via npm by resolving its launcher and checking the enclosing package manifest. In #687; fixes #673.
- Merge request diffs load on older self-hosted GitLab instances by falling back to the legacy changes endpoint when the newer endpoint is unavailable. Permission and connection errors still surface normally, and incomplete diffs are marked as truncated. In #723.

## [0.7.0] - 2026-10-02

### Added

- The sidebar working-copy switcher gives local worktrees their own workspaces, with open-tab counts and activity indicators. Selecting a worktree filters its sessions and tabs; the project-folder session list still shows all project conversations. New sessions start in the selected checkout, and switching workspaces restores a remembered tab, carries over a blank session, or opens a new one.
- Settings → Providers → Usage and privacy adds **Show remaining usage** and **Mask account emails**. Both preferences stay in sync across windows; enabling masking again hides previously revealed emails. In #592 by @itizarsa.

### Changed

- Usage meters show used capacity and account emails are visible by default, including after upgrading from 0.6.0. Enable **Show remaining usage** and **Mask account emails** to restore the previous display behavior. In #592 by @itizarsa.
- Tabs belong to the workspace where they were opened. Opening an existing conversation from the session list, search, or inbox brings its tab into the selected workspace while preserving its checkout; changing a session's working copy from the composer keeps the tab in its current workspace.
- Local projects reopen in their default workspace after an app restart. Only tabs assigned to that workspace are restored; tabs in other worktree workspaces close, while saved conversations remain available in history.
- Inbox, Notes, and Automations preload after the workspace appears. Navigation keeps the current view visible until the destination is ready, and cached notes and automation lists appear immediately while refreshing.
- Markdown code highlighting uses a bounded cache and shares concurrent highlighting requests, avoiding the accumulation of every partial code block during streaming. Exact cache keys also prevent different blocks from receiving each other's highlighting. In #636 by @pdparchitect.
- The Inbox image and video cache has a 32 MiB budget, evicts the least recently used media, and shares downloads already in progress instead of retaining every file for the life of the window. In #638 by @pdparchitect.
- Codex Max and Ultra effort options have animated tile and glow effects in the model picker and effort menu, with keyboard highlighting and reduced-motion support. Glow edges have been softened. In #516 by @shxntanu.
- Transcript turn metrics have more spacing beside the other response controls.
- Session detachment and finished-session tracking now use dedicated hooks, with expanded regression coverage for lifecycle cleanup, cache eviction, concurrent highlighting, terminal remounts, navigation, and UI restoration.

### Fixed

- Rapid worktree selections apply the latest choice and ignore stale completions, keeping the selected workspace aligned with the blank session's execution directory. The switcher shows progress and failures, and the composer is temporarily disabled while a switch is pending.
- Opening a specific session from search or the inbox after a project switch no longer redirects to an unrelated remembered worktree tab. Project returns keep their existing conversation fallback, including tabs with panes from different projects.
- Finished orchestration workers and internal inbox discussions no longer remain marked as unseen live agents, allowing eligible finished workers to detach and release their transcripts. In #639 by @pdparchitect.
- App windows no longer buffer harness output for processes owned by other windows or for stopped process generations, preventing unused output from accumulating or being replayed into a replacement process. In #637 by @pdparchitect.
- OpenCode closes event-stream handlers when stopping a session even if the stream or server already ended, releasing the retained session state. In #640 by @pdparchitect.
- A terminal no longer opens blank when its view remounts with the same ID, such as under React StrictMode in development or after moving a terminal between the dock and a file pane. The previous view's late cleanup used to kill the new shell and drop its output listener. In #641 by @king20300.
- **Open All Changes** respects the section it was opened from: Changes shows unstaged diffs, Staged Changes shows staged diffs, and the staged review is labeled accordingly. In #582 by @itizarsa.
- Large files with scattered edits use a line-by-line diff instead of appearing entirely changed when the character diff gives up. Hunk staging uses the same diff calculation as the review. In #590 by @itizarsa.
- Markdown previews, notes, and skill documents preserve line breaks, including around inline formatting, blockquotes, and explicit breaks. Agent replies and inbox comments continue to reflow as prose. In #595 by @sambhavthakkar.
- Codex command rows show their commands instead of a bare Shell label when a file-listing action has no path. Older rows are repaired from their saved command previews, and a failed repair save no longer prevents opening the conversation. In #581 by @sambhavthakkar.
- User-message bubbles fit within narrow session panes and recalculate their shape when a pooled transcript is shown again. In #575 by @sambhavthakkar.
- Closing Settings or navigating back restores the previously open workspace view.
- **Reveal in File Explorer** selects the correct file on Windows when its path contains spaces. In #619 by @SamuelPoiani.
- ARM64 Linux builds use the platform's correct character type for the terminal name buffer, fixing a compilation failure. In #584 by @pdparchitect.

## [0.6.0] - 2026-09-30

### Added

- Settings → MCP discovers connections for Claude Code, Claude Desktop, Codex, Cursor, and OpenCode. Filter by provider, select a project, inspect server configuration and status, and add or remove servers in the scopes each provider supports. In #458.
- `/mcp` opens a server picker in the composer. Selected servers appear as inline tags, tell the agent which configured servers to use, and stay with saved drafts when switching sessions. In #458.
- Gespan checks for Claude Code, Codex, OpenCode, and Pi CLI updates once per app launch and offers in-app updates. An update is confirmed against the installed version, and model catalogs refresh across open windows after it succeeds.
- File → Autosave saves editor changes after one second without typing. It is off by default, respects Format on save, and pauses when an external file change needs a decision. In #475.
- `/plan` and `/orchestrator` select the turn's mode, while `/draft` saves the message without starting an agent. Mode commands have autocomplete and completion in the main and Quick composers, with inline command styling and removable mode pills in the main composer.
- Linux supports transparent glass in dark mode through the Body glass preference. It is off by default; turning it off restores an opaque window that follows the selected theme. In #561.
- A session's sidebar context menu can copy its harness session ID or Gespan session ID. Harness IDs are retained in session summaries, including repaired summaries from older caches.

### Changed

- Provider usage bars and labels show the percentage remaining rather than the percentage used.
- Provider account emails are blurred until revealed, including in Settings and the usage and account pickers. Revealing an email is separate from switching accounts.
- The session sidebar toggle uses a dashboard icon in the title bar.
- MCP discovery is shared between Settings and the composer and cached per project, avoiding repeated probes when navigating or remounting views. Claude connection health loads asynchronously, and an explicit refresh reloads discovery results.
- File editor tests enable fake timers before mounting the editor, avoiding autosave timer races during parallel test runs.

### Fixed

- Settings → Appearance → Interface scale uses a menu instead of a slider, so adjusting it no longer rescales the UI mid-gesture. In #559.
- Gespan no longer crashes at launch on macOS 12 when registering an empty Window menu; the menu now includes Minimize and Zoom. In #509.
- Triple-clicking a paragraph or code line in an agent reply selects that block instead of extending the selection to the end of the reply. In #535.
- Plaintext and untagged code fences receive JavaScript syntax highlighting while keeping their original language labels. In #471.
- Claude background subagents appear once instead of showing both a placeholder and an Agent tool row for the same task. In #536.
- Failed subagent tool calls retain their error output across Claude, Codex, ACP, Cursor, OpenCode, and Pi. Folded subagent rows show the failed-step count, and error details are capped at the same limit as top-level tools. In #569.
- Claude's `TaskCreate` and `TaskUpdate` tools populate the todo panel instead of appearing as subagents. Task status changes, renames, and deletions are applied, and task state survives resumed process and app restarts without mixing different Claude conversations. In #513.
- MCP discovery and management use the configured provider CLI binary paths and preserve disabled server state.
- OpenCode 2 global MCP timeout settings are recognized as settings rather than mistaken for legacy server entries. In #580.
- Glass transitions respect reduced-motion preferences even after glass-specific styles are applied.
- Creating a remote session keeps its initial creation and update timestamps aligned instead of immediately marking it as updated.
- Unix remote-host bootstrap scripts use LF line endings even when generated from a Windows checkout.
- A Windows host started by its scheduled task no longer fails to protect its data directory. `Set-Acl` rewrites the audit list, which needs a privilege the task's limited token does not have; the host now sets only the access rules. In #567.
- Windows host errors show PowerShell's message instead of the CLIXML progress records that Windows PowerShell writes to a redirected stderr. In #567.
- A remote host re-probes its model catalog when a provider CLI is updated or the catalog is five minutes old, so new models and settings appear without restarting the host. A new remote session drops settings the host's model does not offer, such as a 1M context on an account without it. In #567.

## [0.5.0] - 2026-09-29

### Added

- Experimental remote access runs persistent agent sessions on Windows, macOS, and Linux machines through SSH. Settings → Connections installs a version-matched host, pairs the desktop, manages the private tunnel, and can reconnect or update the host. Remote projects and their sessions appear in the normal project rail and session views. In #432.
- Remote sessions support Claude Code, Codex, Cursor, Grok Build, OpenCode, Pi, OMP, fx, Hermes Agent, and Antigravity when installed on the host. The host provides its own model catalog and runs each provider under the remote user's account. In #432 and #539.
- Remote projects use the normal Explorer, file editor, Go to File, project search, Changes, Git history, branch, and worktree views. File creation and editing, diffs, staging, commits, pushes, and pull request creation operate on the host checkout. In #432.
- Remote conversations support file and image attachments, saved drafts, Plan mode, and Build from a plan. The release now includes verified host packages for Windows, macOS, and Linux on x64 and arm64. In #432.
- The Help menu links to the Gespan website, repository, bug report, and feature request pages.

### Changed

- App startup overlaps workspace loading with optional UI loading. Streaming harness updates are batched, and transcript pools avoid unnecessary rebuilding and session saves.
- Automation cards have a larger interactive target, a separate enable toggle, and an accessible label.
- Release publishing waits for host packages before updating the in-app updater feed and can safely resume an interrupted draft release. In #528.
- Windows integration tests allow more time for PowerShell and cleanup operations and run test files without parallelism.

### Fixed

- Transcript scrolling holds the reader's place when earlier turns resize, does not jump back to the bottom while the reader scrolls up, and clears scroll observer state when turns are removed.
- Generated Git commit messages can be canceled; canceled or superseded results no longer populate Git dialogs.

## [0.4.3] - 2026-09-28

### Fixed

- Read-only Git checks no longer resolve the login-shell path, which could delay project stats and session saves after a Finder launch. Commits, sync, fetch, and clone still use that path when needed.
- The hidden project rail suspends its Git-stat listeners and reuses recent stats when reopened.
- Transcript updates no longer make the composer mascot measure layout on every animation frame.
- Startup and transcript saves no longer scan or reparse saved sessions for orphaned generated images; deleting a session still removes its referenced image files.

## [0.4.1] - 2026-09-28

### Fixed

- Reopening the project rail with Command/Ctrl+B keeps its project list and scroll position mounted, avoiding repeated Git-stat subscriptions and the delay of rebuilding the rail.
- The macOS Toggle Sidebar menu command affects only the focused window.

## [0.4.0] - 2026-09-28

### Added

- Operator can create and edit notes with `notes.write`; open Notes views refresh after an update.
- Operator can list and create project worktrees, start sessions in an existing checkout, and place new sessions in panes to the right or below another session.
- The project folder picker can open several folders at once, preserving their selection order and activating folders that are already open. In #443.
- Pasting a screenshot into the main or Quick composer attaches the image. Pasting a file or folder copied in a file manager attaches it to the message, including on Wayland. In #479.
- Codex-generated images appear in transcripts and persist across restarts, including images produced by subagents and BTW side conversations. Image assets are cleaned up when their messages or sessions are removed. In #399.
- Settings → Providers and the footer account picker show each Claude and Codex account's readiness and usage. The usage view suggests an account with more headroom when the current one is low or exhausted. In #492.
- Pi sessions show Anthropic or OpenAI Codex subscription usage when the configured provider supports it. In #431.
- Fedora and Enterprise Linux 10 users can install a native `.rpm` from GitHub Releases; CI builds and checks the package on Fedora and AlmaLinux. In #362.
- `Cmd/Ctrl+Shift+C` copies the selected Explorer path. The shortcut also works with non-Latin keyboard layouts and the focused project root. In #404.
- Completed plan and orchestrator turns have distinct animated celebrations, with their intent preserved in saved transcripts.

### Changed

- Provider usage is cached across Settings and footer views and refreshed on explicit request or appropriate polling intervals, avoiding duplicate CLI probes and unnecessary reloads.
- Project, session, editor, and transcript searches bound their work and cancel superseded requests. Session search no longer holds the write connection while scanning, and truncated results are indicated in the UI. In #462.
- Release workflow checkouts no longer persist GitHub credentials.

### Fixed

- Claude sessions keep the full native IDs of versioned models, including models missing from the live catalog, instead of selecting another generation or passing an invalid model name. In #488.
- The project picker keeps the project name visible when its parent path is long. In #507.
- `Cmd+K` clears the terminal when App: Search has been disabled or assigned another shortcut. In #491.
- Git commits launched from Finder or the Dock can find `gpg`, hooks, Git LFS, and credential helpers through the user's shell path. In #484.
- Codex free-plan monthly usage windows are recognized alongside session and weekly windows.

## [0.3.0] - 2026-09-27

### Added

- Settings → Keybindings can record, disable, and reset custom shortcuts for app, editor, tab, and menu commands. The native macOS and in-app menus show the active shortcuts, and conflicts with existing shortcuts are rejected. In #438.
- Settings → Providers can use an explicitly chosen Agent CLI binary path for each provider, with version validation and automatic detection when no path is set. In #407.
- `.jsonc` files receive comment-aware syntax highlighting in the editor and Git diff preview. In #382.
- Tab title menus can archive or delete all conversations in a tab.
- The macOS terminal supports Option and Command navigation and deletion shortcuts.

### Changed

- BTW side conversations open in an animated sheet, with improved submission and conversation restoration behavior. In #476.
- Second opinions can use a different model from the same provider when it is the only enabled provider. The picker excludes the model that produced the original answer and explains when no alternative is available. In #421.
- The compact sidebar has updated session and file icons and a clearer activity indicator; the compact project picker mascot is smaller.
- The redundant Changes button has been removed from Explorer.
- Finished streaming responses discard their temporary word-fade markup after the animation completes.

### Fixed

- Source-control file lists report paths relative to the workspace when the workspace is a subfolder of its Git repository, so nested workspaces no longer mix repository-relative and workspace-relative entries. In #465.
- Opening a file with CRLF line endings no longer doubles every line in the editor, preview, and diff view. Saving and staging keep the file's original line endings, and staged-only changes under `core.autocrlf` are shown instead of an empty diff. Fixes #411.
- Gespan now prefers the Claude binary found by the user's shell, then the inherited PATH, before checking fixed install locations. A transient busy-binary error on Linux is retried. In #448.
- Claude shell commands are restored in session transcripts, including long command labels.
- Completed GitHub issues show the correct status icon in the Inbox. In #455.
- BTW submissions report failures, saved conversations survive edge cases, and OpenCode replies no longer duplicate or reorder streamed text. In #476.
- A malformed PTY data chunk is skipped without throwing from the terminal listener. In #472.
- Inline Claude subagents no longer leave a turn busy after reporting back, so captured plans can be built. New plan turns also keep their own plan blocks after an app restart. In #452.
- The macOS shortcut conflict test now checks the platform's Command modifier instead of Control. In #453.

## [0.2.0] - 2026-09-25

### Added

- **BTW** opens a read-only side conversation on a completed agent response without changing the main thread. Use the response's BTW control or `/btw` in the composer. Side conversations support Claude, Codex, Cursor, Grok, OpenCode, Pi, and omp, retain their threads and model settings, and use the provider that produced the original turn even after a handoff. In #353.
- `/operator` gives an agent opt-in access to Gespan in that thread through a local `app` CLI. It can inspect models, start or draft sessions, read and message project sessions, organize folders, and read notes. App access lasts for that thread; `/gespan` remains a supported alias. See [Agent access to Gespan](docs/agent-access.md). In #423.
- Claude and Codex account controls show the cached account's plan, email, and organization in Settings, the account picker, and the usage popover. Identity refreshes after reconnecting. In #372.
- A usage-limit notice shows the provider's reset time and countdown, pauses queued messages, and offers manual resume or automatic resume after the limit resets.
- The macOS Quick composer global shortcut can be changed in Settings → Keybindings. The default remains Command+Shift+Space.

### Changed

- The selected Workspace sidebar tab is remembered separately for each project, including when a project is renamed.
- BTW controls and turn metrics sit with the transcript's response metadata; their hover and focus styles and the BTW popover spacing have been refined.
- Source-control diff utilities now cover reusing unchanged items and pruning stale entries, with tests for both behaviors.
- Composer controls fit better in narrow layouts. In #414 by @sambhavthakkar.

### Fixed

- Resuming an interrupted Codex session preserves its saved model and settings while the model catalog loads, instead of temporarily selecting another provider's model. In #422.
- Closing the last window quits the app on Linux, as it already does on Windows. In #419 by @sambhavthakkar.
- Escape handling waits for later keydown listeners, so controls can prevent the window-level Escape action when they handle the key themselves.

## [0.1.56] - 2026-09-24

### Added

- On macOS, Quick composer opens a floating prompt over any app with Command+Shift+Space. Choose a project, provider, model, permissions, and working copy; attach files or capture a screenshot; then press Return to start a session in the background or Command+Return to open it. Enable it in Settings → General. In #398.
- GitHub pull requests in the Inbox show check results, expandable GitHub Actions jobs and steps, and failure details. Failed checks can be sent individually or together to an agent for repair, with progress and the linked conversation tracked in the pull request. In #364.
- Single-clicking a file, diff, or search result opens a reusable preview tab. Double-clicking its tab or source item, or editing the file, makes it permanent. Preview state survives workspace restoration. In #385.
- Settings → Providers can set default providers, models, and picker visibility globally or for a selected project. Project defaults apply when opening or moving a blank session into that project. In #395.
- Settings → Editor has a **Format on save** toggle for Prettier-supported files; it is enabled by default. Turn it off to save the text as typed, including quote style. In #396.
- Background effects include **Haze**, available globally and per project with a live preview. In #390.
- When the project rail is compact, its sidebar opens temporarily as a drawer and closes on Escape, an outside click, or session selection. Project menus are available from the project picker even while the rail is hidden, including by right-click or keyboard. In #389.

### Changed

- The collapsed project rail defaults to icon mode for new settings; the hidden rail remains available.
- Compact-rail live-agent cards have more bottom spacing, and empty sidebar action groups no longer take up space.

### Fixed

- Non-plan Full Access Codex turns now accept supported MCP elicitation confirmations without an additional approval prompt.
- Claude tool rows reconcile complete streamed input, keep consecutive assistant messages separate, and show background tasks while Claude yields and later resumes.
- Codex streamed assistant and reasoning text is deduplicated per item instead of repeating completed content.
- Pi and omp ignore late tool-progress updates after a tool finishes, so completed cards do not return to a running state. In #391.
- The terminal dock keeps its last chosen side across projects, restarts, and reloads. In #400.
- Clicking a file in the activity log opens the path shown in its label; mismatched preview paths no longer show an unrelated diff, and home-relative paths resolve correctly. In #330.

## [0.1.55] - 2026-09-23

### Added

- Jira Cloud joins the Inbox with site, email, and API-token connection settings; issue browsing; descriptions and comment threads; comment posting; and shared project filters. **Ask** and **Start work** include the ticket's description and Jira identifier, and Start work lets you choose a local project. This integration uses API tokens without scopes; scoped tokens and Jira Data Center are not supported. See [Jira setup](https://github.com/0xvasanth/gespan/blob/v0.1.55/docs/jira.md).
- Jira issues support background activity notifications, project-level mute controls scoped to each Jira site, and **Issue appeared** automation triggers that run in the automation's selected workspace. Project lists follow pagination, connection failures remain isolated from other Inbox providers, and disconnecting clears saved credentials and cached Jira content.
- Conversations have in-transcript Find with match highlighting, previous/next navigation, and Command/Ctrl+F, F3, and Command/Ctrl+G shortcuts. Global conversation-search results now jump to the matching transcript block.
- Command/Ctrl+Up and Command/Ctrl+Down switch to the previous or next session inside the focused tab. Sessions already visible elsewhere swap panes instead of mounting twice.
- The session sidebar can be shown or hidden independently through the title bar, View menu, or Command/Ctrl+Shift+B, with the choice remembered across launches.
- Background artwork supports Dither, ASCII, Halftone, and Scanlines effects, processed in a worker and cached by image revision and theme. Effects can be selected globally or overridden per project with a live preview. Initial background-effect support in #347 by @404khai.
- Claude Opus 5.5 sessions have a dedicated animated welcome scene that adapts to the available space around the Composer, alongside the existing Astra welcome screen.

### Changed

- Chat is the default transcript layout; saved choices of chat or full-width layout remain unchanged.
- Sent prompts rise into the transcript, and the Composer moves into its dock on the first message without changing width. Streaming replies reveal words progressively, while tool steps use paced, masked entrance animations to smooth bursts of updates. Motion respects reduced-motion preferences.
- Switching sessions preserves recently rendered transcripts and scroll positions, prefetches neighboring sessions, and avoids redundant transcript saves. Deferred cleanup, memoized sidebar cards, and staged initial transcript rendering reduce work during navigation and improve first paint.
- Sidebar diff statistics use tighter spacing around thousands separators.
- The project background dialog stays within the viewport with scrollable content and updated effect controls.

### Fixed

- Explorer sorts numbered files and folders naturally, placing names such as `chapter-2` before `chapter-10` while keeping folders first. In #356 by @404khai.
- Opening a file in its default application validates the path and reports launch failures. File and tab context-menu actions show actionable errors instead of silently failing.

## [0.1.54] - 2026-09-22

### Added

- The latest user message can be recalled, edited, rewound, and resent across Codex, OpenCode, Pi, and omp sessions, with attachments, drafts, and provider state kept consistent through failures. In #261 by @shxntanu.
- Sessions can be linked to GitHub issues or pull requests from the sidebar. Linked identities persist, and event automations restore their work-item links while refreshing session titles.
- Markdown files have a shared document preview with collapsible frontmatter plus in-preview Find, match navigation, case, whole-word, and regular-expression filters, highlighting, and keyboard shortcuts.
- Explorer can optionally show Git-excluded files, resolved through repository ignore rules. In #217 by @kartava.
- File-editor syntax highlighting now covers C, C++, C#, Java, PHP, SQL, XML, SVG, YAML, Go, Dart, Swift, Kotlin, Ruby, shell, TOML, Scala, Lua, R, Perl, PowerShell, Objective-C, Protocol Buffers, and Dockerfiles. In #348 by @404khai.
- The Changes tab can pull the tracked current branch, with shared Git-operation progress, success or error feedback, and automatic refresh of changed files and open editors. In #352 by @jonathanlamela.
- Claude Code catalogs include Claude Opus 5.5 with extended thinking, fast mode, and 1M-context support for Claude Code 2.1.280 and newer. In #355 by @kartava.

### Changed

- Diff addition and deletion counts use thousands separators throughout the project rail, sidebar, editor, file tree, review, and unified diff views.

### Fixed

- Hermes turns stay busy while detached subagents are running and resume automatically with their completed transcripts instead of requiring a manual Continue. Hermes ACP usage updates also populate the context meter. In #335.
- Pressing Enter in the branch picker selects the highlighted branch while preserving the create-branch action for unmatched searches.
- Composer drafts survive closing and reopening a session pane. In #336 by @bluzername.
- Edited-turn resend recovery restores the prior transcript and draft cleanly when a provider rejects or fails the rewind, and accepted rewinds retain the right conversation state.
- The native macOS Window menu again includes the standard tiling actions such as Fill, Center, and Move & Resize. In #344 by @sensitiky.
- Generic Claude live-catalog aliases now include the concrete version reported by Claude Code, such as `Opus 5.5 (1M context)`, while retaining the stable alias used to launch sessions. The resolver handles future Claude family and version identifiers without requiring another display-label update.

## [0.1.53] - 2026-09-21

### Added

- The workspace picker can attach a session to an existing worktree from a submenu, instead of only creating a new worktree or staying on the current checkout.

### Fixed

- Add-to-chat from a file-only workspace still opens a split session pane when no session tab is already open, seeding a replacement from the first known session instead of dropping the request. In #325.
- Renaming a project folder on disk keeps that project's sessions, settings, recents, and terminals attached instead of treating the new path as a different project.
- Agent markdown, code blocks, and diagrams pick up their intended styles after the frontend source-tree move.

## [0.1.52] - 2026-09-20

### Added

- Automations can run agents on hourly, daily, weekday, or weekly schedules; launch immediately with **Run now**; or react to GitHub, GitLab, Linear, and Azure DevOps Inbox events without keeping the window in the foreground. The new Automations surface includes starter templates, reusable or isolated workspaces, run history, and slash-triggered skill selection in prompts. In #327.
- Antigravity is available on macOS and Linux as a live ACP provider with its own vector mark, model discovery, file and image attachments, permission requests, access modes, persisted session resume, cancellation and process recovery, and discovery of skills from `~/.gemini/antigravity/skills`. In #314 by @elijah7x.
- Azure DevOps joins the Inbox with PAT authentication for Azure Boards work items and Azure Repos pull requests, including attention filters, details, threads, comments, reviewers, and textual diffs for cloud and HTTPS on-premises organizations. Azure DevOps work-item and pull-request activity can also trigger automations. In #317 by @jonathanlamela.
- Composer messages can be saved as persistent session drafts instead of being sent immediately. Drafts survive restarts, appear in session status, can be sent later, and can be removed without changing conversation history.
- New sessions can choose the current checkout, an existing worktree, or a draft workspace that creates its worktree and a descriptive branch on the first turn. Draft workspaces support branch renaming and expose their checkout identity in the Explorer.
- The Changes panel can amend the latest local commit when `HEAD` has not been pushed, and resets amend mode when the branch or commit changes. In #324 by @kartava.
- GitHub issue and pull-request URLs render as interactive work-item chips with hover and keyboard-focus previews for metadata, state, labels, and assignees. An optional authenticated prompt can also star Gespan through the GitHub CLI.
- The file editor has a draggable CodeMirror scrollbar with change and diagnostic markers, plus a full-width sticky search toolbar.
- Files can open as standalone top-bar workspace tabs through a persistent setting, and tab opening and closing can use reduced-motion-aware animations through a separate opt-in setting.
- The project rail has a persistent compact mode that gives workspace content more room while retaining project navigation and status.

### Changed

- Model controls use consistent reasoning-option behavior across providers, can show model settings as beside-picker pills, open the relevant model list directly, and identify the provider behind every favorite. Effort, service-tier, and fast-mode settings are grouped consistently, with effort icons for Pi and omp thinking levels and a speed icon for service tier. In #323 by @D3nnis72.
- Orchestrated workers use recoverable worktrees seeded from the lead checkout, apply checkpoints with conflict and symlink safeguards, support retrying stopped workers, and clean up their temporary branches.
- Automation creation opens directly into the template picker, keeps its filters and templates in one scrolling region, and lets prompt fields grow beyond the default Composer height.
- Worktree deletion no longer requires typing the worktree name, while commit actions, modal titles and borders, and provider-setting controls use clearer states and lighter styling.
- Banked Codex reset details appear only when resets are actually available, and project mascots no longer use a separate unavailable-reset state.
- The frontend source tree is organized by application composition, product feature, provider integration, platform adapter, and shared code instead of the former `chrome`, `surfaces`, and catch-all `lib` directories. In #331.
- Session removal, resilient boolean preference storage, and repository-backed GitLab and Azure DevOps Inbox fetching now use shared lifecycle and data-access helpers.

### Fixed

- Removing the final session associated with a worktree asks about deletion only when an unused worktree actually exists.
- Removing a saved draft is serialized with session persistence so reusing a session ID cannot restore the deleted draft.
- Antigravity ignores malformed configuration updates without losing valid options, fails closed when access-mode changes are rejected, and retires stale or blocked transports so cancelled, forgotten, timed-out, or replaced sessions cannot leak output into a later turn.

## [0.1.51] - 2026-09-18

### Added

- Git worktrees provide independent working copies for parallel sessions. The working-copy picker can create a worktree from a new or existing branch, open another working copy in a new session, and recover sessions whose worktree was removed. Settings → Worktrees lists branch, status, unpublished commits, and associated sessions, with guarded deletion that preserves branches and sessions by default. In #319.
- Settings → Providers can rename and remove named Claude Code and Codex accounts. Removing an account deletes its stored credentials, stops its running turns, and retains existing conversations with a clear prompt to switch accounts before continuing.
- The Go to File dialog now doubles as a fuzzy command palette when opened with Command/Ctrl+Shift+P or a leading `>`. Its first action reloads Gespan, also available with Command/Ctrl+Shift+R, with confirmation before discarding unsaved files. In #296 by @MichaelOgunjimi.
- User messages can be copied with their attachments or saved directly to Notes, and selected transcript text offers the same Notes action with success and error feedback. Message timestamps remain visible even for prompts that contain only a note, handoff, or second-opinion card. In #291 and #320 by @ognjeeen.
- Agent question options support full keyboard navigation with Arrow keys, Home, End, number shortcuts, Enter, and Space for both single- and multi-select prompts.

### Changed

- Add-to-chat actions from file-only workspaces open a new session pane and seed its focused Composer with the quoted or plain text, leaving the caret ready at the end.

### Fixed

- Open editors reliably reload after agent edits and external file changes, including updates that race the initial file watch or preserve the previous modification time.
- Stopping a turn or beginning the next one cancels unresolved approval requests, removes stale approval controls, and marks their unfinished tools as cancelled.
- Conversations created before named Claude Code and Codex accounts were introduced continue under the default account instead of losing their provider session association.
- Composer focus follows the visible active session in split layouts instead of being captured by a hidden session.

## [0.1.50] - 2026-09-17

### Added

- Hermes Agent is available as an ACP harness with live model discovery, image and file attachments, permission prompts, in-flight redirects, and persisted session resume. Install Hermes, configure a provider with `hermes model`, and Gespan will add it to the model picker. In #282.
- Projects can be organized into persistent, collapsible groups in the project rail, with custom names, colors, and mascots. Projects can be assigned or returned to the ungrouped section from their context menu.
- On Windows, closing a window can hide it to the system tray so running agents continue; the behavior is enabled by default, configurable in Settings, and paired with tray actions to reopen or fully quit Gespan. Full quits coordinate every window, count all running turns, ask once, wait for workspace saves, recover from stale confirmations, and abort safely if required persistence fails. In #224 by @goujandev.
- Claude Code and Codex support multiple named accounts. Add or switch accounts from the usage footer; each project remembers its selection, and existing conversations remain pinned to the account that started them. In #280.
- OpenCode Go usage appears in the status-bar footer with five-hour, weekly, and monthly limits and reset countdowns. Credential discovery supports environment overrides, JSON and JSONC configuration, and XDG data directories. In #263 by @D3nnis72.
- The branch picker can create a branch through a dedicated name dialog, with the new branch immediately available for selection.
- Files can be dragged from the Explorer into the Composer, with a drag preview and the same attachment handling as files added through the picker.
- Project menus can open a project in a detected external editor on macOS, Windows, and Linux.
- Binary and image viewers can copy the original file to the macOS clipboard from their toolbar or context menu, with temporary success feedback.
- GitHub pull-request headers include an action to copy the head branch name. Closes #248 in #273 by @bluzername.
- Contributors can set `GESPAN_DEV_APP_NAME` to run a separately named macOS development app without changing the default bundle identity. Invalid names and path traversal are rejected. In #284 by @MichaelOgunjimi.

### Changed

- Workspace and file tabs have more consistent alignment, spacing, active-state highlighting, rounded corners, and cursor behavior, while the terminal dock uses a simpler trailing layout.
- Changing an OpenCode session's access mode updates its live permissions immediately, and switching to Full Access automatically resolves residual approval prompts.
- Orchestrated workers use private scratch directories and canonical write-path checks. Paused runs remain inspectable, interrupted work can be retried after resuming, and invalid orchestration proposals are repaired before results are published.

### Fixed

- Pasting or dropping files from Finder into the file tree works reliably on macOS, including safe handling of symlink aliases; drop targeting also accounts for Windows display scaling. In #264 by @kartava.
- The Composer regains focus after answering a question, finishing an agent turn, or returning to the Gespan window without stealing focus from another Composer or an open picker. In #292 by @MichaelOgunjimi.
- Context menus can use their intrinsic height, tab-group menus open on the correct side, light-theme popovers remain opaque, and reorderable tabs use the default cursor.
- Unix orchestration scratch directories retain restrictive `0700` permissions when their ownership is transferred to the worker.

## [0.1.49] - 2026-09-16

### Added

- Usage controls open detailed Claude and Codex limit views with per-window progress, reset times, and refreshed status. Codex accounts can inspect and redeem banked rate-limit resets with confirmation, while project mascots reflect whether resets are available.
- The Inbox menu and Inbox view can mark all visible activity as read with persistent state. In #253 by @ognjeeen.
- GitHub Inbox aggregation discovers work items from both fork and parent repositories and keeps operations and caches scoped to the correct repository.
- Shift-click selects a range of sidebar sessions, while Command/Ctrl-click adds or removes individual sessions from the selection. In #259 by @ognjeeen.
- Provider footer controls can launch the official browser sign-in flow for Claude Code, Codex, Cursor, Grok Build, and fx when authentication is required. Submitting while signed out opens the same focused sign-in experience instead of printing the CLI error into the transcript.

### Changed

- Settled turns fold advisor interjections, status rows, and delegated runs into the work trail while keeping errors, interruptions, and failed runs visible. Folded prose is visually quieter and status-only groups use a clearer label. In #237 by @elijah7x.
- Linked work-item panels remain mounted across workspace-tab switches for instant restoration, and their external-link action now sits in the responsive panel header.
- The first editor opened beside a conversation is placed to its left, preserving the session on the right.
- Transparent macOS windows use native visual-effect backing, and stationary glass layers are isolated from modal, popover, and notice animations for more stable compositing.
- Markdown mode tabs, skill selection, and Orchestrator controls have simpler styling and improved contrast across light and dark themes.

### Fixed

- Orchestration waits wake as soon as a worker requests approval or other input, including when input was already pending, and unavailable approval controls stay hidden.
- GitHub pull-request actions accept successful commands that produce no stdout and then refresh the pull request state.
- Inbox alerts are suppressed for activity created by the current user across GitHub, GitLab, and Linear.
- PowerShell and Windows shell commands preserve quoted and partially quoted arguments, recognize option aliases, and stop wrapper-flag parsing at file scripts. In #233 by @notsapinho.
- The branch picker focuses its search field after the popover becomes visible. In #246 by @actuallyakshat.
- The Claude usage footer no longer refreshes or writes credentials owned by Claude Code, avoiding refresh-token rotation races that could force frequent reauthentication.

## [0.1.48] - 2026-09-16

### Added

- Drag a split pane into the title-bar tab strip to detach it as a separate workspace tab. Chat, editor, and terminal panes keep their contents and focus.
- Configure sounds, desktop banners, and sidebar indicators by category for each project from Settings or the project and Inbox menus. Projects can be muted for one, four, or eight hours, until a custom time, or until manually resumed; bulk controls and persistent mute indicators are included, and muting hides Inbox badges without clearing unread activity. In #242 by @ognjeeen.
- GitHub pull-request details include confirmed actions to merge, convert between draft and ready, close, and reopen the pull request, then refresh the Inbox with its new state.
- Title-bar tabs show a teal completion check for an unseen agent response until the tab is viewed, while active runs keep their busy indicator.

### Changed

- Linked GitHub issues and pull requests open in a resizable panel beside their session instead of replacing it with the Inbox. Item identity stays pinned while the details scroll as one view, related threads are omitted from the side-panel layout, and review actions remain visually distinct.
- The usage footer names the active terminal process in place of the generic terminal label and uses tighter control and icon spacing.
- Moving a note to another project now uses the same searchable, keyboard-accessible project picker as the sidebar.
- Selection highlights, structural separators, and primary actions use shared theme-aware styling across the interface, and the application icons have been refreshed.
- Terminals answer OSC color queries with resolved colors from the active theme, and the project terminal dock no longer applies its own background tint.

### Fixed

- Paragraphs and lists in agent replies have clear, consistent spacing without adding trailing whitespace to the message. Fixes #218 in #239 by @bluzername.

## [0.1.47] - 2026-09-15

### Added

- Settings can now be searched by name or keyword across every page. Results jump directly to the matching row, the navigation is organized into **App**, **Agents**, and **Workspace** groups, and transcript and composer preferences have their own **Chat** page.
- Drag an inactive workspace tab onto any edge of an open pane to merge its complete layout into that workspace. Files, terminals, split arrangements, and focus move together, while dropping onto a blank session replaces it.
- Settings → Appearance includes a persistent **Accent color** control with named presets and a custom picker. The chosen color is applied to the composer send button and user-message bubbles with an automatically legible foreground.
- Model flyouts for handoffs, second opinions, alternate Plan builds, and orchestration assignments open an adjacent effort picker when the hovered model supports reasoning levels, and apply the chosen model and effort together.
- Windows now delivers native toast notifications for completed turns, input requests, and reminders. Notification clicks restore a minimized window and open the related session, while blocked notifications are reported with a link to Windows Settings. In #220 by @ardevdevts.
- Inbox issue details show when the issue was created. In #231 by @ognjeeen.
- Orchestration lead cards show a compact subagent summary with per-task status in a hover or keyboard-focus tooltip, and expand their full controls while active, selected, or busy.
- The **Working agents** preview remains available in the sidebar when the project rail is collapsed, including project identity, elapsed time, current activity, status, selection, and expandable overflow.
- The GitHub issue chooser includes a structured feature-request template and again permits blank issues.

### Changed

- OpenCode models are grouped under readable provider names in the model picker, and provider names are included in search.
- Activating a session now loads that harness's live model catalog immediately instead of waiting for the model picker to open.
- Codex shell activity unwraps launcher commands and presents file inspection as readable **Read**, **Find**, and **List** steps while preserving the underlying command preview, including in saved transcripts.
- Project terminal creation and activation controls have moved from the title bar to the usage footer, leaving more room for workspace tabs.

### Fixed

- Paused orchestration runs explain why resumption is unavailable, link to another running session that is blocking the checkout, wait for interrupted work to stop, and keep composer text, attachments, and the selected mode when a submission is rejected.
- Orchestration scopes accept valid absolute paths by rebasing them to the project root, reject paths outside the project with a clear error, and compare Windows drive, UNC, separator, case, and extended-length path forms consistently.
- Codex installations managed by Bun are detected when locating the CLI. In #82 by @jagadhis.
- Expanding an orchestration card no longer shifts its header downward.

## [0.1.46] - 2026-09-14

### Added

- **Agent orchestration v1** lets a lead agent coordinate up to four workers in the same checkout. Choose worker providers and models, review and edit the proposed assignments before starting, and let the lead manage dependencies, review results, request corrections, and redirect supported workers mid-turn. Overlapping write scopes are queued, and worker approvals and questions are routed through the lead. In #228.
- Orchestration workers are grouped under their lead in the sidebar, with status, model, and expandable details. **View agents** opens their transcripts beside the lead. Run history survives restarts, interrupted work pauses for review, and stopping the lead stops its workers too.
- Completed agent turns show provider-reported token usage, cache metrics, and output rate in a hover or keyboard-focus preview, with metrics retained in saved conversations.
- Web links in user messages show compact page-title and favicon previews while preserving the surrounding text. Preview requests validate public destinations and keep fetching outside the webview.
- Settings → Appearance includes a **Dark-mode lightness** slider and remembers its value independently of light mode.
- Chat backgrounds have separate opacity controls for empty and active sessions, including project-specific overrides. In #191 by @shxntanu.
- GitHub pull-request reviews in the Inbox can switch between changed hunks and full-file context. In #189 by @UtkarshRahim.
- **Close All Tabs** is available from the menu and Command/Ctrl+Shift+W. It closes the active tab's editor files first, then closes the workspace tabs on a subsequent invocation, retaining a blank session and confirming unsaved files and running terminals. In #215 by @kartava.
- Notes can be moved between projects without changing their order or losing edits during navigation. In #187 by @ognjeeen.

### Changed

- Closed conversations are prefetched on hover or press and retained in a bounded cache for faster reopening, with safeguards against stale loads and duplicate tabs.
- Inbox cards mount progressively to keep large lists responsive. In #209 by @notsapinho.
- Reordering tabs and projects uses shared motion settings, with smoother scrolling and consecutive drag gestures. In #206 by @ognjeeen.
- Sidebar session cards place linked work-item and archive controls together in the footer, show a single provider icon, and retain the default cursor on reorderable items.
- Linked work-item update notices now sit inside their session pane, make the agent action more prominent, and offer clearer open and dismiss controls.

### Fixed

- OpenCode falls back to readable local paths for unsupported attachment formats instead of sending provider-rejected file parts, and repairs sessions already stuck on an unsupported file turn. Fixes #211.
- **Supervised** access explicitly sets Claude Code's permission mode, preventing local default settings from silently switching the session to automatic approvals or bypassed permissions. In #203 by @prkl78.
- OMP advisor interjections no longer fold away complete answers or break assistant streams. Saved conversations recover interjection boundaries and status-split continuations, while long interjections collapse by default. In #156 by @elijah7x.
- Continuing a conversation dismisses its due reminder and linked-update notices while preserving future reminders. Linked-activity sounds no longer repeat when the same update remounts.
- Opening the sidebar project picker focuses its search field reliably. In #226 by @actuallyakshat.
- Background GitHub CLI and related helper commands no longer flash console windows on Windows. In #221 by @korefs.
- Nested transcript scrollers keep receiving wheel gestures when the outer transcript reaches an edge, including gestures over SVG icons and containers that scroll on only one axis.
- Orchestration cleanup releases checkout reservations when a window closes and removes stale run and worker ownership records when conversations are deleted. Worker tabs wait for their lead to open, sidebar controls remain independently keyboard accessible, and completed or stopped runs release the Undo lock.

## [0.1.45] - 2026-09-13

### Added

- Subagent rows show the child's model beside its step count when the provider reports it, and retain it in saved conversations.
- Subagent trails now include OpenCode child sessions and Pi/omp progress, including separate rows for parallel and chained tasks. Cursor recovers child messages and tools from its local stores, names foreground tasks correctly, and restores expandable rows in saved conversations. Cursor, Grok Build, and fx also route child updates carrying a parent tool ID into the same trails. OpenCode pairs concurrent runs by session ID, and repeated progress updates merge into their existing steps.
- Subagents now get a row each in the transcript, sitting under the agent's own work with an animated mascot, a shimmering name while the run is live, and a count of the steps it has taken. Clicking a row opens the subagent's trail inline, grouped into phases the same way the main transcript groups work, so a long run reads as what it said and the calls that followed rather than one flat dump. The rows keep their place while the work above them folds and re-folds. Claude and Codex both report their subagents' work; Codex spawns are named from their brief, stay running until the agent itself reports otherwise, and one spawned agent no longer shows up as several rows.
- GitLab's **Needs attention** Inbox view now uses pending GitLab To-Dos to include assignments, mentions, and review requests from every accessible repository. Remote-only items support details, discussions, comments, and merge-request diffs without requiring a local checkout.
- Sessions linked to a GitHub issue or pull request now surface unseen comments, reviews, commits, and state changes in the sidebar and in an activity notice. Open the new activity directly, add it to the composer for an agent to address, or archive or delete the session after its issue closes or pull request closes or merges.
- Settings → General can show an optional standalone effort picker beside the model picker for quicker changes, and remembers the preference. When the standalone control is hidden, the combined model picker shows the selected effort beside the model name.
- Click a skill in Settings → Skills to inspect its `SKILL.md` in a responsive inline panel, switch between rendered Markdown and source, and expand its metadata. The preview supports keyboard focus restoration and Escape-to-close. In #172 by @ognjeeen.

### Changed

- While an agent is busy, entering a follow-up replaces the **Stop** action with **Send** instead of showing both controls at once.

### Fixed

- Clicking or dragging a session card no longer selects its text.
- Computer Use access confirmations are accepted automatically when Codex is already running in Full Access mode; other MCP confirmations still require an explicit decision.
- GitLab Inbox repository detection no longer flashes console windows when it invokes Git on Windows. In #200.
- Claude Sonnet 5 appears only with Claude Code 2.1.197 or newer, preventing older CLI versions from receiving an unsupported model argument. In #199 by @nulljosh.
- Claude model choices resolve consistently between the CLI's short live aliases and Gespan's full startup model IDs, so relaunching no longer switches a saved session to a different model family.

## [0.1.44] - 2026-09-12

### Added

- Set a reminder from a session's menu using a preset or custom date and time. Gespan persists scheduled reminders, delivers a notification when one is due, keeps reminder notices available in the session, and shows the scheduled time when cancelling one.
- The model picker remembers the six most recently used models. Right-click the current model or press Command/Ctrl+Period to switch among them quickly.
- Notes support normalized tags that can be edited and searched, and selected text from an agent transcript can be saved directly as a note.
- File and terminal tab menus include **Close Others**, with confirmation before closing unsaved files or running terminals.

### Changed

- Model selection and model settings now share one searchable, keyboard-accessible picker with nested menus, provider tabs, favorites, and inline setting controls.
- Returning to a project restores its last active session, editor, or terminal instead of choosing a different pane. In #144 by @kinsomicrote.
- Failed tool activity stays concise by default and can be expanded directly from its transcript summary to inspect the error.
- Transcripts preserve the provider and model used for each turn, including across reloads, handoffs, second opinions, and Claude model switches.

### Fixed

- Markdown file links distinguish document headings from local paths, handle bare and percent-encoded filenames, reject encoded network paths, and navigate to the requested source location reliably after reload. In #146 by @yankawai.
- Codex transport retries and fallback diagnostics no longer appear as transcript events, while terminal errors and unrelated runtime warnings remain visible.
- Background tabs preserve the composer's measured height, so returning to a tab no longer collapses a multi-line draft to one row. In #182 by @goujandev.
- File attachments now reach Codex, Claude Code, Pi, and omp through a local-path fallback when they cannot be sent inline, including attachment-only messages and mid-turn follow-ups. ACP resource links and OpenCode file parts keep their native formats. Fixes #174.
- Approvals and questions from nested Claude, Codex, and OpenCode sessions route to the correct active parent session, queue safely when several arrive, and surface reply failures instead of leaving the turn stuck.
- Files selected from search, the file picker, or the filesystem open by their exact path instead of being redirected by fuzzy path matching.
- Web links in agent messages now open in the system browser instead of relying on unavailable in-webview navigation. Fixes #175.

## [0.1.43] - 2026-09-11

### Added

- Settings → Inbox now reports whether the GitHub CLI is installed and authenticated, alongside the existing GitLab and Linear connection controls. The Inbox shows only connected sources, falls back safely when one is disconnected, and offers an **Add connection** menu that opens the matching Settings card. In #166 by @goujandev.
- Use `/add-to-folder` in the composer to place the current session in an existing sidebar folder or create a new folder without interrupting the prompt.
- Ungrouped pinned sessions now appear in a dedicated **Pinned** sidebar section that can be collapsed independently for each project and expands automatically while searching.
- Click an image attachment in the composer to inspect it in a full-screen preview; close it with Escape, the close button, or the backdrop, and focus returns to the attachment.
- Right-click file links, inline file paths, and code-block paths in agent messages to open them in Gespan or the default app, reveal them in the system file manager, or copy their absolute or project-relative path.
- macOS releases now include separate signed packages for Apple Silicon and Intel Macs.

### Changed

- The session change-review card now appears after the latest completed reply instead of above the composer, stays hidden while a turn is running, summarizes total additions and deletions, and shows up to three changed files before offering to expand the list.
- File mentions created from an editor selection use the concise `@file (line…)` form, and the line location is highlighted as part of the mention.
- Inbox item identity, metadata, related threads, actions, and pull-request tabs remain pinned while descriptions, comments, and diffs scroll beneath them.
- Navigation, menu, tab, and file labels use tighter, more consistent line heights.
- Windows no longer shows a redundant centered title between the tab strip and native window controls.

### Fixed

- Codex Full Access approvals no longer block a turn, native Codex questions and supported MCP confirmations appear in the shared input UI, optional questions show their timeout and remain open after interaction, and access-mode changes made during a turn are applied to the next turn. Pending-input notifications also track concurrent requests individually and clear correctly when Codex resolves or cancels them. In #139 by @gettyeuro.
- A failed provider connection is retired so the next prompt can reconnect cleanly. In-progress tools and approvals are settled as failed or cancelled, while failed subagents expand automatically and show the provider's error details instead of leaving a session looking stuck or successfully completed.
- Truncated labels preserve letter descenders across tabs, navigation, menus, file views, and search results. In #119 by @ognjeeen.
- The project logo picker opens in the selected project's directory instead of an unrelated location. In #163 by @ognjeeen.

## [0.1.42] - 2026-09-10

### Added

- GitLab joins the Inbox alongside GitHub and Linear. Connect GitLab.com or a self-managed instance from Settings, then browse and filter issues and merge requests, inspect details, comments, assignees, labels, and diffs, post comments, and start or discuss work without leaving Gespan.
- Sessions started from a GitHub Inbox item, or whose first prompt references a GitHub issue or pull request, remember that work item. Session cards link back to it, Inbox rows show related thread counts, and issue or pull request details link to every matching current or archived thread.
- Settings → Skills lists file-based skills from Gespan, the current project, personal folders, and supported harnesses. Filter or refresh the catalog, enable and disable individual skills, create a starter project or personal `SKILL.md`, and copy or reveal a skill's path. In #137 by @imnakul.
- Edit and Write activity in agent transcripts shows the tool's exact diff or written content in an accessible hover and keyboard-focus preview; click through to open the full file or diff.
- Right-click file tabs to open a file in its default app, reveal it in the system file manager, copy its name or absolute or project-relative path, or close the tab.
- Selecting code in the editor opens an **Add to chat** action that inserts the file and selected line range into the composer without copying the code itself.
- Press a mouse's middle button or scroll wheel on a workspace, file, or terminal tab to close it without selecting a background tab first. Existing unsaved-file and running-terminal confirmations still apply, and the sole blank workspace tab remains open. In #154 by @50BytesOfJohn.

### Changed

- The Settings model picker now uses Gespan's theme-aware popover, with keyboard navigation, active-option announcements, and reliable focus restoration instead of the operating system's native select menu. In #149 by @ardevdevts.
- Skill names, sources, paths, and creation controls use the same sans-serif interface typography as the rest of Settings.

### Fixed

- Renaming a session remains editable when its agent is working, including when the turn starts after rename mode opens. In #143 by @yankawai.
- Disabling a project skill allows an enabled personal skill with the same name to take its place; disabling either path no longer hides the wrong skill.
- Empty sessions update their displayed project label immediately when the tab group's custom label is changed or cleared.

## [0.1.41] - 2026-09-09

### Added

- OMP models support fast mode, including live RPC and configuration updates with a clear fallback when a model does not support it.

### Changed

- The file explorer avoids unnecessary rerenders and preserves unchanged file-icon DOM for smoother updates.
- The Changes panel header consistently shows its label instead of replacing it with diff counts.

### Fixed

- The sidebar update control stays hidden when no update is available and prevents duplicate installs from concurrent clicks. In #132 by @fobsouza.

## [0.1.40] - 2026-09-08

### Added

- Working-tree reviews now separate staged changes against `HEAD` from unstaged changes against the index, including partially staged files.
- The Changes panel can organize files into a collapsible directory tree, remembers the selected list or tree view, and can open every change in one review.

### Fixed

- Code block syntax highlighting follows Gespan's appearance preference instead of the system color scheme. In #117 by @kartava.
- Split conversation panes share one continuous chat background instead of repeating the image in every pane.
- Project search safely treats include filters beginning with `-` as path patterns instead of Git options. In #125 by @Karajelly.
- Release publishing validates and uploads the expected versioned artifacts for every supported platform.

## [0.1.39] - 2026-09-08

### Added

- Windows releases now check for, download, and install signed updates through the same in-app update flow as macOS.

### Changed

- The prompt outline remains visible on slightly narrower windows.
- Removed the scrolled transcript's top-edge fade and blur effect.

## [0.1.38] - 2026-09-08

### Added

- The sidebar project picker is now searchable and keyboard navigable, shows each project's parent path, and includes actions for opening a new project or starting a new tab.
- Right-click a title-bar tab to close that tab, the other tabs, or every tab to its left or right. Bulk closing still protects unsaved files and running terminals.
- Shift-click conversations in the sidebar to select several at once, then pin, unpin, archive, unarchive, move into or out of folders, or delete them together.
- Settings → Appearance → Chat background adds an on-device image behind empty sessions or every conversation, with adjustable visibility. Each project can override the global image from its project-rail menu.
- Long transcripts have a vertical prompt outline for jumping between turns. Hover or keyboard-focus a marker to preview its prompt and reply. In #90 by @kartava.
- Drag image files into a note to copy them into Gespan's local note storage and insert them into the note at the cursor.
- Archive the focused conversation with Shift+Command/Ctrl+A. The shortcut stays out of editors, terminals, diffs, and open overlays. In #89 by @kualta.

### Changed

- Scrolled transcripts fade and blur smoothly beneath the title bar, and popover backdrops now use theme-aware tints.
- Light mode uses an opaque native window for legibility, preserves the dark-mode glass settings, and gives the composer theme-specific shadows and send-button states.

### Fixed

- Enabling Sounds now plays the switch cue immediately. In #111 by @kartava.
- Sidebar multi-selection clears reliably when its menu closes or the pointer moves outside the selected conversation cards.
- Chat background changes appear across open session panes immediately, and the empty-session arcade stays hidden when a background is visible.
- Composer keyboard handlers ignore active IME composition, preventing Enter, Escape, and picker actions from firing while composing text.

## [0.1.37] - 2026-09-07

### Fixed

- Improved transcript performance by rendering collapsed work only when opened, skipping hidden-tab layout work, and reusing line-height measurements across reflows.
- Pending approval controls remain visible when completed transcript work folds, and switching tabs preserves transcript state.

## [0.1.36] - 2026-09-07

### Added

- Filter Linear Inbox issues by team and project, including issues with no project. Team filters stay in sync with Settings. In #103.

### Fixed

- Improved performance in tool-heavy conversations by avoiding repeated rescans when grouping transcript activity.
- Projects with the same folder name keep independent names, colors, logos, and mascots. Existing appearance settings migrate to each project, and shared logo files remain available while another project uses them. In #104.
- Terminal focus stays in place after changing directories with `cd`. In #94.
- Wrapped inline code grows to fit its content, and list markers stay beside it. In #93.
- GitHub pull request lookups qualify the head branch with its repository owner.
- The Windows installer uses the Gespan icon.

## [0.1.35] - 2026-09-06

### Added

- Inbox items have an **Ask** panel for discussing and analyzing GitHub and Linear issues and pull requests without leaving the Inbox. Discussions remain available while switching items, can be restarted, and stay out of project history, recovery, and notifications.
- Settings → Appearance → Interface scale zooms the full UI from 50–200% and persists the choice. Use Command/Ctrl with `+`, `-`, or `0`, the View menu, or the settings slider. In #86 by @xaccefy.
- Settings: Notifications, off by default. With it on, a system notification appears when a turn finishes or an agent waits on an approval or question in a session that is not on screen, whether Gespan is in the background or another session is open; clicking it jumps to that session. Turning it on asks macOS for permission, and a blocked state links to System Settings. The Sounds setting decides whether the notification plays a sound, and the in-app cue is skipped when the banner fires. In #62 by @emircan-sahin.
- Windows is a supported desktop target. Terminals, agent CLIs, and the rest of the macOS/Linux feature set run there, the window uses Tauri Acrylic in place of macOS vibrancy, and releases include an x86_64 NSIS installer. In #46.

### Changed

- Completed agent work folds into a concise summary in the transcript, keeping the prompt and final answer prominent. Expand the summary to inspect the reasoning and tool activity behind it.
- Unified diff code, line numbers, and hunk headers are vertically centered within their rows. In #72 by @tcmarkfeld.

### Fixed

- Archiving or deleting an open conversation closes its related workspace panes, safely stops in-progress work, preserves the latest output when archiving, and cannot be undone by a queued background save. Unrelated tabs and files remain open. In #70.
- The sole blank workspace tab no longer shows a close control. Closing while an auxiliary pane is focused closes that pane without removing the blank tab.
- Composer highlights for commands and mentions stay aligned when editing moves the textarea's scroll position.

## [0.1.34] - 2026-09-05

### Added

- Navigate sessions with Shift+Command/Ctrl+Up or Down and projects with Shift+Command/Ctrl+Left or Right. The shortcuts follow the visible sidebar order and also work from an empty composer. In #47 by @MisterWanted.
- Session cards show an Archive or Unarchive action on hover and keyboard focus.
- OMP's native commands and custom workflows appear in the `/` picker, with descriptions and argument hints. Commands run through OMP with their arguments intact, and workflow dialogs support choosing options and entering text. Gespan keeps `/plan` and `/compact`; use `/omp:plan` and `/omp:compact` for OMP's versions.
- The `@` file picker supports files and folders whose paths contain spaces and refreshes when the workspace changes, so newly created paths appear without restarting Gespan. Unsafe control and bidirectional formatting characters are excluded from mention tokens. In #67 by @elanchezhiyanr.

### Fixed

- Opening a file from the explorer preserves the unfinished composer draft. In #76 by @kartava.
- Pi extension status and notification labels no longer expose raw ANSI styling codes; interactive option values remain unchanged.
- OMP commands that finish locally display their output and release the composer without waiting for an agent turn. Command inventory updates refresh the active session's picker, and ongoing OMP workflows no longer finish early on a nonterminal agent event. In #73.

## [0.1.33] - 2026-09-04

### Added

- Selecting Astra in the composer celebrates it with a pane-wide solar animation: champagne-gold meteors, star glints, a glowing sun, and orbiting rings. The effect replays on every selection, fades out automatically, and respects reduced-motion preferences.
- Diff reviews can be annotated line by line in both Unified and Editor views. Use the comment action on a changed line to write a note and add its file, line number, and code context to the active composer; collect multiple comments and send them to the agent in one prompt.
- Compact session context manually with `/compact` or the context meter on supported agent harnesses.

### Fixed

- Agent markdown supports mixed right-to-left and left-to-right text while keeping code and Mermaid blocks left-to-right.
- Popover glass backgrounds stay stable during opening and closing animations.

## [0.1.32] - 2026-09-04

### Added

- Plan mode is available from the composer’s + menu or with `/plan`. Supported agents produce a reviewable Plan card instead of starting implementation; open it to inspect or edit the full markdown, then approve the exact plan with Build.
- The Plan card and expanded markdown view have a split Build button. Use its model picker to implement the approved plan with another model or agent harness; cross-harness builds carry the session context through the existing handoff flow.
- Settings → General → Follow-up behavior can queue prompts sent during an active turn and dispatch them in order when the agent finishes. Queued prompts can be edited, removed, or sent immediately with Steer; interrupting a turn pauses the queue until you resume it. In #56 by @tcmarkfeld.
- Grok Build accepts image attachments in prompts.
- Live task lists from supported agent harnesses appear as a separate Tasks card with per-item status and a completion count, while provider-internal todo calls stay out of the activity feed. Partial task updates preserve the full checklist and its labels, and stopping a turn resets unfinished spinners. Task progress is saved in session history, searchable, and included in handoffs and second opinions.
- Session checkpoint Review opens a read-only unified diff of the exact before-and-after changes made by that session, with session-scoped file and line counts.

### Changed

- Diff reviews load files concurrently, prioritize the focused file, and render large changes progressively. Embedded pull request diffs use collapsible file cards, and large patches are no longer silently capped at 2,000 rendered lines.
- Sync Changes starts its pull and push without a separate push confirmation.
- The composer hides its internal scrollbar, and a disabled attachment button names the active harness that does not support attachments.
- Pull request CI cancels superseded runs while main-branch and other non-PR runs remain independent. In #57 by @tcmarkfeld.
- The README uses a higher-resolution application screenshot.

### Fixed

- Cursor background subagents stay visibly active until their result is delivered instead of making the session look stalled. In #61 by @D3nnis72.
- Session Undo preserves changes that existed before the agent turn and is disabled when another running session or a later edit makes restoration unsafe. Checkpoint operations are serialized so overlapping review, keep, and undo actions cannot race.
- Vertical wheel gestures over a horizontally scrollable unified diff code pane continue scrolling the surrounding review.
- Reordering the visible tabs for one project no longer moves hidden tabs belonging to other projects.
- Copying a code block no longer adds its final newline to the clipboard.
- ⌘W / Ctrl+W closes the active workspace tab or pane when the project terminal has focus instead of closing a terminal from the project-wide dock.
- The close button remains available on the last workspace tab.

## [0.1.31] - 2026-09-03

### Added

- Changes: a git graph under the working tree (swimlanes, merge arcs, HEAD ring). Click a commit for a read-only unified diff of that revision. The list is HEAD, its upstream, and the default branch — the newest 200 commits, not stashes or unmerged local branches. Drag the sash to resize; the Graph header collapses the pane.
- Opening an image file shows a viewer with zoom, dimensions, and file size instead of the text editor. The view reloads when the file changes.
- Inbox issue and pull request markdown shows GitHub and Linear images and videos inline.
- Changes: discard every unstaged file from the section header, with a native confirm.
- File → New Tab (`⌘T` / `Ctrl+T`), Inbox in the app menu, and a copy control on agent markdown code blocks. In #54 by @tcmarkfeld.
- Transcript turn status names the model and shows the harness icon while a turn is working, waiting, or done.

### Fixed

- Unified diff: every added or deleted line in a hunk can be staged, not only the first. The line-number gutter stays put while the code scrolls sideways, and the per-line stage control appears on hover.
- Closing other tabs with unsaved files uses a native confirm. `window.confirm` was swallowed when a macOS menu accelerator fired, so Close Other Tabs skipped the discard prompt. In #54 by @tcmarkfeld.

## [0.1.30] - 2026-09-02

### Added

- Settings → General → Diff view: Editor or Unified. Unified stacks every working-tree change in one **Changes** tab — GitHub-style review, editor syntax colours, sticky file headers and line numbers, and a single horizontal scroll that stops at the end of the line. Editor keeps the previous per-file working-tree tabs.

### Fixed

- Escape stops the in-flight agent turn you are focused on. Modals, pickers, search, and the editor still consume Escape first, and a terminal still uses Ctrl+C — Escape is not a PTY interrupt. In #44 by @MisterWanted.

## [0.1.29] - 2026-09-02

### Added

- Inbox rows show whether an issue or pull request is open, draft, merged, or closed. The icon changes with the status (not only the colour), and the detail header uses the same marks, so closed items are no longer the same grey as drafts. In #49 by @emircan-sahin.

### Changed

- Classic layout and the zen-mode toggle are gone. The workspace is always the project rail plus scoped tabs, and the transcript always folds tool work into phases above the final answer.
- Session folder menus show the same saturation picker as project colors, and the picker stays open.
- Agent and Task tools read as subagent work in the transcript — "Running a subagent" while they run — instead of a generic tool row. Codex nested-agent activity shows up the same way.

### Fixed

- Claude's AskUserQuestion (and the same clarifying-question flow on Cursor, Grok, and OpenCode) now opens a form above the composer. Questions come one at a time — answer or skip, then the next — instead of an Allow/Deny prompt that silently chose the first option.
- Agent CLIs no longer leak after a quit or a crash. `cursor-agent` survived as orphaned `node` processes because quit sent SIGTERM and exited before the delayed SIGKILL could land. Quit now waits for those trees to die, and the next launch reaps leftover agent processes from a previous run. Terminals close with the app; programs you started from a terminal are left alone.
- A Claude turn no longer looks finished while a background subagent is still running. Completion waits until those tasks settle.
- Clearing Merged or Closed on the inbox filter no longer snaps the list back to open items a moment later. An unfiltered inbox also fetches a longer page so open work is not crowded out by closed history. In #49 by @emircan-sahin.

## [0.1.28] - 2026-09-01

### Added

- Sidebar: group sessions into folders. Folders sit above pinned chats. Right-click a session to create a folder or add it to one, drag a session onto another to make a folder, or drag into an existing folder. Drag folders to reorder them. An open folder has a New session button that starts a chat in that folder.

### Changed

- Claude Code models are fetched from the CLI instead of a hardcoded list, so the picker matches what your install and account can run.

## [0.1.27] - 2026-09-01

### Changed

- Opening a project is faster. Session cards no longer compute +N/−N diffs on first paint, and the sidebar mounts a page of chats then loads more as you scroll.
- Session history is on the rail when the window appears. Recently opened chats stay cached so clicking a card paints without waiting on disk.

### Fixed

- Switching tabs keeps the transcript where you left it — the turn you were reading and the scroll position.
- Title bar tabs and window controls use the arrow pointer instead of a grab cursor.

## [0.1.26] - 2026-09-01

### Changed

- After an in-app update, a card on the project rail above Check for updates names the version. Click it for a What's new modal with the changelog. Settings → General still has What's new.

### Fixed

- A busy terminal could freeze the window. Output is batched before it reaches the UI, hidden windows skip extra work, and a killed agent cannot keep spawning.
- Installed Claude Code plugin skills now show up in the skill list. In #43.

## [0.1.25] - 2026-09-01

### Added

- Inbox: comment on GitHub pull requests and issues, and on Linear issues, from the detail pane. Reply stays in a GitHub review thread or Linear comment thread.
- Check for Updates lives in the app menu — next to Settings on macOS and in the File menu elsewhere — so you can check anytime; Settings → General has it too.
- Sidebar: pin a session from the context menu to keep it at the top until you unpin it.
- Settings → General: Empty session games. Turn it off to hide pac-man and snake from the empty pane. On by default.
- GitHub Releases ship a `.deb` and an AppImage for Linux (x86_64).

### Changed

- Second opinion uses overlapping chat bubbles instead of a fork/split glyph, so it no longer looks like branching a chat.

- The empty-session grid now slides between pac-man and snake on its own. Pac-man is chased by four project mascots through a maze that runs edge to edge; snake still hunts pellets and provider logos. Hover pauses the slider, the dots jump to a game, and take control plays whichever is on screen — three lives on pac-man, the same low/mid/hard speeds on both. The grid's random cell flicker is gone.

- Launch holds the logo until the restored workspace is ready, then fades to that first paint. The window stays up through the Dock bounce so the mark is visible instead of a blank or shifting chrome.

### Fixed

- Reloading a file keeps the editor's scroll position and selection instead of swapping the whole document. Find and replace run in the visible editor, not a hidden tab.

## [0.1.24] - 2026-09-01

### Added

- Handoff: a card-exchange icon next to Copy and Second opinion on a finished turn opens another provider in a split pane. A composer card holds the recap so you can add context before sending. The original session keeps its model.
- Status bar: when a terminal is running a command (a dev server, tests, …) a chip on the right shows three orange bars lighting in sequence, plus the process name. Click it to show or hide that terminal.

### Changed

- Zen tool-call rows no longer show a spinning dashed ring on the right while a step is running.

### Fixed

- Launch is one frame: the window stays hidden and opaque until the splash logo is painted, then glass turns on as that overlay dissolves. The empty-session grid fades in.

## [0.1.23] - 2026-08-31

### Added

- After an in-app update, Gespan shows a notification with a **What's new** action. It opens the bundled notes in a read-only tab only when requested. The notes remain available under Settings → General → About.
- Inbox pull request and issue details load the conversation (comments, reviews, and review threads) in the background, so the description still appears first.
- Grok Build joins the provider list. Install it with `curl -fsSL https://x.ai/cli/install.sh | bash` and run `grok login` (or set `XAI_API_KEY`). Gespan runs `grok agent stdio` like the other ACP harnesses: live turns, supervised approvals, model catalog, reasoning effort, context usage, skills from `.grok/skills`, and titles / commit / PR text.
- Search sits next to Inbox and Notes in the sidebar project picker, with the same ⌘K / Ctrl+K hint.

## [0.1.22] - 2026-08-31

### Added

- Settings → Appearance: System theme. The picker was Dark and Light only, so the app never followed the OS. System tracks the appearance while Gespan is open; Dark stays the default, so existing installs do not flip. In #36 by @emircan-sahin.
- Search, Inbox, and Notes show Back and a sidebar toggle in the title bar when the project rail is closed, so you can get the rail back without leaving the overlay.

### Changed

- Deck layout: the project picker — label, logo or mascot, and switcher — lives in the sidebar header instead of the title bar. Inbox and Notes actions move there too when a project is open. The title bar picker remains only when Deck has no project.
- Live zen tool calls stay in a short autoscrolling window. A long research run no longer grows the transcript without bound; the open phase stays pinned to the newest step, then expands again when you reopen the group after the turn settles.
- Successful tool calls no longer show a checkmark. Failed and rejected rows stay marked, in red.
- Working-agent titles on the project rail are plain text instead of a shimmer, and idle status is muted.

### Fixed

- Drag the window from any empty spot in the header — title bar, sidebar, project rail, and the Inbox, Notes, Search, and Settings rows. Labels and gaps were dead zones, and a double click highlighted tab text instead of maximizing. In #37 by @emircan-sahin.
- Deleting a session in Deck stays on that project: a sibling tab opens if one exists, otherwise the emptied tab is replaced instead of jumping to another project's tab.
- Deck title bar tabs fill the available width instead of growing to a fixed size, and labels stay 13px until the tab is wide enough for the meta text.

## [0.1.21] - 2026-08-30

### Added

- Working agents on the project rail. When two or more chats are in flight — including parked ones from other projects — a card above Check for updates lists them so you can jump across. Finished turns stay until you open that session. Settings → General has a Working agents toggle (on by default) to hide the card.

## [0.1.20] - 2026-08-30

### Added

- Pi sessions load skills from Pi itself instead of scanning skill folders. The slash picker lists `/skill:name` the way Pi expects, and typing that prefix still finds the row. In #35 by @kinsomicrote.
- Settings → General: Anchor prompts to top. When you send, the new prompt sits at the top of the transcript and the reply grows into the space below. Off keeps the classic layout, with the latest message on the composer.
- Line numbers in the notes markdown source editor.

### Changed

- Shell tool rows that are really a read, search, or listing (`cat`, `grep`, `ls`, and similar) now show as `Read path`, `Find query`, or `List path` instead of the raw command.
- Icons across the chrome and transcript use a single stroke catalog. Fold/unfold marks are stroke-only so they match the rest of the set.

## [0.1.19] - 2026-08-30

### Added

- Notes: a markdown notebook on the project rail. Save a finished turn from the transcript, write your own, then mention it later with `@note` or add it to chat — the note shows as a card, the same way Inbox issues do. Settings → General has a Notes toggle (on by default) to hide it from the UI.
- Claude Code hooks now run. Gespan used to launch the CLI with `disableAllHooks`, so every hook in your `settings.json` — command rewrites, blocks, notifications — was silently skipped. Settings → General has a "Claude Code hooks" toggle (on by default) to turn them back off if one misbehaves. Gespan's own helper spawns, like title generation, stay hook-free. In #25.

### Changed

- Zen mode no longer ticks through one tool at a time. Related tool calls fold under the line the agent wrote to introduce them — a phase that stays open while it runs and collapses to a labelled header once the agent moves on, leaving an outline above the final answer. Click any group to read it back.
- The usage footer only shows on a session, and only polls the provider that session is using. Search, Inbox, and Settings hide it.
- Non-git folders keep the branch picker in the composer toolbar, labelled "No repo", so the bar does not jump when you open a plain directory.
- Title bar tabs are rounded pills without dividers. The project rail's search field and project cards share a fixed height.
- `#` headings are coloured in the notes editor and in markdown source preview.

### Fixed

- A permission prompt that a `PermissionRequest` hook resolves before you do is no longer labelled "Rejected" in the transcript.

## [0.1.18] - 2026-08-29

### Added

- Sounds in Settings → General: a short cue when a turn finishes, when a new inbox item lights the project-rail dot, or when an update is available. Switches click, and Copy on a finished turn plays a scan. Off mutes every cue.

### Fixed

- Skill tool rows only said `Skill`. They now show `Skill /name`, the same way reads show the file. In #32.
- Shell tool rows only showed the tool name (`bash` / `Bash`) for Claude, Pi, and some other providers, so you could not see or cancel the command that was about to run. The activity ticker now shows the command itself, matching Codex. In #32.
- The `@` mention picker in the composer only offered files, so you could not point the agent at a folder. Directories from the project tree are selectable now. In #34.
- Codex turns looked finished while the agent was still working: “Worked for” froze and the composer stop button went back to send, even though tools and text kept arriving. The turn now stays live until Codex actually completes it.

## [0.1.17] - 2026-08-29

### Added

- Second opinion: the scale icon next to Copy on a finished turn sends that work to another provider in a split pane. Hover a provider to pick its model. The reviewing session shows a compact card instead of the review prompt.

### Changed

- Provider CLIs stay warm for five minutes after a turn so follow-ups stay instant, then park. Title/commit one-shots no longer leave a second process running. The usage footer only polls Claude/Codex when a session in this window actually uses them.

### Fixed

- `npm run set-version` left `package-lock.json` behind, so the lockfile still called itself 0.1.0 sixteen releases on. The script now updates both of the version fields it carries, and the lockfile is back in sync.
- Closing a tab in Deck keeps the active tab in the current project when another tab from that project is open. In #22 by @kinsomicrote.
- Closing the last tab of a project in Deck no longer jumps to another project. Command+W stays where you are; Classic layout still flows across mixed-project tabs.
- Unused provider CLIs no longer start at launch. Catalog probes run only for harnesses in the restored workspace, or when you open that provider in the model picker. Pi/omp probes skip extensions so a leftover `pi` process cannot sit at ~1GB while you work in Codex or Claude. Diagnosed in #19.
- A Pi or omp turn that fails now reports why. Pi puts the failure on the assistant message (`stopReason: "error"`) instead of an error frame, so an expired provider token ended empty and looked like the agent ignoring you. In #23 by @emircan-sahin.
- The context meter stayed at zero for a Pi or omp turn. Usage lives on the assistant message (and the streaming partial), not the top of the frame. In #23 by @emircan-sahin.

## [0.1.16] - 2026-08-28

### Added

- Toggle zen mode with `⌘⌥Z` (`Ctrl+Alt+Z` on Windows and Linux).

### Changed

- Zen mode improvements.
- Finished turns show the time they completed next to the copy button.

### Fixed

- Full-width transcript layout: a user prompt no longer sits flush against the tool call under it.

## [0.1.15] - 2026-08-28

### Changed

- Sidebar tabs read as rounded segments inset from the row rather than full-height boxes with dividers: Sessions, Explorer, and Changes in both layouts, and the inbox's GitHub and Linear tabs.
- The classic sidebar's project header no longer floats over the session list, and the Explorer's toolbar and root folder row stay pinned while the tree scrolls under them.

### Fixed

- Zen mode: expanding a settled turn's toolchain no longer folds it again when the turn's earlier tool calls were already open. The summary and the `+N previous` disclosure now track their own state.

## [0.1.14] - 2026-08-28

### Added

- Zen mode in Settings → General quiets a noisy transcript. While a turn runs, edits collapse into the same one-line activity list as reads and searches instead of stacking full diff cards; once the turn settles the whole toolchain folds behind a single `12 tool calls · 4 files edited` line, leaving the agent's closing answer. Edits waiting on approval still show their diff, since you cannot judge a change you cannot see. Off by default.
- Transcript layout in Settings → General: Full width keeps user prompts as a spanning card, Chat aligns them to the right with a max width.
- Copy button on completed agent turns, copying the assistant prose and any plan as Markdown.
- Inbox pull requests have Summary and Code tabs, with the `gh`-backed diff rendered as highlighted file changes (large diffs are truncated).
- Inbox shows a dot on the project rail and on cards for items that are new or updated since you last looked.

### Changed

- Edit rows read as `Edit src/lib/appearance.ts` with a file-type icon and a clickable path, matching how reads and searches already render.
- Inbox authors and assignees show avatars from GitHub and Linear, falling back to initials.
- Inbox author moved into the detail metadata row alongside assignees and time, instead of repeating in the body.
- New workspaces default to the Deck sidebar layout.

### Fixed

- Streamed Markdown keeps headings, blank lines, tables, and repeated characters. Completed Claude/Codex snapshots no longer paste the same reply twice. Diagnosed in #15 by @kinsomicrote.

## [0.1.13] - 2026-08-27

### Added

- Show in picker in Settings → Providers: hide an installed provider from the model picker without removing it from Settings.

### Changed

- The model picker only shows providers whose CLI is installed. Uninstalled harnesses stay listed in Settings → Providers.

### Fixed

- Claude usage in the footer refreshes OAuth tokens before they expire and retries on 401, so the chip stays signed in. Failed sign-in shows expired instead of a generic error.
- GitHub inbox and `gh` subprocesses work when Gespan is launched from Finder, by resolving the CLI through the login-shell PATH the same way harnesses do.

## [0.1.12] - 2026-08-27

### Added

- Inbox: assigned GitHub issues and pull requests from `gh`, plus Linear issues after you paste a personal API key in Settings → General. Start an issue in a local project; pull requests open on GitHub instead of starting a session from an untrusted branch. Linear Start includes the issue description, since agents cannot fetch Linear pages.
- Starting from Inbox shows a Linear or GitHub card above the composer — logo, identifier, title, team or repo — instead of pasting the issue into the textarea. Send still includes the issue for the agent; you can add a note or dismiss the card.
- Claude and Codex plan usage (5-hour and weekly) shows in a footer under the main pane: percent used and time until reset. If a provider isn't installed or signed in, the chip says not connected and isn't polled again until you refresh or relaunch.
- While a turn is running, the project's pixel mascot patrols the composer (or the changes bar), hops the jump-to-latest control, and occasionally grabs a coin. Turn it off in Settings → General.

### Fixed

- Inbox still lists the other source when GitHub or Linear fails, with the error on that tab instead of a blank inbox.
- Linear team hiding and status filters apply to the active tab, and Start errors show in the issue detail pane.

### Security

- Linear personal API keys stay on this Mac: written to the app data folder (`~/Library/Application Support/dev.gespan.desktop/linear-token`) with owner-only permissions (`0600`). They are sent only to Linear's API to list and read issues, never to Gespan servers, and never placed in the agent prompt. Disconnect deletes the file. GitHub uses the `gh` login already on the machine; Gespan does not store a GitHub token.

## [0.1.11] - 2026-08-27

### Added

- Select text in a finished agent response and choose **Add to chat** to quote that excerpt in the same session's composer.
- Projects with no conversations yet show an empty sessions state instead of a blank list.
- Switching or creating a branch prompts to stash or commit when checkout would overwrite local changes.

### Changed

- Branch picker stays put with a loading skeleton while git lookup settles.
- Session history is cached across projects and refreshed in the background, so switching back is instant.
- Startup is lighter: Material icons and Mermaid load on demand, and git, harness, and model probes are cached.

### Fixed

- Switching projects no longer flashes a loading spinner over the session list.

## [0.1.10] - 2026-08-26

### Added

- omp ([oh-my-pi](https://omp.sh)) joins the provider list. Install it with `curl -fsSL https://omp.sh/install | sh` and log in, and Gespan runs it like any other harness: live turns, steering, approvals, model catalog, and skills from `.omp/skills`.
- Check for updates in the classic sidebar footer.

### Changed

- Pi and omp share one adapter core. omp is a fork of Pi and speaks the same `--mode rpc` protocol, so both run on the same code path instead of two copies that drift apart.
- Classic layout opens the full settings page with `⌘,` instead of the appearance popover in the title bar. Section navigation lives in the sidebar while settings are open, and Settings sits at the bottom next to Check for updates.
- Deck layout shows Settings and Check for updates in the sidebar footer when the project rail is collapsed.
- Composer branch picker creates and checks out a branch in this folder.

### Fixed

- Deck layout no longer duplicates Settings and Check for updates when the project rail is open, or shows a title bar settings button while a project is selected.

## [0.1.8] - 2026-08-26

### Added

- Project rail context menu: Archive takes a project off the rail and keeps its conversations; Delete asks first, then also removes saved chats. Archived projects show up in Settings → Archive, where you can restore them to the rail or delete them. The folder on disk is left alone either way.
- Session branches: switching or creating a branch in a session checks it out in a git worktree, so the project's HEAD stays put. Sidebar changes and diffs follow that session's working copy, and the branch comes back when you restore the session.
- Per-provider default models in Settings → Providers. The model beside each provider is what new conversations use when that provider is selected.

### Changed

- Global search placeholder reads “Search everything…”, with tighter scope buttons and a clearer hover state on unselected scopes.
- Delete project confirmation states that all project conversations will be removed, with a separate count when saved conversations exist.

### Fixed

- Wide code blocks in the transcript scroll horizontally instead of clipping.

## [0.1.7] - 2026-08-26

### Added

- Deck layout: a second window layout, opt-in and off by default. Switch between Classic and Deck under Layout in the appearance menu. Deck puts a project rail down the left edge with every project you have opened, and scopes the title-bar tabs to the selected project instead of mixing all of them together. `⌘B` shows and hides the rail.
- Project rail cards show live state: an animated pixel mascot per project, a spinner and a shimmering name while a turn is running, and `+n -n` for uncommitted changes. Pick a different mascot for a project from its context menu.
- Project terminal dock (deck layout): terminals belong to the project rather than to one tab, and dock to the top, left, right, or bottom edge. `⌘J` hides and shows the dock, and the layout survives tab switches and restarts.
- Changes is a sidebar tab in deck layout, next to Sessions and Explorer, with the working-tree diff stats on the tab itself.
- Global search with `⌘K`: one field across files, projects, and past conversations, including the text of messages inside them.
- Settings page with `⌘,`: general, appearance, keybindings, providers, and archived sessions in one place.
- Sessions can start without a project in deck layout. The session opens with a project picker and you choose the folder when you are ready.
- Projects can be removed from the rail, with an option to also delete their saved chats and appearance settings. The folder on disk is left alone either way.
- Session archive: right-click a session in the sidebar to archive or unarchive it. Archived sessions are hidden by default and stay archived across restarts.
- Session sidebar filters: filter by provider, status (working, needs approval, done), and time (today, last 7 days, last 30 days). Toggle archived sessions from the filter menu. Filter choices persist across restarts.

Thanks [@Queaxtra](https://github.com/Queaxtra) for the filter and archive ideas.

### Changed

- A paused turn shows “Waiting for approval” in place of the timer instead of dropping the row, so the transcript no longer shifts while you decide.
- The changes view can be opened from the file tree header as well as the title bar. The title-bar control shows a diff icon when there are no uncommitted changes yet, and the close button was removed from the changes pane — use either toggle to show or hide it.
- Composer placeholder mentions `@` for file references.

## [0.1.6] - 2026-08-25

### Added

- Handoff: switching providers mid-session continues the chat on the next send. The new message goes to the incoming provider with a short recap of what happened and any files this chat edited. The divider shows a spinner and “Preparing a handoff” until that provider starts, then its logo and name.

### Fixed

- Read and Find rows show the file or search query next to the verb, instead of a bare Read/Find. Every provider uses the same nested-arg extraction; Cursor also recovers Glob/Grep from its session store when ACP sends empty input.
- Provider CLIs installed through a Node version manager (nvm, fnm, mise, Volta) no longer show as unavailable when Gespan is launched from Finder. Detection reads PATH from an interactive login shell, so anything set up in `.zshrc` is found, and a disabled provider now says its CLI was not found instead of implying it needs to be authenticated.
- Codex works when only the Codex desktop app is installed. Gespan falls back to the CLI bundled inside `Codex.app` when no standalone `codex` is on PATH, preferring a real install whenever one exists.

## [0.1.5] - 2026-08-23

### Fixed

- Updater archives now use immutable, versioned URLs so Cloudflare cannot pair a cached previous release with the latest signature.

## [0.1.4] - 2026-08-23

### Added

- Project files now show their Git status with color in the file tree.

### Fixed

- fx sessions no longer stall after the first turn or when starting another session; fast ACP responses are registered before they can be delivered, and failed transports are recycled cleanly.
- fx now exposes the model selected by its TUI even when `fx models --json` omits it, including GLM 5.2.
- fx tool activity shows useful file, search, command, output, and failure details instead of empty or misleading rows.
- Finder-launched builds pass the user environment and available Gateway credentials to fx instead of hanging on an invisible Keychain prompt.
- The access-mode control is hidden for fx because fx always runs in its automatic mode.

## [0.1.3] - 2026-08-23

### Added

- fx as a harness: if `fx` is installed and logged in, it shows up next to Claude Code, Codex, Cursor, OpenCode, and Pi. Live sessions spawn `fx acp` and talk Agent Client Protocol. fx does not accept image or audio attachments, so the attach button is disabled with a tooltip. Follow-up messages while a turn is running are not steered - wait for the turn to finish.
- Model picker shortcuts: `⌘.` (`Ctrl+.`) opens or closes it, and left/right arrows move between provider tabs.

### Fixed

- Closing a title-bar tab no longer flashes the sidebar session list. The cards stay on screen while history refreshes instead of disappearing and popping back.
- Git diff gutter and the Changes sidebar update live when files are modified externally, including after discarding a change, without closing and reopening the tab.
- The title-bar `+n -n` badge clears when the Changes sidebar shows no uncommitted files, instead of keeping stale addition/deletion counts.
- Launch no longer flashes a fully clear window: the boot splash uses the same `background-base` / glass tint as the loaded app.

## [0.1.2] - 2026-08-22

### Added

- Editor diff hunks show a centered gutter pill with revert and stage. Plus stages that hunk (or the selected lines) so you can commit some changes and leave the rest unstaged.
- Pi Coding Agent as a harness: if `pi` is installed, it shows up next to Claude Code, Codex, Cursor, and OpenCode. Live sessions spawn `pi --mode rpc` with the user's existing config and extensions loaded, so globally installed Pi packages (todos, subagents, custom tools) still run. Project-local `.pi` resources follow Pi's saved trust file. TUI-only widgets do not appear in Gespan; extension confirm/select dialogs use the existing approval UI. Gespan's runtime-mode control does not gate Pi tools - Pi has no native permission prompts.
- Closing the window no longer kills a running chat: Gespan hides instead, and reopening the app brings the same window back mid-turn.
- Quit (⌘Q) asks first if chats are still running, then restores those sessions the next time you open the app and continues the turn.
- Reopening the app restores the last window: tabs, splits, and open file or terminal panes, instead of always starting on a blank homepage.

### Fixed

- Quitting during a later turn still resumes: a previous interrupt note no longer blocks Continue on the next quit.
- Opening a file scrolls its tab into view when the pane's tab strip overflows.
- Editor syntax lint no longer underlines valid TypeScript (arrow type predicates, typed `catch`, JSX comments, `typeof import()`) or Tailwind `@source` rules. Rust files are still highlighted but are not linted - the highlighter grammar was marking real code as errors.

## [0.1.1] - 2026-08-21

### Added

- Light mode: toggle Dark/Light in the appearance panel. Terminal, editor, markdown (including Mermaid), and sidebar all follow the scheme; preference persists across restarts.
- Editor syntax linting for supported source files (JavaScript, TypeScript, JSON, CSS, HTML, Rust, and Python): lightweight diagnostics straight from the Lezer parse tree, with wavy red underlines and hover tooltips. Catches unclosed brackets, stray quotes, and other typo-class mistakes - not a type checker or language server.
- File tabs show syntax problems: the label turns red and the tooltip appends a problem count.
- Context meter in the composer: a ring showing how much of the model context window the session is using, with exact token counts on hover. It turns amber at 75% and red at 90%.
- Context usage is read from each CLI rather than estimated, so the window matches whatever model the session actually runs. Claude Code, Codex, and OpenCode report it; Cursor does not expose token usage over ACP, so no meter is shown for Cursor sessions.
- The last context reading is stored with the session, so reopening a closed session shows its meter right away instead of waiting for the next turn.
- Tab back/forward, like a browser: ⌘[ and ⌘] walk the tabs you actually visited, not the order they sit in the strip. Buttons live in the sidebar header, or in the title bar when the sidebar is closed. View menu: Go Back / Go Forward. Closed tabs drop out of the stack; visiting a different tab after going back clears forward.
- Empty terminal panes grow a tiny snake on the grid. It hunts provider logos and pops a pixel speech bubble when it catches one.

### Fixed

- A tab is removed from its group when its session's project no longer matches the other tabs in that group.

## [0.1.0] - 2026-08-20

First public release. macOS (Apple Silicon) only.

### Added

- Desktop UI for the coding agent CLIs already installed on your machine: Claude Code, Codex, Cursor, and OpenCode. Tabs are sessions, the composer is the input.
- Project file tree, editor with diff view, and full-text search.
- Git surface: staged and unstaged diffs, commit, push, pull, branch switching, and pull request creation.
- Session checkpoints with undo.
- Embedded terminal panes.
- In-app updater.

### Security

- `harness_exec` only runs resolver-produced harness CLIs with a fixed argument allowlist.
- Content Security Policy enabled on the webview. Production CSP excludes the Vite dev server; `devCsp` covers `tauri dev`.
- Agent markdown does not load remote images (`data:` images still work).
- Updater endpoint and minisign public key are injected at release time rather than committed, so forks do not inherit the maintainer's update channel.
- macOS release builds sign with `APPLE_SIGNING_IDENTITY` via a config overlay; the committed default remains ad-hoc `-` for community builds.

[Unreleased]: https://github.com/0xvasanth/gespan/compare/v0.3.6...HEAD
[0.3.6]: https://github.com/0xvasanth/gespan/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/0xvasanth/gespan/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/0xvasanth/gespan/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/0xvasanth/gespan/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/0xvasanth/gespan/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/0xvasanth/gespan/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/0xvasanth/gespan/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/0xvasanth/gespan/compare/v0.1.3...v0.2.0
[0.1.3]: https://github.com/0xvasanth/gespan/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/0xvasanth/gespan/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/0xvasanth/gespan/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/0xvasanth/gespan/compare/v0.0.12...v0.1.0
[0.0.12]: https://github.com/0xvasanth/gespan/compare/v0.0.11...v0.0.12
[0.0.11]: https://github.com/0xvasanth/gespan/compare/v0.0.8...v0.0.11
[0.0.8]: https://github.com/0xvasanth/gespan/compare/v0.0.7...v0.0.8
[0.0.7]: https://github.com/0xvasanth/gespan/compare/v0.0.6...v0.0.7
[0.0.6]: https://github.com/0xvasanth/gespan/compare/v0.0.5...v0.0.6
[0.16.0]: https://github.com/0xvasanth/gespan/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/0xvasanth/gespan/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/0xvasanth/gespan/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/0xvasanth/gespan/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/0xvasanth/gespan/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/0xvasanth/gespan/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/0xvasanth/gespan/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/0xvasanth/gespan/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/0xvasanth/gespan/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/0xvasanth/gespan/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/0xvasanth/gespan/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/0xvasanth/gespan/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/0xvasanth/gespan/compare/v0.4.3...v0.5.0
[0.4.3]: https://github.com/0xvasanth/gespan/compare/v0.4.2...v0.4.3
[0.4.1]: https://github.com/0xvasanth/gespan/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/0xvasanth/gespan/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/0xvasanth/gespan/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/0xvasanth/gespan/compare/v0.1.56...v0.2.0
[0.1.56]: https://github.com/0xvasanth/gespan/compare/v0.1.55...v0.1.56
[0.1.55]: https://github.com/0xvasanth/gespan/compare/v0.1.54...v0.1.55
[0.1.54]: https://github.com/0xvasanth/gespan/compare/v0.1.53...v0.1.54
[0.1.53]: https://github.com/0xvasanth/gespan/compare/v0.1.52...v0.1.53
[0.1.52]: https://github.com/0xvasanth/gespan/compare/v0.1.51...v0.1.52
[0.1.51]: https://github.com/0xvasanth/gespan/compare/v0.1.50...v0.1.51
[0.1.50]: https://github.com/0xvasanth/gespan/compare/v0.1.49...v0.1.50
[0.1.49]: https://github.com/0xvasanth/gespan/compare/v0.1.48...v0.1.49
[0.1.48]: https://github.com/0xvasanth/gespan/compare/v0.1.47...v0.1.48
[0.1.47]: https://github.com/0xvasanth/gespan/compare/v0.1.46...v0.1.47
[0.1.46]: https://github.com/0xvasanth/gespan/compare/v0.1.45...v0.1.46
[0.1.45]: https://github.com/0xvasanth/gespan/compare/v0.1.44...v0.1.45
[0.1.44]: https://github.com/0xvasanth/gespan/compare/v0.1.43...v0.1.44
[0.1.43]: https://github.com/0xvasanth/gespan/compare/v0.1.42...v0.1.43
[0.1.42]: https://github.com/0xvasanth/gespan/compare/v0.1.41...v0.1.42
[0.1.41]: https://github.com/0xvasanth/gespan/compare/v0.1.40...v0.1.41
[0.1.40]: https://github.com/0xvasanth/gespan/compare/v0.1.39...v0.1.40
[0.1.39]: https://github.com/0xvasanth/gespan/compare/v0.1.38...v0.1.39
[0.1.38]: https://github.com/0xvasanth/gespan/compare/v0.1.37...v0.1.38
[0.1.37]: https://github.com/0xvasanth/gespan/compare/v0.1.36...v0.1.37
[0.1.36]: https://github.com/0xvasanth/gespan/compare/v0.1.35...v0.1.36
[0.1.35]: https://github.com/0xvasanth/gespan/compare/v0.1.34...v0.1.35
[0.1.34]: https://github.com/0xvasanth/gespan/compare/v0.1.33...v0.1.34
[0.1.33]: https://github.com/0xvasanth/gespan/compare/v0.1.32...v0.1.33
[0.1.32]: https://github.com/0xvasanth/gespan/compare/v0.1.31...v0.1.32
[0.1.31]: https://github.com/0xvasanth/gespan/compare/v0.1.30...v0.1.31
[0.1.30]: https://github.com/0xvasanth/gespan/compare/v0.1.29...v0.1.30
[0.1.29]: https://github.com/0xvasanth/gespan/compare/v0.1.28...v0.1.29
[0.1.28]: https://github.com/0xvasanth/gespan/compare/v0.1.27...v0.1.28
[0.1.27]: https://github.com/0xvasanth/gespan/compare/v0.1.26...v0.1.27
[0.1.26]: https://github.com/0xvasanth/gespan/compare/v0.1.25...v0.1.26
[0.1.25]: https://github.com/0xvasanth/gespan/compare/v0.1.24...v0.1.25
[0.1.24]: https://github.com/0xvasanth/gespan/compare/v0.1.23...v0.1.24
[0.1.23]: https://github.com/0xvasanth/gespan/compare/v0.1.22...v0.1.23
[0.1.22]: https://github.com/0xvasanth/gespan/compare/v0.1.21...v0.1.22
[0.1.21]: https://github.com/0xvasanth/gespan/compare/v0.1.20...v0.1.21
[0.1.20]: https://github.com/0xvasanth/gespan/compare/v0.1.19...v0.1.20
[0.1.19]: https://github.com/0xvasanth/gespan/compare/v0.1.18...v0.1.19
[0.1.18]: https://github.com/0xvasanth/gespan/compare/v0.1.17...v0.1.18
[0.1.17]: https://github.com/0xvasanth/gespan/compare/v0.1.16...v0.1.17
[0.1.16]: https://github.com/0xvasanth/gespan/compare/v0.1.15...v0.1.16
[0.1.15]: https://github.com/0xvasanth/gespan/compare/v0.1.14...v0.1.15
[0.1.14]: https://github.com/0xvasanth/gespan/compare/v0.1.13...v0.1.14
[0.1.13]: https://github.com/0xvasanth/gespan/compare/v0.1.12...v0.1.13
[0.1.12]: https://github.com/0xvasanth/gespan/compare/v0.1.11...v0.1.12
[0.1.11]: https://github.com/0xvasanth/gespan/compare/v0.1.10...v0.1.11
[0.1.10]: https://github.com/0xvasanth/gespan/compare/v0.1.9...v0.1.10
[0.1.9]: https://github.com/0xvasanth/gespan/compare/v0.1.8...v0.1.9
[0.1.8]: https://github.com/0xvasanth/gespan/compare/v0.1.7...v0.1.8
[0.1.7]: https://github.com/0xvasanth/gespan/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/0xvasanth/gespan/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/0xvasanth/gespan/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/0xvasanth/gespan/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/0xvasanth/gespan/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/0xvasanth/gespan/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/0xvasanth/gespan/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/0xvasanth/gespan/releases/tag/v0.1.0
