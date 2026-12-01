# Gespan — for coding agents

Read [CLAUDE.md](CLAUDE.md) first: it holds this project's rules and applies to
every agent, not only Claude. `mobile/` adds its own in
[mobile/AGENTS.md](mobile/AGENTS.md).

Its "Code structure" section applies to every change. In short: no code file over
1,000 lines, tests included; split by responsibility; and before every commit run
`bun run test:architecture` and get the review it describes. If your tool has no
such agent, give a fresh one `.claude/agents/technical-architect.md` as its
instructions, not the agent that wrote the change.
