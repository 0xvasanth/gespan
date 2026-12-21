# Automations and the orchestrator on the host: plan

**Goal:** Rules keep firing, and sessions keep starting, messaging and waiting on
one another, while the laptop is closed. A project on a Gespan Host gets the
same Automations and `sessions_*` tools a local project has, run by the host.

**Status:** Proposal. Nothing here is built. Tracked under #211.

## Where things stand

Everything that decides runs inside the desktop app today:

| Piece | Logic | Who drives it |
| --- | --- | --- |
| Automations | `gespan-core/src/automations.rs` (`claim_due` :1835, `claim_inbox_events` :1980) | `gespan-gpui/src/shell.rs:1232` 30 s `session_clock`; `shell/automation_runs.rs` `poll_automations` :235, `launch_automation` :471 |
| Session launch for a run | none in core | `Shell::launch_automation` reads GPUI state (`sessions`, accounts) and submits through `Conversation::quick_submit` |
| Orchestrator | `gespan-core/src/orchestrator/` (policy, mailbox, roster, tree) | Served by the GPUI Shell (`shell/orchestrator*.rs`) through `orchestrator::bridge` |
| Pilots | `gespan-core/src/pilot*` | `gespan-gpui/src/pilots/mod.rs`, local `Conversation` only |
| Flow runner | `gespan-core/src/flow/runner.rs` | `gespan-gpui/src/flows/host.rs` (GPUI-free) and `shell/flow_runs.rs` |

The host (`host/`, Node) only runs sessions. It has no timer loop, no hook for
"turn settled" (`engine.ts` writes a `settled` event at :835 and nothing
listens), no automation tables, and no `sessions_*` tools: the toolkit is not
mounted for `remote://` turns (`gespan-gpui/src/runtime.rs:1998`) and
`orchestrator_tree.rs:271` refuses a start from another machine.

Remote projects are also blocked by accident in automations: the editor
ignores a remote pick (`gespan-gpui/src/automations.rs:1233`) and
`launch_available` rejects a `remote://` cwd (`automation_runs.rs:1061`).

## Decision: a Rust worker beside the Node host

Run the automation scheduler and the orchestrator in a new headless Rust binary,
`gespan-hostd`, built from `gespan-core` and shipped in the host package. The
Node host keeps owning provider processes; the worker drives them through the
host's own command API.

Why not port the logic to TypeScript:

- Automations alone are about 5,400 lines of Rust with matching, claims and
  dedup rules that took many fixes to get right. Two copies would drift.
- `CLAUDE.md` requires every Gespan table to be a Toasty model. The Node store
  (`host/store.ts`) is raw `node:sqlite`; new tables there would add debt.
- `docs/remote-access.md` already names a "planned Rust daemon/worker" as the
  next step for the host. This is that step, scoped to what needs it.
- `gespan-core` has no GUI dependency and already uses tokio.

Cost: the host package grows by one native binary per target (six targets), and
the release workflow must cross-build and checksum it beside the Node runtime.

## Rules for the whole change

- **A rule runs where its project lives.** A remote project's automations are
  stored and run on its host, never on the laptop. A rule exists in one place,
  so the same event can't run it twice.
- **Desktop and host share code, not state.** The same `automations::Service`
  runs in both; each has its own database.
- **No new raw SQL.** Worker tables are Toasty models with a migration kind.
- **Unattended means Auto.** Host runs use the rule's access mode as local runs
  do. A run that stops on an approval waits for a connected desktop.
- **Nothing replays after a crash.** Same rule as `engine.ts` sends: a run
  interrupted mid-launch is marked interrupted, not started again.

## Phases

Each phase ships on its own and leaves the app working.

### Phase 1: take launching out of the Shell

Move what `Shell::launch_automation` does into core, behind a trait, as
`flows/host.rs` already does for Flows with `SessionDriver`.

- New `gespan-core/src/automations/launch.rs`: `trait RunLauncher` with
  `start_session(LaunchRequest) -> SessionRef`, `queue_on_pilot(...)`,
  `settled(SessionRef) -> Outcome`. `LaunchRequest` carries harness, model,
  model settings, access mode (from `launch_access`), cwd and workspace mode,
  reuse target, work item, and review policy.
