# Spike: gespan-core's Toasty models on Postgres (hosted plan F2)

Does the team server (`docs/design/hosted-server.md`) get Postgres for free
from Toasty 0.12? This builds every database kind's schema for Postgres from
the existing models, applies it to a real Postgres, runs each kind's
SQLite-only constraints there, and does a typed read-write round trip.

```sh
service postgresql start   # or any Postgres you may create databases in
GESPAN_SPIKE_PG=postgresql://postgres:postgres@localhost/postgres cargo run
```

Building needs gespan-core's system libraries (`libdbus-1-dev` on Linux, through
the keyring), which is one reason the server will not depend on gespan-core.

## Findings (Postgres 16, Toasty 0.12.0)

- All 55 tables of the five kinds are created on Postgres from the current
  models. The generated DDL is in `results/<kind>.sql`.
- 98 of 112 constraints fail: they are SQLite triggers (`CREATE TRIGGER IF NOT
  EXISTS ... BEGIN ... END`), FTS5 and `vec0` virtual tables. The 14 that run
  are plain indexes. On Postgres these become real foreign keys, cascades and
  CHECKs, `tsvector` + GIN, and `pgvector`, so constraints must be per dialect.
- Typed API on Postgres: create with an auto id, update, filters on optional
  and composite indexes, a unique field and a rolled-back transaction all work.
- Raw `toasty::sql` passes placeholders through: core's `?1` style fails on
  Postgres, `$1` works. Raw queries the server shares need the dialect's form.
- Migration tooling (`orm/migrations.rs`) renders only with the SQLite driver
  and core's paths; generating with `Capability::POSTGRESQL` works, so the
  tooling can be made generic over a kind and a dialect (F3).

## Raw queries in shared code and their Postgres forms

From the `QUERIES` list in `crates/gespan-core/tests/toasty_only.rs`, the raw
queries in code the server may share, by kind:

| SQLite today | Files | Postgres form |
| --- | --- | --- |
| FTS5 `MATCH` + `bm25` | `decisions/store.rs` | `tsvector` column, GIN index, `ts_rank` |
| sqlite-vec `vec0` `MATCH ... k =` | `decisions/vector.rs` | `pgvector`, `ORDER BY embedding <-> $1 LIMIT k` |
| Conditional upsert `ON CONFLICT ... WHERE` | `store/my_tasks.rs`, `gespan-browser/audit.rs` | Same syntax works on Postgres |
| Counted updates and deletes | `store/my_tasks.rs`, `store/shared.rs`, `gespan-graph/store.rs` | Same; row counts come back |
| `json_*` (json1) | `store/pilots.rs`, `store/shared/window.rs` | `jsonb` operators (`->>`, `@>`) |
| `WITH RECURSIVE` | `gespan-graph/query.rs`, `board-store/relations.rs` | Same syntax works on Postgres |
| Window functions | `board-store/views.rs` | Same |
| `rowid` tie-breaks | board-store, `flow/store.rs` | An explicit ordered id column |
| `substr` projections | `store/session_*.rs` | `substr` / `left` |

Every one also needs `$n` placeholders on Postgres. This list was read from
the sources, not run; only the placeholder difference was run here.

Full output: `results/report.md`. `Kind::constraints` is now `pub` so tools
outside core can read each kind's constraints.
