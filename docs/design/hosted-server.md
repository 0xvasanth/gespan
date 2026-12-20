# Hosted Gespan: the team server's shape

**Goal:** One Gespan server per team, run on the team's own private cloud,
keeps the shared record: tasks and their full history, chat sessions, the
decision log, specs and the work graph. Desktops, phones and agent hosts sign
in to it. Source code never reaches it.

**Status:** Decided (task F1 of the hosted Gespan plan). Nothing here is built
yet; F2 onward build it, one pull request per task.

## Decisions

| Question | Decision |
| --- | --- |
| Language | Rust, decided by the owner on 20 Dec 2026. |
| Program | A new headless binary, `gespan-server`, in a new crate `crates/gespan-server`. |
| Shared code | The records the server and desktop both keep move to a lean crate, `crates/gespan-records`, in F3. Core and the server depend on it. |
| Relation to `gespan-hostd` (#601) | Separate programs that share crates. The host keeps code and runs agents; the server must never hold either. |
| Database | Postgres for a team, SQLite for one person or a test, both through Toasty. |
| API | HTTPS with JSON under `/v1`, and one WebSocket per client for live events. |
| Identity | The team's own OIDC provider for people; device tokens for desktops, phones and hosts. |
| Source code | Never stored. Read on demand from the git host or a registered agent host, held in memory, never written. |

The rest of this document gives the reasons and the shape each later task
builds on.

## Why Rust

The records the server keeps already exist in Rust: My tasks and the decision
log (`gespan-core/src/store/my_tasks.rs`, `decisions/`), flows, pilots,
automations and the graph (`gespan-graph`). They are Toasty models with
migrations, constraints and tests. Growing the Node host instead would mean a
second copy of each in TypeScript, and the Node store (`host/store.ts`) is raw
`node:sqlite`, which `CLAUDE.md` does not allow for Gespan tables. #601 reached
the same answer for host automations.

## Where the code lives

### Not inside `gespan-core`

`gespan-core` is shaped for the desktop. Its dependencies include the OS
keyring (and through it D-Bus on Linux), QUIC for the phone link, image
decoding, a JavaScript engine, ONNX embeddings and sqlite-vec. A server
built on it would link all of that, need desktop system libraries to build,
and carry code paths that read the local machine. `CLAUDE.md` also asks for
nothing new at a crate root.

### `crates/gespan-records` (F3)

The records both sides keep, and nothing else:

- the Toasty models for tasks, task timelines, chat sessions, decisions,
  specs and their anchors;
- their typed store API, written once against `toasty::Db`, so the same code
  runs on SQLite and Postgres;
- the storage seam: a `Records` trait and its local implementation over a
  `toasty::Db`. The remote implementation, which talks to the server's API,
  lives in core (or a small client crate), so this crate links no HTTP
  client. A layer boundary with two implementations, so a trait is the point.

Dependencies stay small: `toasty`, `serde`, `chrono`, `thiserror`. Core
re-exports what it moves, so desktop callers change only their `use` lines.
Stored strings and table names do not change (`CLAUDE.md`).

(`crates/gespan-models` is unrelated despite its name: it downloads ML model
files. Records do not go there.)

What moves first is what M1 needs: My tasks' records and the task timeline.
The decision log follows in D1, and graph node kinds stay in `gespan-graph`,
which the server opens as a library in G1.

### `crates/gespan-server` (F4)

A library with a thin `main`. Modules by responsibility:

| Module | Owns |
| --- | --- |
| `config` | The TOML config file, environment overrides, validation at start. |
| `db` | Opening Postgres or SQLite through Toasty, the server's migration kinds, the connection pool. |
| `api` | Routes under `/v1`, request and response types, error mapping. One file per resource. |
| `live` | The WebSocket: subscriptions per team and task, event fan-out, resume from a revision. |
| `auth` | OIDC sign-in, device tokens, sessions (F5). |
| `access` | The one exhaustive permission match: who may do what to which record. |
| `crypto` | Envelope encryption of confidential columns and attachments, key providers (F6). |
| `audit` | The append-only audit log. |
| `vcs` | Reads from git hosts when something needs code (see below). |

Permission decisions live only in `access`, in one exhaustive match with no
wildcard arm (`CLAUDE.md`) over `(Principal, TeamRole, SessionRelation,
Action)`. `Principal` is a person or a device (a desktop, phone or agent
host); `SessionRelation` is `Admin | Member | None` for the chat session an
action touches. Routes ask `access`; they never check roles themselves.

## The server and `gespan-hostd`

#601 proposes `gespan-hostd`, a Rust worker beside the Node host on each
agent machine, for automations and the orchestrator. It is tempting to make
that the same program as the server. They stay separate:

| | `gespan-hostd` | `gespan-server` |
| --- | --- | --- |
| Runs | Beside the code: a person's machine, a shared box in the team's cloud, or a VM per task | Once per team, in the team's cloud |
| Holds | Checkouts, agent sign-ins, local sessions | Tasks, history, decisions, graph |
| Talks to | The Node host over loopback | Desktops, phones and hosts over HTTPS |
| Trust | The machine owner's | The team's |

The owner's rule that code never reaches the server is easiest to keep when
the program that holds code and the program that holds the shared record are
different binaries on different machines. They share crates
(`gespan-records`, automations once #601 phase 1 moves them into core), and a
host registers with the server in R1 as a client like any other.

### Where agent hosts run

The host is the same program wherever it runs, and one team can use any mix:

1. **A person's machine**, as today, on that person's agent subscriptions.
2. **A shared host in the team's cloud**, long-running beside the server, for
   work that continues while laptops are closed.
3. **A VM per piece of work**, created for one task or customer issue and
   deleted when it ends, for isolation.

In every case the host is a separate machine from the server, and the server
never runs agents or holds a checkout. R1's registration carries a placement
(`personal`, `shared`, `per_task`) so per-task VMs, which the server would ask
the team's cloud to create, can come after M1 without an API change. Which
vendors allow subscriptions on shared or cloud machines is open question 5.

## Tasks: Gespan's own board, linked trackers, run anywhere

- **Own board.** A task is a card on Gespan's board. The board already lives
  in `crates/board-store` (boards, columns, cards, comments, subtasks,
  links), which depends only on Toasty, serde and chrono, so the server
  serves it to the team instead of building a second task system.
  `gespan-records` depends on `board-store`, and the timeline and chat
  session records point at a card.
- **Existing trackers.** A card can link to a Jira, Linear, GitHub, GitLab or
  Azure DevOps issue through `crates/tracker-client`, and the server keeps the
  two in sync (T7). A team can use the board alone, its tracker through
  Gespan, or both.
- **Run anywhere.** Starting a run picks a target: the person's own host, a
  shared host in the cloud, or a VM for the task. The task, its chat and its
  history stay on the server, and the work is pushed to the task's branch,
  so the next run can go to a different host.


A team server wants Postgres: concurrent writers, real roles, point-in-time
backups and encryption managed by the team's cloud. One person, CI and tests
use SQLite. Toasty 0.12 has drivers for both, so the models and typed queries
are shared. F2 measures what does not carry over.

Rules that stay the same as the desktop's:

- Every server table is a Toasty model, registered in its migration kind.
- Raw SQL only for what Toasty cannot express, with a comment naming why.
- Migrations are generated, never hand-written.

What changes: a migration is SQL in one dialect, so each server kind keeps a
migration set per dialect (`migrations/<kind>/postgres/` and
`migrations/<kind>/sqlite/`), both generated from the same models, and the
drift test checks both. The desktop's kinds keep their one SQLite set.

The tooling for this lives in core's `orm/` today and is tied to it:
`orm/migrations.rs` builds paths from core's manifest directory and always
renders with the SQLite driver, and `toasty-migrate` and the drift test take
core's `Kind`. F3 moves the generic part (open, migration files, the drift
check, `toasty-migrate`) into `gespan-records`, generic over a kind each
crate supplies (a crate boundary, so a trait) and keyed by dialect.
Adoption and `legacy_upgrade`, which only desktop files need, stay in core.

The dialect is a closed set of our own, so it is an enum, `Dialect { Sqlite,
Postgres }`, with exhaustive matches. It picks the migration directory, the
constraint set (each kind's constraints become per dialect: SQLite triggers
on one side, real foreign keys, CHECKs and PL/pgSQL on the other) and the
SQL of queries Toasty cannot express.

Search: the desktop's decision search uses FTS5 and sqlite-vec, which are
SQLite-only. On Postgres the same features are `tsvector` with a GIN index
and `pgvector`. Each such query is one `match dialect` in
`gespan-records`. F2 lists every one.

## API

- **Transport.** HTTPS only. The server refuses plain HTTP except on
  loopback for a health check. TLS is terminated by the server itself or by
  the team's ingress.
- **Shape.** JSON resources under `/v1`: `/v1/tasks`, `/v1/tasks/{id}/timeline`,
  `/v1/sessions/{id}/messages`, `/v1/decisions` and so on. Every write
  takes the revision it was based on and is refused on a mismatch, as the
  desktop's stores do today.
- **Live events.** One WebSocket per client at `/v1/live`. A client
  subscribes to a team, a project or a task and receives events with a
  revision; after a drop it resumes from the last revision it saw.
- **Health.** `/healthz` (process up) and `/readyz` (database and key
  provider reachable).
- **Framework.** `axum` (already in the workspace for `mcp-hub`) on tokio.

## Identity and roles

- People sign in through the team's own OIDC provider (Keycloak, Entra ID,
  Google Workspace). The server keeps no passwords.
