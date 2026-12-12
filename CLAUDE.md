# Gespan — project rules

## UI tooling: use Bun

For the TypeScript side (`host/`, `mobile/`, `scripts/`, `tests/`), use Bun
instead of npm/npx:

- Install dependencies: `bun install`, not `npm install` / `npm ci`
- Run package scripts: `bun run <script>` (e.g. `bun run dev`,
  `bun run check`), not `npm run <script>`
- One-off binaries: `bunx <tool>` (e.g. `bunx vitest run <file>`,
  `bunx tsc --noEmit`), not `npx <tool>`
- Add or remove packages: `bun add` / `bun add -d` / `bun remove`

Tests still run through Vitest (`bun run test:host` for the host,
`bunx vitest run --config mobile/vitest.config.ts` for mobile), not `bun test`,
because the suites rely on Vitest APIs and config.

The Rust side (`crates/`) keeps using `cargo`.

## Databases: always Toasty

Every table Gespan owns is a Toasty model (`toasty = "=0.11.0"`), opened through
`gespan_core::orm`. Never write `CREATE TABLE` / `ALTER TABLE`, never open a
Gespan SQLite file with rusqlite, and never probe columns at runtime.

- A new table or column: add or change the model, register it in
  `crates/gespan-core/src/orm/kind.rs`, then generate the migration with
  `cargo run --manifest-path crates/gespan-core/Cargo.toml --bin toasty-migrate -- <kind> <name>`.
- What Toasty's DDL can't express (foreign keys, cascades, CHECKs, partial or
  expression indexes) goes in that kind's constraints, with a test.
- Every query goes through Toasty's typed API: `Model::filter_by_*`, `get_by_*`,
  `create()`, `update()`, `delete()`, `exec`. Never write a raw `SELECT`,
  `INSERT`, `UPDATE` or `DELETE` against a Gespan table, whether through
  `toasty::sql`, `Store::sql()`, board-store's `query_sql` / `execute_sql` or a
  rusqlite connection.
- Raw SQL is only for what Toasty 0.11 cannot express: conditional upserts
  (`ON CONFLICT ... WHERE`), updates that must return a count, CTEs, `json_*`
  and window functions, a projection that must stay on a covering index, and
  queries against FTS5 and sqlite-vec virtual tables, which Toasty cannot model.
  Run it through `toasty::sql` (`Store::sql()` in store code) on the same
  database, with a comment on the statement saying which of these it is.
- Existing raw queries are debt. When you change a file that has them, move its
  queries to the typed API and lower its number in `QUERIES` in
  `tests/toasty_only.rs`. Never raise a number or add a file to make that test
  pass.
- CI guards this: `models_match_the_last_migration` fails when a model changes
  without a migration, and `tests/toasty_only.rs` fails when production code
  adds raw schema SQL, opens a database directly, or adds a raw query line.
- Only other apps' databases (Cursor, Codex, WebKit, the Tauri importer) stay on
  rusqlite. See `docs/toasty.md`.

## Code structure

Write for the person who adds the next provider, page or tool, not only for
today's change.

Size:

- 1,000 lines a file at most, tests included. Aim for 300–500.
- Past about 700 lines, make a module folder split by responsibility. Never
  `part1`, `utils2` or another name that only says "more of the same".
- Nothing new at a crate root: put it in the module that owns it.
- Functions up to 150 lines, structs up to 30 fields.
- A split moves fields and the code that guards them. The same struct with its
  methods spread over more files is not a split.

Patterns:

- A set that grows with vendors (agents, trackers, hosts) gets a trait and one
  registry. A closed set of our own gets an enum and exhaustive matches, with no
  wildcard arm.
- Facts about a thing go in a table, not in branches. Flags that can't be true
  together become a state enum.
- Don't check a provider's identity outside its registry; ask for a capability.
- No trait with one implementation, unless it is a test seam or a layer
  boundary. A pattern must remove a real cost today.
- Permission decisions stay in one central exhaustive match. Never spread them
  over implementations.
- Stored and wire strings never change in a refactor.

Before every commit, run `bun run check:file-sizes` and get a review from the
`technical-architect` agent (`.claude/agents/technical-architect.md`). It has no
shell, so write the diff to a file git won't track and give it that path:
`git diff --cached > "$(git rev-parse --git-path architect.diff)"`.

File sizes are checked by [loq](https://github.com/jakekaplan/loq)
(`cargo install loq --version 0.2.0 --locked`). `loq.toml` lists the files that
were already too long, and their numbers only fall:

- After shrinking or deleting a listed file: `loq tighten --threshold 1000`.
- After renaming one, change its path in `loq.toml`, in the same pull request.
- Never run `loq baseline` or `loq relax`, raise a number or add a file. CI also
  checks a pull request against main's limits, so it would fail anyway. Only the
  owner makes an exception, by merging over that failure.

Clippy fails a function over 150 code lines, a struct with more than 7 bools and
a function with more than 3 bool parameters (`clippy.toml`). Code that was
already over is marked `#[expect(..., reason = "older than the limit")]`. Never
add a mark, `allow` or raise a limit: split the code. When a marked item gets
short enough, Clippy fails until you delete its mark. CI checks that a pull
request has no more marks than main.