- New `automations::Scheduler`: owns the 30 s tick, `recover`, `claim_due`,
  Inbox-event claims and the retry list now kept in the
  `native-automation-inbox-retries` setting. It calls a `RunLauncher` and
  reports outcomes back to `update_run` and `deliver_run`.
- `gespan-gpui` implements `RunLauncher` with today's code and drives the
  `Scheduler` from `session_clock`. Hold keeps pausing it.
- The same split for the orchestrator: a core `SessionsBackend` trait for
  start, message, wait, read, cancel and list, and the policy, mailbox, tree and
  roster checks that live in `shell/orchestrator*.rs` move to core around it.

**Done when:** no behaviour change, and existing automation, orchestrator and
Hold tests pass against the GPUI launcher.

### Phase 2: the host can tell a listener a turn settled

- `engine.ts`: an internal listener on settle (the block at :829-841) and on
  interruption, carrying session id, revision, error, cancelled.
- New RPC `sessions.waitSettled { sessionIds, sinceRevision, timeoutMs }`: a
  long poll, so the worker (and later the desktop) stop polling `sessions.sync`
  for completion.
- A **worker credential**: issued by `cli.ts serve` at startup, held in memory,
  passed to the worker over its stdin, never written to `devices`. It can call
  `commands.dispatch`, `sessions.*` and the new automation RPCs only.

**Done when:** host tests cover settle, interrupt and timeout, and a revoked
desktop device can't reach the worker's methods.

### Phase 3: `gespan-hostd` and automations on the host

- New binary target `gespan-hostd` (in `gespan-core`, or a thin crate on top).
  It opens `~/.gespan-host/gespan.db` through `gespan_core::orm`, with the
  automations kind registered in `orm/kind.rs`, and runs the `Scheduler`.
- Its `RunLauncher` talks to the Node host over loopback with the worker
  credential: `commands.dispatch` with a `create` then a `send`, a fresh
  `commandId` per run step (receipts make retries safe), and
  `sessions.waitSettled` for outcomes.
- `cli.ts serve` spawns and supervises the worker; `service.ts` needs no
  change because the worker lives and dies with the host process. A worker
  crash restarts it with backoff; a crash loop is reported in
  `environment.describe`.
- New RPCs on the host, all forwarded to the worker:
  `automations.list | save | delete | runNow | runs | runOnItem`.
- New capability flag `automations` in `environment.describe`.
- `host/package.mjs` and the release workflow: build `gespan-hostd` for
  `{darwin,linux,win32}-{arm64,x64}` and add it to each archive and checksum.
  macOS builds are signed like the desktop binary.

**Time zones.** Schedules use the machine's local clock today
(`automations.rs:811`). A host in UTC would run "daily 09:00" at the wrong
hour. Add a `time_zone` (IANA name) to time triggers, filled with the
desktop's zone when the rule is saved; missing means local, so existing local
rules don't change.

**Triggers in this phase:** `time` and `github`. GitHub events come from `gh`
on the host, using its own login, as `host/github-inbox.ts` does already;
the worker calls the same `inbox` code in core with `gh` resolved on the host.

**Done when:** a daily rule on a host project fires with the laptop off, its
session shows in the desktop's Sessions list on reconnect, and a GitHub PR
comment rule fires once and only once.

### Phase 4: the desktop edits host rules

- The Automations view lists rules from every connected host beside local
  ones, marked with the machine as projects are. The editor accepts a remote
  project (remove the no-op at `automations.rs:1233`) and saves through
  `automations.save` on that host.
- Run history comes from `automations.runs`. Review drafts left by host runs
  are listed but submitted from the host (`gh` there).
- A host without the `automations` capability shows "Update Host to run
  automations on this machine", with the existing **Update Host** action.
- Review quick setup (`review_setup.rs` `Readiness::Remote`) is enabled once the
  host has the capability.