- A desktop, phone or agent host gets a device token after a person signs in
  on it, revocable from the admin page, as the Node host's pairing works.
- Roles per team (`TeamRole`): owner, admin, member, viewer.
- Per chat session: exactly one admin, and members given access who can read
  and reply. The admin is one user column on the session, not a role row, so
  "exactly one" holds by construction. Changing the admin is a plain admin
  action for now; a richer handoff (T4) is left for later and not designed
  here.
- Each customer issue gets one dedicated chat session for that issue only
  (B1), with the same one-admin rule.

## Source code never reaches the server

The server stores tasks, transcripts, decisions, spec text, file paths and
symbol names. It never stores checkouts, files or diffs.

When something needs code, such as checking a decision's anchor (D2) or
triage finding the affected function (B2), the server either:

1. asks a registered agent host that has the checkout to answer the question
   (preferred: the host already has the code and runs the agent), or
2. reads the file from the git host's API (GitHub, GitLab, Azure DevOps) with
   a token scoped to read, keeps it in memory for that request, and drops it.

Nothing read this way is written to the database, the logs or the audit log.
Transcripts are the exception to watch: an agent's reply can quote code. They
are confidential columns (below), and O4's retention rules cover them.

## Confidential storage

- **In transit.** TLS for every client and for the database connection.
- **At rest.** The team's volume or managed-database encryption is the first
  layer. On top, the server encrypts confidential columns (transcripts, chat
  messages, attachments, tracker text) with per-team data keys. The data keys
  are wrapped by a key provider: the team's KMS, HashiCorp Vault, or a key
  file for small installs. Rotating the wrapping key does not rewrite data.
