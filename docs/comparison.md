# Compared with

<p><a href="../README.md">← README</a> · <a href="design.md">Design</a> · <a href="concepts.md">Concepts</a> · <a href="roadmap.md">Roadmap</a> · <a href="comparison.md">Compared with</a> · <a href="comparison.es.md">Español</a></p>

Other tools were read before starting (their documentation and repositories, nothing installed). Each has a different scope:

- **[Herdr](https://github.com/herdrdev/herdr)** — a runtime for coding agents with its own terminal multiplexer, including several SSH machines in one window. It replaces tmux rather than attaching to it, so it does not join the tmux sessions you already have; its documentation does not describe moving agent sessions between machines.
- **[Rex](https://www.superlogical.com/rex/docs/what-is-rex)** — a new terminal built around libghostty with its own server that owns your shells; clients (Mac, iOS, Windows alpha and a CLI) connect to servers over a Unix socket, SSH or Tailscale. It is its own multiplexer, not tmux.
- **[Atuin Threads](https://docs.atuin.sh/latest/ai/threads/)** — Atuin records the sessions of many coding agents as "threads" in its encrypted, synced record store; a session keeps one id on every machine, and you can resume it on another machine or continue it in another agent. It moves transcripts, not live tmux sessions, and has no tmux bar or attach.
- **[agent-deck](https://github.com/asheshgoplani/agent-deck)** — a terminal session manager for AI coding agents, one TUI for several agents.
- **[muxflow](https://github.com/gal064/muxflow)** — a remote-first tmux IDE for coding agents, with multi-host support and notifications.
- **[claude-squad](https://github.com/smtg-ai/claude-squad)** — manages several terminal agents (Claude Code, Codex, OpenCode, …) on one machine.
