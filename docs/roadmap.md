# Roadmap

<p><a href="../README.md">← README</a> · <a href="design.md">Design</a> · <a href="concepts.md">Concepts</a> · <a href="roadmap.md">Roadmap</a> · <a href="comparison.md">Compared with</a> · <a href="roadmap.es.md">Español</a></p>

**Where it is** (December 2026): **R1a is built** and passes its tests in the lab, and has just reached its first real desktop. Of the **Panel** phase there is a panel with its keys and presets that goes to a pane of this machine or opens one of another machine in a tab (the latter tested in the lab only), and the menus, the palette, export to a file and desktop notifications are built; how close it is to the pictures: [design-fidelity.md](design-fidelity.md). Of **Move and continue**, Continue here is built (a session that ended on another machine, resumed here; tested in the lab only); moving a running session has not started. Of **Sleep-aware hosts**, with `tailscale.program` set, a host that stopped answering and that tailscale says is offline is asleep or off, not lost, and one that went silent with agents working or asking is told at once ([configuration.md](configuration.md)). The other phases have not started. A light theme (`theme.name = "light"`) is built too, for the bar and for what Daneel draws, and `daneel theme check` checks its contrast. [What works today](../README.md#status-and-roadmap).

Each phase ships only when its tests are green, an independent AI audit of it has been worked through (every finding checked in the code) and the owner approves it.

| Phase | What | Done when |
|---|---|---|
| **R1a** — see, read-only | agent counts and host chips in the bar, `daneel ls --json`, a read-only panel on <kbd>prefix</kbd> <kbd>g</kbd>; polling every 2 s by a service whose own key (`ssh.identity`) each host limits to read-only commands (without one it logs in with your own keys) | a state change shows in the bar within 2.5 s (95th percentile over at least 60 events); a frozen machine does not delay the others; the polling key cannot get a shell or sudo |
| **R1b** — join | views: open a remote session as a tab, mirror pills with the remote state, close view, restore | your terminal never resizes the remote window while its own terminal is attached; closing a view does not trigger a save; views are never saved as sessions |
| Panel | the full panel, menus, keys and presets, palette, export, notifications, attention queue | the panel works at 45 columns; marking seen on one client clears it on all |
| Move and continue | move, continue here, handoff card, take over and named copies; an optional built-in sync hub | a moved session keeps its id even when the sync is slow; a restart of either machine never resumes it on both |
| Sleep-aware hosts | a host that sleeps told from one that failed (the VPN's online hint, read only when SSH fails); no "lost" alarm for a sleep; an alarm at once for a host that went silent with a session working (these three built, with `tailscale.program`); later, off told from asleep, so that a machine that is off can be continued from | a host asleep or off says so, and a session working when its host went silent is told at once |
| Phone | thin client over SSH, narrow layout, push notifications, fingerprint-protected key | attach from a phone without shrinking an attached desktop; a notification arrives with the app closed |
| Plugins | plugin host and routing, then translation, text actions, path preview, compose and review, then voice, then the supervisor | a sandboxed plugin cannot reach the tmux socket, `~/.ssh` or the network |
| Windows and container | the thin client through WSL and as a container image with its own key and its own VPN node | the main phases work from Windows and from the container |
| Dedicated device | a standalone full client on a small dedicated device, with its own identity and keys and a loss runbook | it hosts a session the desktop sees and the other way round; the runbook revokes everything |

## Later, not planned in a phase yet

- **Free memory and load per host**, in the host chips and the panel: one more read-only poll verb of the agent.
- **What changed**: a view of a session's working tree (`git diff --stat`). It reads project files, so it needs its own security analysis first.
- **New sessions in a git worktree** of the project, so that two agents do not edit the same checkout. It writes to the repository, so it waits for the owner's decision.
