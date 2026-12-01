# Gespan — for coding agents

Read [CLAUDE.md](CLAUDE.md) first: it holds this project's rules and applies to
every agent. `mobile/` adds its own in [mobile/AGENTS.md](mobile/AGENTS.md).

The structure rules, repeated here because they apply to every change:

- 1,000 lines a file at most, tests included. Aim for 300–500; past about 700,
  make a module folder split by responsibility, never `part1` or `utils2`.
- Nothing new at a crate root. Functions up to 150 lines, structs up to 30
  fields. A split moves fields, not just code.
- A set that grows with vendors gets a trait and one registry; a closed set of
  ours gets an exhaustive enum with no wildcard arm; facts go in a table; flags
  that can't be true together become a state enum. Don't check identity outside
  its registry.
- No trait with one implementation, unless it is a test seam or a layer boundary.
- Permission decisions stay in one central exhaustive match.
- Stored and wire strings never change in a refactor.
- Before every commit, run `bun run test:architecture` and get the review in
  `.claude/agents/technical-architect.md`, from a fresh agent rather than the one
  that wrote the change. If your tool has no such agent, give a fresh one that
  file as its instructions.