### Phase 5: other trackers on the host

Linear, Jira, GitLab, Azure DevOps and Plane keep their tokens in the OS keychain
(`tracker-secrets`), tied to the desktop. A headless Linux host usually has no
Secret Service.

- Per tracker, an explicit **Allow this machine to read <tracker>** in the host's
  Settings. It sends that one token to the host, which stores it in
  `~/.gespan-host/trackers/` (0600 on Unix, the existing ACL helper on Windows).
  The host never sends a token back.
- `tracker-secrets` gains a file backend the worker uses; the desktop keeps the
  keychain.
- Revoking the desktop's device doesn't remove tracker tokens; **Remove tracker
  access** in the host's Settings does.

### Phase 6: the orchestrator for host sessions

- The worker runs an `mcp-hub` endpoint on the host's loopback with the
  `SESSIONS` toolkit, one bearer token per session, as the desktop does.
- The Node engine passes that endpoint to providers that mount MCP servers
  reusing what the desktop does for local turns. The host has no Gespan MCP
  wiring today, so this is new work per provider adapter.
- The worker implements `SessionsBackend` against the host engine. Roster,
  tree and mailbox state move into the worker's Toasty database. The limits
  are unchanged: depth 2, 5 live children, 4 hops, 10 agent turns an hour, a
  child never gets more access than its parent.
- Remove the refusals that become wrong: `runtime.rs:1998` mounts the toolkit
  for host sessions when the host has the `sessions.orchestrate` capability;
  `orchestrator_tree.rs:271` stays for laptop-to-host starts until Phase 7.

**Done when:** a host session starts two children in worktrees on the same
host, waits on them and reads their reports, with the laptop off.

### Phase 7: one host starting work on another

This is the "decision on machine A moves work to machine B" case.

- Pair hosts the way desktops pair: on host B, `gespan-host pair --name A`
  issues a device credential; the user adds it to A from the desktop
  (**Settings → Connections → Let this machine use…**). A host only reaches
  hosts the user linked, with their own revocable credential.
- `sessions_start` with `machine` naming a linked host goes from A's worker to
  B's host over an SSH forward A opens, as the desktop does today.
- Only a Full access session may start or message work on another machine,
  the same rule `orchestrator/remote.rs` applies to herdr machines.
- The desktop shows the chain: a session on B lists the session on A that
  started it.

## Not in this plan

- **Pilots on the host.** A Pilot chat is a GPUI `Conversation` with memory,
  habits and cards. Rules can't queue on a Pilot for a host project until Pilots
  move; the editor hides the Pilot action for host projects.
- **Flows on the host.** The runner is already GPUI-free and fits the worker
  well; it is a follow-up once Phase 3 has landed.
- **Hold for host sessions.** Hold covers local sessions. A host-side Hold that
  also pauses the worker's scheduler is a follow-up.
- **Notifications with the laptop off.** The phone pairs with the desktop, not
  the host. A run that waits on approval stays waiting until a desktop
  connects.

## Risks

- **Package size and build matrix.** A Rust binary in six host archives, built
  in CI with the right linker per target. Fallback: ship the worker for Linux
  first, where unattended hosts are most common, and mark automations
  unavailable elsewhere until the rest build.
- **Two processes, one database each.** The Node store and the worker's Toasty
  database are separate files. Session state stays in Node; the worker keeps
  only rule, run and orchestration state and refers to sessions by id.
- **Accounts.** Local runs can pick a named provider account per harness. The
  host uses its OS user's default provider login. Rules that name an account
  are refused on a host with a clear message until the host has accounts.
- **Clock drift and sleep.** A host that sleeps misses runs. The missed-run
  grace and "Do not catch up" setting apply as they do locally.

## Order of work

1 → 2 → 3 → 4 delivers "rules run with the laptop off" for time and GitHub
triggers. 5 widens triggers. 6 and 7 deliver sessions starting sessions on the
host and across hosts. Phases 1 and 2 are the riskiest refactors and the most
useful on their own: they also make local automations and the orchestrator
testable without GPUI.