- **Audit.** An append-only audit log of sign-ins, role changes, exports and
  reads of confidential records, which no API can edit or delete.

F6 builds this behind a flag; until it lands the server refuses to start
without `insecure_dev = true` in its config, so nobody runs it in production
by accident.

## Packaging

One static binary per Linux target, a container image, a docker-compose file
with Postgres for a small team, and a Helm chart for Kubernetes (F7).
Migrations run on start; a `gespan-server backup` and `restore` pair wraps
the database's own tools.

## What each next task builds on this

| Task | Builds |
| --- | --- |
| F2 | Opens core's models on Postgres, lists the SQLite-only queries and their Postgres forms. |
| F3 | `crates/gespan-records`: the task records, the `Records` seam, `Dialect`, and the generic migration tooling; core re-exports. |
| F4 | `crates/gespan-server`: config, `db`, `/healthz`, `/readyz`, `/v1/live`, per-dialect migrations. |
| F5 | `auth` and `access`: OIDC, device tokens, roles. |
| F6 | `crypto` and `audit`. |
| F7 | Container, compose file, Helm chart, backup and restore. |

## Open questions this leaves

- Open question 5 in the plan (where agents run) decides how many hosts
  register; the design works for one per person or shared boxes.
- Open question 4 (web access) would add a web client to the same `/v1` API;
  nothing here blocks it.
