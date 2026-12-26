<h1 align="center">Daneel</h1>

<p align="center">
  See and join the tmux sessions of all your machines from any one of them. Built on tmux and plain SSH inside your own network.<br>
  Agent states of every machine in your own tmux bar, remote sessions as tabs, new sessions on a chosen machine, sessions moved between machines, optional local-first plugins.<br>
  <sub>Named after R. Daneel Olivaw, the robot in Isaac Asimov's novels who quietly guides humanity for twenty thousand years: agents at work across your machines, and a supervisor that only advises.</sub>
</p>

<p align="center">
  <img alt="Status: in development, no release yet" src="https://img.shields.io/badge/status-in%20development-c7ae95?style=for-the-badge&labelColor=1c2023">
  <img alt="Linux, tmux 3.8a" src="https://img.shields.io/badge/Linux-tmux%203.8a-95aec7?style=for-the-badge&labelColor=1c2023">
  <img alt="Transport: OpenSSH, no relay, no cloud" src="https://img.shields.io/badge/transport-OpenSSH%20only-95c7ae?style=for-the-badge&labelColor=1c2023">
  <img alt="Rust, standard library only" src="https://img.shields.io/badge/Rust-std%20only-c79595?style=for-the-badge&labelColor=1c2023">
  <a href="LICENSE"><img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-ae95c7?style=for-the-badge&labelColor=1c2023"></a>
</p>

<p align="center"><b>English</b> · <a href="README.es.md">🇪🇸 Versión en español</a></p>

> **Builds on [tmux](https://github.com/tmux/tmux), [tmux-resurrect](https://github.com/tmux-plugins/tmux-resurrect) and [tmux-continuum](https://github.com/tmux-plugins/tmux-continuum), and borrows ideas from [Herdr](https://github.com/herdrdev/herdr).** tmux is the engine and stays the engine: this project does not replace it, it adds a layer that lets one machine see and open the sessions of the others. resurrect and continuum keep sessions across restarts. Several ideas of the panel come from Herdr (Apache-2.0) — the list is under [Features](#features); no Herdr code is used. If you want an all-in-one runtime for coding agents today, Herdr is the more complete project: star and support it.

<p align="center">
  <img src="docs/img/main.png" width="880" alt="A tmux window on the machine desk: Claude Code on the left, a dev server log on the right, and the Daneel bar at the bottom with agent counts, local pills, remote pills with host chips and a row of host states">
</p>

> **Status: in development, no release yet.** The read-only part works and passes its tests in the lab: the state of every machine's agents in a command, in the tmux bar and in a panel. It has only just reached its first real desktop, and nothing moves a session between machines yet. [What works today](#status-and-roadmap) is the exact list; everything else in this README is planned.
>
> Every picture is a design mockup or a diagram with made-up data: the machines (desk, laptop, server, tablet), projects, sessions, ids and numbers are invented. Numbers marked *measured* come from tests, or from throwaway prototypes run while designing; everything else is a goal or an estimate.

## What this is

Daneel is a tool for people who work in tmux on more than one machine, typically with coding agents such as Claude Code, OpenCode or Codex running in several tabs. From any of your machines you see in your own tmux bar which agents ask for something, failed, finished or are working on every machine; you open a session of another machine as a tab; you start a new session on the machine you choose; and you move a Claude Code session from one machine to another, for example to free memory on a desktop or to keep working on a laptop after the desktop is shut down.

It started as one person's daily problem: agents running on a desktop and a laptop at home, answered from whichever machine was at hand, with SSH and `tmux attach` as the only tools. The design keeps exactly those tools and adds a thin layer on top. It is written in **Rust using only the standard library**, with everything heavy or security-sensitive left to the programs that already do it well (`ssh`, `curl`, `tmux`, model servers), and it is designed **verification-first**: every step has a test layer that can catch its defects before it ships. Much of the code is written by an AI coding agent (Claude) under the owner's direction and reviewed by other AI models and by the owner; [Design](docs/design.md) says exactly how.

Safety model in one paragraph: everything travels over the OpenSSH you already run. Daneel opens no port, runs no relay, uses no cloud service and needs no account. Its connections never forward your SSH agent. The background service that watches your machines logs in with your own ssh keys unless you give it a key of its own (`ssh.identity`), which each host can limit to read-only commands; until you do, it can do there whatever you can. Daneel reads the state of your tmux servers and runs tmux commands on them; it does not touch your tmux configuration files or your project files. Anyone who can open a session through it can type into a shell on that machine, exactly as with `ssh` — the boundary is who holds a key. Plugins are all optional, off by default, meant to run sandboxed, and keep data on your own machines unless you raise that limit per task.

Licence: **GPL-3.0** (`LICENSE`). You may fork, modify and redistribute it; forks and modified versions must stay under the GPL-3.0, keep the copyright notices that credit the original author and publish their source.

## Download

No release yet. The first one will be phase **R1a**, the read-only part (see [Status and roadmap](#status-and-roadmap)), packaged as a Nix flake with a Home Manager module that does nothing until you enable it; once enabled it also installs the agent, runs the service that watches your machines and, on Linux, adds a desktop entry (each can be turned off). Until then you can [build it from source](#building-from-source). How to install it today with Nix and Home Manager, what works without Nix, what is not tested, and how to take it out again: [docs/install.md](docs/install.md).

## Features

This is the whole design; [what works today](#status-and-roadmap) is a small part of it. The screenshots are design mockups with made-up data.

Inspired by Herdr:

- **Machine catalogue with live states** — each machine shows as online, reconnecting, off or waiting for a person to fix it (a login, a host key, a missing agent; telling asleep from off is not built yet), and each session with its agent state. When a machine goes away, its last known tree stays visible, dimmed, with the age of the last snapshot; stale data is never shown as live.
- **Narrow layout** — at 64 columns or less the bar turns into two status rows with a switcher, so the same tool works in a phone's SSH client.
- **Reconnect backoff** — from 0.5 s up to 120 s between attempts, reset after 60 s of stable connection, and a retry 2 s after the machine you sit at wakes from its own suspend.
- **"Seen" state** — a finished agent stays marked as new until you see it: when a client is shown its window (you switch to it or to its session, attach, or the terminal gets the focus back), the window's active pane is marked seen; so do <kbd>x</kbd> in the panel, Mark seen in the tab menu, and `daneel seen @WINDOW`. Opening another machine's agent as a view marks it seen there. In Daneel "seen" is kept per tmux server, not per client: marked once, it is seen on every client of that server. An agent that finishes in the window you are looking at stays marked until that window is shown again or you mark it; a control-mode client does not count as looking, nor, with tmux's `focus-events` on, a terminal that has lost the focus, until it gets it back or its client changes session.
- **Notification delay with recheck** — before a notification goes out the state is checked again, so an agent that asks and is answered within seconds does not ping you.
- **Protocol compatibility by announced capabilities**, not by exact version numbers, and a fresh snapshot whenever events were lost.

New in this project:

- **Your existing tmux sessions** — no new multiplexer and no new session format: the sessions you already have, restored by resurrect and continuum, are the ones you see and open.
- **Agent counts and host chips in your bar** — one segment counts the agents that ask, failed, finished unseen and work on all machines; a chip per machine shows whether it is online, reconnecting, off or waiting for a person to fix it. A pill shows the state of its tab's active pane: asks, error, done (unseen), working or idle.
- **Remote tabs in your own bar** — a session of another machine opens as a tab of your tmux, with a host chip on its pill and the remote agent's state on it. The tab is a client that does not resize your windows while your desktop's own terminal is attached.
- **Agent state per pane** — asks (permission, question or authentication), error, done, working, idle, in the vocabulary of the OSC 7501 program status protocol. No agent shows a state by itself yet: a hook of yours has to set it ([which pane options](docs/configuration.md#on-each-host)); hooks for Claude Code and OpenCode are planned. tmux's development version (expected in 3.9) exposes OSC 7501 as a format, and Daneel is planned to read it, so that an agent that emits it (Codex, for example) would show up too; nothing reads it today.
- **An attention queue across machines** — <kbd>prefix</kbd> <kbd>a</kbd> jumps to the next agent that needs you, on any machine; answering one offers the next.
- **New session on a chosen machine** — pick the machine and the project folder; the session opens there and shows up in every bar.
- **Move a session between machines** — the Claude Code session closes on one machine and resumes on the other with the same session id, with a handoff card: last prompt, last reply, branch, and what stays behind.
- **Never two writers** — if a session is already open on another machine you can view it from there, take it over (it closes there first), or open a copy under a name you choose. The same transcript is never written from two machines.
- **Continue after a shutdown** — sessions a machine released when it shut down can be continued on another one with the same id. Waking a sleeping machine is not part of the design for now.
- **Export** — a session's history as plain text, coloured text, HTML, a Markdown transcript, an asciicast replay or a JSON bundle, with secret redaction on by default.
- **Link preview (plugin)** — <kbd>Alt</kbd>+click a URL in any pane for a quick preview without JavaScript, or right-click it for *Open in my main browser*, *Copy URL* and *Send to phone*. A `localhost` address of another machine opens through a tunnel over the existing SSH connection, closed with the preview.
- **Formatted viewer (plugin)** — files open formatted for their type (Markdown, code, JSON, TOML, YAML, CSV, diffs, HTML, SVG, PDF, agent transcripts) and <kbd>r</kbd> flips to the raw file, remembered per type. External tools render (bat, glow, delta, jq, chafa), with plain text when none is installed; <kbd>e</kbd> edits in your `$EDITOR` on the machine that has the file, <kbd>p</kbd> adds a live Markdown preview.

### Every day

<table>
  <tr>
    <td width="50%"><img src="docs/img/panel.png" alt="The panel: what needs you first, then every host with its sessions, and a preview of the selected agent"><br><sub><b>Panel</b> — <kbd>prefix</kbd> <kbd>g</kbd>: what needs you first, then every host, with a live preview</sub></td>
    <td width="50%"><img src="docs/img/menu.png" alt="Right-click menu on a remote pill with open, view only, move to, fork here, export and close view"><br><sub><b>Right-click on a pill</b> — the session menu; <kbd>prefix</kbd> <kbd>u</kbd> opens it from the keyboard</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/palette.png" alt="Command palette searching for mo, and the which-key list of Daneel keys"><br><sub><b>Which-key and palette</b> — every Daneel key on <kbd>?</kbd> in the panel, every action on <kbd>prefix</kbd> <kbd>v</kbd></sub></td>
    <td width="50%"><img src="docs/img/export.png" alt="Export dialog with six formats, redaction on and a preview with a redacted key"><br><sub><b>Export</b> — six formats, redaction on by default, never overwrites</sub></td>
  </tr>
</table>

### Across machines

<table>
  <tr>
    <td width="50%"><img src="docs/img/move.png" alt="A move in progress at step 5 of 9 with a handoff card, and a move refused because the agent is busy"><br><sub><b>Move</b> — nine visible steps, refused while the agent is busy or the input box is not empty</sub></td>
    <td width="50%"><img src="docs/img/continue.png" alt="The panel on laptop after desk ended its sessions: wake desk, sessions that can continue here, a held lease and a handoff card"><br><sub><b>Continue here</b> — the desktop ended its sessions; they continue on the laptop</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/fork.png" alt="Dialog for a session already open on laptop: view from here, take it over, or open a named copy"><br><sub><b>Already open elsewhere</b> — view it, take it over, or open a named copy</sub></td>
    <td width="50%"></td>
  </tr>
</table>

### Plugins (optional)

<table>
  <tr>
    <td width="50%"><img src="docs/img/preview.png" alt="Path preview opened with Alt+click on a file in a remote tab, with file actions, and a floating image viewer"><br><sub><b>Path preview</b> — <kbd>Alt</kbd>+click a path in any pane, even on another machine</sub></td>
    <td width="50%"><img src="docs/img/translate.png" alt="A translation bubble over a Polish selection, and a compose window improving a draft with a word diff"><br><sub><b>Translation and compose</b> — a local model first; the cloud only if you allow it for that task</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/links.png" alt="Alt+click on a docs link opens a text preview without JavaScript; right-click on a localhost link offers preview, open in my main browser, copy URL, send to phone and open via tunnel"><br><sub><b>Link preview</b> — a text preview, your main browser, or a tunnel for a remote <code>localhost</code></sub></td>
    <td width="50%"><img src="docs/img/viewer.png" alt="The viewer showing a Markdown file formatted on the left and raw with line numbers on the right, with keys for raw, line numbers, wrap, search, edit, live preview and copy"><br><sub><b>Formatted viewer</b> — <kbd>r</kbd> flips formatted and raw, per file type</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/voice.png" alt="Voice overlay with three spoken commands in Spanish, English and Polish and a keyboard confirmation for a move"><br><sub><b>Voice</b> — speech to text on your machine; dangerous actions need a key</sub></td>
    <td width="50%"><img src="docs/img/plugins.png" alt="Plugin settings with eight modules and their risk, and a routing matrix of tasks against providers"><br><sub><b>Plugins and routing</b> — every module off until you turn it on; a data ceiling per task</sub></td>
  </tr>
</table>

### Phone

<table>
  <tr>
    <td width="33%"><img src="docs/img/phone-inbox.png" width="260" alt="Phone inbox with the items that need you first and an extra-keys bar"><br><sub><b>Inbox</b> — the most urgent first, any machine</sub></td>
    <td width="33%"><img src="docs/img/phone-session.png" width="260" alt="Phone attached to a session asking for permission, with quick-reply buttons"><br><sub><b>Session</b> — quick replies, sent only if the screen still matches</sub></td>
    <td width="33%"><img src="docs/img/phone-hosts.png" width="260" alt="Phone host list with desk waking, laptop online, server reconnecting and tablet off"><br><sub><b>Hosts</b> — every machine's state on the phone</sub></td>
  </tr>
</table>

## Requirements

- Linux on every machine that hosts sessions or runs the client (Windows through WSL and a container client come later). `scripts/check-darwin` compiles it for both Macs from any system; it is not used on a Mac.
- **tmux 3.8a** on every machine: Daneel supports and tests one tmux version at a time ([why, and how it moves](docs/tmux-versions.md#upgrading-tmux)). `daneel doctor` names a machine whose tmux server runs another.
- **OpenSSH**: the client everywhere, `sshd` on the machines that host sessions, key authentication, host keys declared rather than accepted on first use.
- A private network in which the machines reach each other's `sshd`: Tailscale, Headscale, WireGuard, any VPN, or a LAN. Daneel does not provide one.
- Optional, for agent states: a hook of yours that sets the pane options; Daneel ships none yet and plans hooks for Claude Code and OpenCode in `integrations/`, and to read OSC 7501 once tmux exposes it (its development version, expected in 3.9). Moving and continuing sessions work for Claude Code only, and need the project at the same path and commit on both machines plus a lease-based sync of the session files.
- Optional, for plugins: bubblewrap, and local model servers (whisper.cpp, llama.cpp or similar).

## The interface

<p align="center">
  <img src="docs/img/legend.png" width="880" alt="Legend: agent states and glyphs, host states, pill anatomy, colour palette, prefix keys, panel keys, mouse actions and phone keys">
</p>

Shapes carry the state and colour only reinforces it. The same vocabulary appears on pills, host chips, the panel, the inbox, the phone and the plugins:

- **asks** — blocked on a permission, a question or authentication; authentication outranks the others.
- **error** — the agent stopped on a failure.
- **done, unseen** — finished and not looked at yet (bold label). It becomes **seen** when a client is shown its window (on this machine, the window's active pane; another machine's agents become seen when you open them as a view), or with <kbd>x</kbd> in the panel, Mark seen in the tab menu or `daneel seen @WINDOW` (the panel, its row menu, the tab menu of a view and the counts menu's Mark all done seen do it for another machine's agents too, over your own ssh); "seen" is stored once per tmux server, so all clients agree.
- **working** — a turn is running. Static glyph, no spinner by default.
- **runs** — no agent, but a program that is not a shell runs in the tab's active pane (a build, an editor): a dim ▸. A script that a shell runs (`sh ./build.sh`) reads as that shell, as tmux names it; Close… asks about it while it runs a program (not while it waits in the shell itself, in `read` or `wait`). ⧗ and "working" are an agent's alone.
- **idle** — nothing to say; a done-and-seen agent counts as idle.

### Using it

A click on a pill selects it. Dragging a pill shows where it will land; dropped on another pill it asks what to do (swap, insert after it, split into it, link into a session), and dropped on the edge or the middle of a pane it joins that window as a split or trades places with it; Escape cancels. A double click renames a pill in one line over the bar, and a click on a count opens the panel with only those panes. Where the terminal is narrower than 24 columns, Rename… in the tab menu (<kbd>prefix</kbd> <kbd>u</kbd> <kbd>r</kbd>) uses tmux's own prompt, and so does a double click; there the bar moves a tab that becomes current, so the tab menu is the sure way for another tab. Close… and Restart… in a pill's menu and Close pane in a pane's menu (greyed on a view's own pane: Close view in the tab menu ends that) ask first where something would be lost: a program that is not a shell, an agent in any state, several panes. A lone idle shell, a view or a dead pane goes at once; if a pane came into the tab while you were asked, nothing is done, and it says so. A right-click elsewhere on the bar opens its own menu (the panel, the command palette, new session, keys and help, settings); on a machine that watches no other host yet it has Add a host… (<kbd>+</kbd>), and the panel says so. Settings › Hosts adds one with <kbd>+</kbd> too. Enabling the module binds no key or click in tmux: the clicks above, the right-click menus and the <kbd>prefix</kbd> keys below are lines of the bar that the flake generates (`programs.daneel.tmux.bar`, see [Configuration](docs/configuration.md)), for your tmux configuration to put together. Each of the five <kbd>prefix</kbd> keys is an option (`keys.prefix.panel`, `next`, `back`, `tab_menu`, `palette`: a key or `none`); the table gives the defaults. A change in `daneel settings keys` is bound at once, and what was on a key before Daneel took it comes back with the bar's undo. The panel's own keys are Daneel's: they start from a preset (`default`, or `vim`), and you can change them, export them (`daneel config export --section keys`), import them (`daneel config import`) and check them (`daneel keys check`).

| | |
|---|---|
| <kbd>prefix</kbd> <kbd>g</kbd> | panel (by default; `keys.prefix.panel`) |
| <kbd>prefix</kbd> <kbd>a</kbd> | next agent that needs you, on any machine (by default; `keys.prefix.next`) |
| <kbd>prefix</kbd> <kbd>b</kbd> | back to the previous place (by default; `keys.prefix.back`) |
| <kbd>prefix</kbd> <kbd>u</kbd> | actions of this tab, the right-click menu (by default; `keys.prefix.tab_menu`) |
| <kbd>prefix</kbd> <kbd>v</kbd> | command palette (by default; `keys.prefix.palette`) |
| <kbd>?</kbd> in the panel (<kbd>prefix</kbd> <kbd>g</kbd> <kbd>?</kbd> by default) | every Daneel key, the prefix keys as they are bound now (<kbd>prefix</kbd> <kbd>y</kbd> stays tmux-yank's) |
| Right-click a pill | tab menu: open here, rename, mark seen, snooze, copy target id, export, swap left or right, new tab after, new session, Restart…, Close… (on a view tab: host ▸, and close view, <kbd>X</kbd>); on a view tab view only or type into it; peek, what another tab shows in a popup; move to, fork here and swap with are greyed: not built yet |
| Click the counts | open the panel |
| <kbd>Alt</kbd>+click a path or a link | path or link preview (plugin, planned) |
| In the panel: <kbd>Enter</kbd> | open: a pane of this machine, or one of another machine in a tab (tested in the lab only so far) |
| In the panel: <kbd>n</kbd> / <kbd>r</kbd> / <kbd>e</kbd> / <kbd>Y</kbd> | new session on… / rename / export… / copy its id |
| In the panel: <kbd>x</kbd> / <kbd>z</kbd> / <kbd>N</kbd> | mark seen / snooze / missed notifications |
| In the panel: <kbd>/</kbd> / <kbd>!</kbd> / <kbd>.</kbd> / <kbd>?</kbd> | filter / by state / menu of the row / every key; <kbd>v</kbd> view only: another machine's pane in a tab whose keys reach nothing there, <kbd>i</kbd> in it types into it; <kbd>Space</kbd> peek: the pane in a popup, live and read-only, <kbd>Esc</kbd> closes it, <kbd>Enter</kbd> opens it, <kbd>v</kbd> view only, <kbd>E</kbd> the sessions that ended (what is not built yet is dim: <kbd>m</kbd> move, <kbd>f</kbd> fork) |
| On the phone: <kbd>F1</kbd> / <kbd>F2</kbd> / <kbd>F3</kbd> | next that needs you / panel / back (planned) |

On our tmux ([patch 0002](nix/tmux-patches/README.md)), resting the pointer on a pill or a group's name that is cut to fit shows it whole, over the pills beside it, and nothing else moves; moving onto another part of the bar or onto a pane hides it (a pointer that leaves the terminal from the bar leaves it shown until the next move). Each move over the bar then costs tmux a redraw of that bar, about 5 ms with 30 tabs; `bar.hover = false` binds no move at all. A stock tmux cannot bind a mouse move: there the bar binds none and shows the names cut. The planned previews open on <kbd>Alt</kbd>+click or with <kbd>o</kbd> in copy mode. The interface is in English.

## Workflows

Of these workflows, what works today is the polling of the first, joining a session of another machine in a tab and continuing sessions that ended on another machine (both tested in the lab only), and what a machine that sleeps looks like; the rest is **planned**. The diagrams are animated SVGs that loop every 8 to 10.5 seconds; with reduced motion turned on in your system they show one still frame. Machines, projects, session ids and numbers in them are made up.

### How it fits together

<p align="center"><img src="docs/diagrams/architecture.svg" width="880" alt="laptop runs tmux, daneel-agent and the Daneel client; desk and server run tmux and daneel-agent; one SSH connection per machine; every 2 s state changes reach the pills in laptop's bar"></p>

Every machine that hosts sessions runs tmux and `daneel-agent`, a small command that reports its panes and opens views. The machine you sit at also runs the Daneel client service, which keeps one warm SSH connection per machine that answers and, in the first release, **polls** every configured machine every 2 seconds, in parallel and with its own timeout per machine, so a frozen machine never delays the others. A push channel comes later, only if measurements show polling is not good enough. No relay, no cloud, no new listening port, and Daneel's connections run with `ForwardAgent=no`.

### Join a session on another machine

<p align="center"><img src="docs/diagrams/join-session.svg" width="880" alt="From laptop, a session of desk opens as a tab with a desk chip; desk's window keeps its width while laptop sees a crop; closing the view leaves the session on desk"></p>

Pick a session of another machine and it opens as a tab of your tmux, with that machine's chip on the pill. The tab is a view into the session on the other machine: you can type in it, the session keeps running there, and that machine's own screen keeps showing whichever window it had. Views attach with `ignore-size`, so they are clients that do not resize your windows while the other machine's own terminal is attached; if your terminal is smaller you see a crop. *Close view* (<kbd>X</kbd> in the pill menu) closes only the view; the session stays where it was.

### Type on one machine, run on another

<p align="center"><img src="docs/diagrams/develop-remote.svg" width="880" alt="You type on laptop while the agent and build run on desk and use its CPU and RAM; then the reverse"></p>

A remote tab is a full interactive tab: you type on the laptop, the agent, the build and the tests run on the desktop and use its CPU and memory, and only keystrokes and screen updates cross the network. Or the other way round, to leave the desktop's memory free.

### Move a session to another machine

<p align="center"><img src="docs/diagrams/move-session.svg" width="880" alt="Three checks pass, desk runs /exit, the sync releases the lease, and laptop resumes the session with the same id in a new tab"></p>

For Claude Code sessions. Before anything moves, Daneel checks that the agent is idle, that the input box is empty, that the project has no uncommitted or unpushed work, and that the target has the project at the same path and commit. Then the session exits on the source, a lease-based sync of the session files uploads it and releases its lease, and the target resumes it with the same session id (`claude -r <id>`) in a new tab, after printing a handoff card. Uncommitted work, local branches, per-machine MCP servers and a turn in progress do not travel. If the lease cannot be released in time, the target opens a copy under a visible name instead of writing twice: nothing is lost.

### End sessions on one machine and continue them on another

<p align="center"><img src="docs/diagrams/shutdown-continue.svg" width="880" alt="desk ends its three sessions and uploads them; they reopen as tabs on laptop while laptop's own sessions keep running"></p>

When you end a Claude Code session on one machine, or close its tab, the sync uploads it and releases its lease, and your other machines list it among the sessions seen to end, with *continue here*; the ones you pick reopen as new tabs with the same session ids. The list is what each machine's service saw end since it started (it says since when), so a session that ended while nobody was watching, or before a restart, is not on it. The machine they ended on must still answer when you continue them: one that is asleep or off is never continued from, since a suspended machine may still have its sessions open, and its rows say so. So end the sessions and continue them before you shut that machine down. A session whose lease is still held is not taken: the panel says who holds it, and nothing opens.

### The same session on two machines

<p align="center"><img src="docs/diagrams/already-open.svg" width="880" alt="A session open on desk is opened from laptop: view it from here, bring it here, or open a renamed copy with its own id"></p>

Daneel never lets two machines write the same session. When you open one that is already open elsewhere you choose: **view it from here** (a remote tab, nothing is copied), **take it over** (only when its agent is idle: it closes there first and resumes here with the same id), or **open a copy** under a name you pick, which gets its own id while the original is not touched.

### Continue from the phone

<p align="center"><img src="docs/diagrams/phone.svg" width="880" alt="Planned: an agent on desk asks a question, a self-hosted push notification reaches the phone, a fingerprint unlocks the SSH key and the answer is tapped"></p>

When an agent asks for something, a push notification arrives through a notification service you host yourself ([ntfy](https://ntfy.sh) is the candidate), also with the app closed. The SSH key lives in the phone's secure hardware and needs your fingerprint. The session opens in the narrow layout, as a client that does not resize your windows. **Caveat:** that holds only while a desktop client is attached to that tmux server; with no desktop attached, the phone's smaller size shrinks the windows, and the desktop restores them when it attaches again.

### Machines that sleep, go offline and come back

<p align="center"><img src="docs/diagrams/offline-wake.svg" width="880" alt="desk sleeps: its tabs on laptop are dimmed; the client retries with backoff until desk is online again"></p>

A machine that sleeps or drops off the network does not vanish: its last known tabs stay in your bar and in the panel, dimmed, with the age of the last snapshot. One missed answer shows nothing; after that its chip says how long it has been silent (or since when, with motion off), and once its last answer is older than `stale.after_s` it is off. A toast says when a machine is lost and when it is back. The client keeps trying with backoff: 0.5 s at first, growing to at most 120 s, reset after 60 s of stable connection, and it tries again 2 s after the machine you sit at wakes from its own suspend. With `tailscale.program` set, a machine that stopped answering and that tailscale says is offline shows as asleep or off since a time instead of lost, and if it had agents working or asking, a toast and a desktop notification say so at once ([configuration.md](docs/configuration.md)); without it, Daneel does not tell a machine that sleeps from one that failed. It does not wake machines.

## Plugins

Everything in this section is optional, **off by default**, and arrives after the core. The rule: the core keeps everything that grants access, moves data between machines or types into a pane; plugins only **see** what the core hands them inside a permission, and **propose**; the core **does**. Plugins are designed to run out of process (JSON-RPC over stdin/stdout) inside a sandbox: bubblewrap with no network, no home directory and no access to tmux or SSH sockets, plus Landlock, plus memory and CPU limits.

Every task that may call a model goes through one routing table: *this machine* first, then *a GPU on your own LAN*, then a *cloud API* only if you raise that task's data ceiling, with a warning. The global ceiling starts at `local`. Secrets are redacted before any call (best effort, so the defaults stay local), and an egress log records what left, where to and how many bytes, never the text.

| Plugin | What it sees | Risk in plain words | Where its data may go |
|---|---|---|---|
| Translation bubble | only what you select | a secret you select could leave this machine if you allow the cloud for this task | local · LAN · cloud if you allow it |
| Path preview and file actions | files you Alt+click, on any of your machines | it reads files; images and PDFs are parsed in a sandbox here; keys and credentials are never shown; pasting refuses places that run code later (`.git/`, `.claude/`, shell start-up files, `~/.ssh/`) | no model |
| Link preview | links you Alt+click or right-click | opening an unknown URL is visiting a hostile site: the preview is a text browser without JavaScript or a sandboxed WebKit window with a throwaway profile; nothing opens by itself; a remote `localhost` opens through a tunnel that closes with the preview; URLs with credentials are masked in logs | no model |
| Formatted viewer | the files you open in it | renderers parse files that may be hostile, so they run in the preview sandbox (no network, read-only, size and time limits); formatted Markdown never loads remote images or links by itself | no model |
| Compose and review | what you write in the compose window | you might paste a secret; it checks for secrets before anything is sent | local · LAN; cloud with a warning |
| Text actions, send to a session, clipboard across machines | your selection and its destination | typing commands into shells; escape sequences are stripped and a shell target with a newline needs confirmation | no model |
| Agent output mirror (translated) | everything agents print | code, paths and secrets that tools print | **local only** |
| Autocomplete | every key you type and your history | passwords typed in the wrong place; lines starting with a space are skipped | **local only** |
| Voice | the room while the talk key is held | misheard commands; dangerous actions (move, close, anything typed into a remote shell) need a key, because a TV can say "yes" | **local only** |
| Wake word | the microphone, always | an always-open microphone; audio is never saved | **local only** |
| Supervisor | from states and timings up to transcripts | it can be manipulated by text agents read; it suggests, never types; its notes say they may be wrong | `full` level **local only** |

Tasks that only ever use a local model (or a GPU on your LAN): the translated mirror of agent output, autocomplete, speech to text, voice intent, the wake word, the supervisor at its higher levels, commit messages from diffs and "explain this file".

## The AI-first CLI

<p align="center">
  <img src="docs/img/cli.png" width="880" alt="daneel ls --json, daneel doctor with one item that needs a person and exit code 3, daneel capabilities, and a move dry run refused with agent_busy">
</p>

The command line is the product; the panel, menus, voice and plugins all call the same registry of actions by id (`daneel act <id>`). It is designed to be driven by people and by AI agents alike (today: `--json`, the exit codes and `doctor`; not yet `act`, `capabilities` or `--skill`):

- **Every read has `--json`** and no side effects, wrapped in `{"v":1,"ok":…}`.
- **`--dry-run`** (with `--json` too) shows what would happen before it happens, for `config set`, `unset` and `import`, `snooze`, `unsnooze`, `new`, `group send` and `select send`; the other commands that change something refuse it, and a dry run for every change is planned.
- **Exit codes**: 0 ok, 1 error, 2 usage, **3 a person must act**, 4 partial. Error codes are stable and only ever added.
- **Nothing that grants access is automated**: accepting a host key, editing `authorized_keys`, VPN access rules, sudo or PAM, opening ports. `daneel doctor` prints the fix for a human and exits 3.
- **`daneel capabilities --json`** says which features are on or off and why, for example `feature_disabled` with the command that enables it.
- **`daneel --skill`** prints an embedded skill file that teaches an agent how to use the CLI. There is no MCP server: the CLI is the control channel.

Honest limit: an AI agent in your terminal runs as your Unix user, so the "person only" list is friction and guidance, not a security boundary.

## How it is built

- **Rust, standard library only** — no third-party crates in the published binary, `unsafe` in one small crate only, and everything heavy or security-sensitive (`ssh`, `curl`, `tmux`, `git`, bubblewrap, model servers) run as external programs, so SSH, TLS and cryptography stay in programs your distribution patches. The `daneel` binary is about 4.6 MB (stripped, x86_64 Linux, `nix build .#full`, measured 2026-12-25; it moves a little with every change).
- **tmux upstream first, no fork** — what has to change inside tmux is kept as small patches in [`nix/tmux-patches/`](nix/tmux-patches/README.md), under tmux's ISC licence, that could be proposed upstream; none of ours has been sent (one more is upstream's own fix, carried until its release). Daneel also runs on a tmux without them. Patches are written with an AI agent, and one is sent only after two AI models (one Claude, one DeepSeek) and then the owner have reviewed it.
- **Verification-first** — tests in layers from static checks to real tmux on private sockets, several fake hosts on one machine, NixOS VMs and real machines; tests never touch a live tmux server.

Details, the test layers and the crate layout: [docs/design.md](docs/design.md).

## Status and roadmap

**What works today**, in the lab: real tmux 3.8a servers, several fake hosts on one machine and a NixOS virtual machine.

- **`daneel ls`** lists the tmux panes of every machine with the state of their agents, for people, for programs (`--json`) or for `fzf`. **`daneel doctor`** checks the configuration and every machine and says what a person has to fix.
- **The service** (`daneel client run`) asks every machine over SSH every 2 seconds; a frozen one does not delay the others. Its key can be limited on each host to reading the list of panes.
- **The bar**: the service pushes one line into your tmux (how many agents wait, failed, finished or work, and which machines do not answer). *Measured* over loopback by `gate_d2_latency` in `tests/service.rs`, a measurement run by hand (it is ignored by the test run, so not part of the gate), which prints them: a change shows in 0.9 s (median) and in 1.8 s (95th percentile of 60 events); it fails when the 95th percentile is over 2.5 s. Asking a machine with 21 panes takes 0.44 % of one of its cores, not counting `sshd` (`gate_cost_of_a_poll` in `tests/agent.rs`, also run by hand).
- **The panel** (`daneel panel`): every machine's panes in the terminal, those that wait for somebody first, with a filter, your own keys and the last lines of the selected one (of another machine over your own ssh, once each time you choose it). <kbd>Enter</kbd> goes to a pane of the machine you are at, or opens one of another machine in a tab (so far only in the lab); <kbd>x</kbd> marks one as seen and the row menu's Rename… names its tab, on this machine or on another one over your own ssh. How close it is to the pictures: [docs/design-fidelity.md](docs/design-fidelity.md).
- **`daneel snooze`** takes an ask off the queue for 15 minutes, or `snooze.minutes` (<kbd>z</kbd> in the panel): it is still shown, with ◷ and when it comes back, but the bar does not count it and <kbd>prefix</kbd> <kbd>a</kbd> skips it; it ends as soon as that pane no longer asks, or asks for something of another kind. `daneel ls` still lists it; the counts of `ls --json` leave it out and give it apart (`snoozed`) when the running service answers, and count it as an ask when `ls` has to ask the machines itself. It lives in the client service of the machine you are at, so it works for the agents of every machine. It is kept in memory only: restarting the service (a deploy does) forgets every snooze; keeping them across a restart is not built.
- **`daneel export`** writes the history of a pane, of this machine or of another one over your own ssh login, into a file of yours (`daneel` in your downloads folder, 0700, never over another file), as text or with its colours, with what looks like a secret taken out: best effort, so read it before you send it outside home; the text of another machine is redacted here, on the way into the file. The dialog of the pictures comes next.
- **Menus, the palette and settings**: a right-click on a tab, a pane (where its program does not take the mouse), the counts, a host chip or the rest of the bar opens its menu; <kbd>prefix</kbd> <kbd>v</kbd> finds an action, or a tab by its name, its session or its folder; `daneel settings` changes the configuration in a popup. Tabs and sessions come from the service: while it is stopped the palette lists its actions only, and says so. A menu or question whose pane or tab ends while it is open stays drawn until <kbd>Esc</kbd>; what it offers then acts on nothing. <kbd>prefix</kbd> <kbd>a</kbd> goes to the next agent that needs you, on any machine, and <kbd>prefix</kbd> <kbd>b</kbd> back.
- **`daneel new --on HOST FOLDER PROGRAM`** starts Claude Code, OpenCode, Codex or a shell in a folder of that machine. A pane that newly asks or fails is a toast on the hosts line and a desktop notification (`notify.*`). **`daneel fix HOST`** says what to do about a host that refuses Daneel: its host key, its login, its agent.
- **Configuration** in TOML or JSON, changed by hand, with `daneel config` or by the Home Manager module. How to set it up: [docs/configuration.md](docs/configuration.md).

**What does not work yet**: it has only just reached its first real desktop, and nobody has used it for a day. Continue here (a session that ended on another machine, resumed here) is new and tested in the lab only; nothing moves a running session between machines, and there are no file previews, plugins or phone support. The inbox, by which a server you run hands texts to your machines' agents for you to paste, is built in part and off by default (`inbox.url`): the service reports to it and fetches and stores its orders, and the panel lists them; no key pastes one yet ([docs/inbox.md](docs/inbox.md)). Opening a pane of another machine in a tab, and `daneel new`, are tested in the lab only so far. Agent states need hooks of your own for now ([which pane options they write](docs/configuration.md#on-each-host)).

The phases:

- **R1a — see, read-only**: built, as above; what is left is to put it on real desktops.
- **R1b — join**: under way. Opening a pane of another machine in a tab, and closing it, is built and passes its tests, and so is its pill: that machine's chip and the state of the agent in the view, while the view's pane is the tab's active one. Views are in no save, and a restore of this machine's tmux brings the view tabs back where they were (with tmux-resurrect). A view whose pane is gone, or whose tmux there started again, finds its pane again by its agent's session or its window's name, or says it cannot; one whose host stopped answering tries again by itself when the service sees that host back (never after a refused login).
- **Later**: the full panel, moving a running session, the rest of sleep-aware hosts (asleep or off, with `tailscale.program`, is built), the phone, plugins, Windows and a container client, and a standalone client on a dedicated device.

Each phase with what "done" means: [docs/roadmap.md](docs/roadmap.md).

## Security and privacy

- **No SSH agent forwarding.** Daneel's connections run with `ForwardAgent=no`: a session opened from another machine never gets your local keys.
- **A key of its own for the background service, once you give it one.** By default the service that polls your machines logs in with your own ssh keys, and can do there whatever you can. Give it a key of its own (`ssh.identity`) and limit that key on each host to read-only commands ([how](docs/install.md#the-services-own-key)); views and changes use your own connection, from your own pane.
- **Nothing new listens on the network.** Between your machines, all traffic goes through the `sshd` you already run; the only other traffic is the inbox below, if you turn it on. No relay, no cloud, no account, no telemetry.
- **What can leave your machines, and only if you turn it on**: with `inbox.url`, the service tells an inbox server you run, by curl, this machine's name and which agent sessions run on it and in what state (a random id for each session, the agent, its state, since when and, for an ask, its kind; the window's name only with `inbox.report_window`; never a path, a title, the screen or the text of a question); it fetches the orders that wait there and their materials, and posts its claims and notices about them (an order's id with its state, or the reason it was refused) ([docs/inbox.md](docs/inbox.md)). Planned, not built: plugin calls to the providers you configure (cloud only per task, logged without content); push notifications, which would send the host name, the session name and a short message to the ntfy server you configure; and key presets fetched from a URL you give (`daneel keys` has only `check` today).
- **Untrusted input stays data.** Window names, titles, pane options and agent status messages can hold any text a program puts there; every field is validated and never used to build tmux command strings.
- **Plugins sandboxed by design.** Without a sandbox, a plugin running as your user could open the tmux socket and type on every machine; the plugin phase is done only when a sandboxed plugin cannot reach the tmux socket, `~/.ssh` or the network.
- What it does not protect: an unlocked client with an open session is as good as a shell on that machine. Read-only views (`attach -r`) protect against stray keys, not against a person with the same Unix user.

## Concepts and technologies

Every piece Daneel uses — private networks, SSH multiplexing, tmux views and window sizes, `wait-for`, OSC 7501, resurrect, leases, phones — explained for a reader who knows basic SSH: [docs/concepts.md](docs/concepts.md).

## FAQ

**Does it replace tmux?**

No. tmux runs your sessions exactly as now; Daneel adds a bar segment, a panel, a service that watches your other machines over SSH and a small command on each machine.

**Do I have to recreate my sessions or change how I start them?**

No. It works with the sessions you already have, including the ones resurrect and continuum restore.

**What happens if I open the same Claude Code session on two machines?**

You get a choice instead of two writers: view it where it runs, take it over (it closes on the other machine first and resumes here with the same id), or open a copy under a name you pick.

**Does it need Tailscale?**

No. It needs machines that reach each other's `sshd` over a network you trust. Do not open `sshd` to the internet for this.

**Can the phone shrink my desktop windows?**

Not while your desktop's own terminal is attached to that tmux server: the phone joins as a client that does not resize your windows and sees a crop. If no desktop client is attached, the phone's size wins and the windows shrink; the desktop restores them when it attaches again.

**Do I need the plugins or any AI?**

No. The core has no model and calls no AI service; every plugin is off by default.

**What does it show for OpenCode and Codex?**

None by itself yet, and no more does Claude Code: a hook of yours has to set the state ([which pane options](docs/configuration.md#on-each-host)). An OpenCode pane is listed as an agent, with no state until such a hook sets one; Codex is planned to show its state once tmux exposes OSC 7501 (expected in 3.9) and Daneel reads it. OpenCode sessions cannot be moved to another machine; the panel says so.

## Building from source

With [Nix](https://nixos.org), in a clone, on Linux (the flake's packages and checks are for x86_64 and aarch64 Linux only; on an Apple Silicon Mac it gives just the `nix develop` shell):

```sh
nix run . -- help           # the daneel command
nix build .#full            # the binary with everything
nix build .#thin            # the client build: today nearly the same as full, as the host's parts are still mostly empty
nix develop                 # Rust, tmux, OpenSSH and the test tools, at pinned versions
nix flake check             # the tests: real tmux on private sockets, several hosts on one machine
nix build .#vm-test         # the test in a NixOS virtual machine (needs KVM)
```

The repository holds code only: no host names, addresses, keys or per-machine settings, at any commit. Crate layout and the rules for contributions: [docs/design.md#repository-layout](docs/design.md#repository-layout).

## Compared with

Herdr, Rex, Atuin Threads, agent-deck, muxflow, claude-squad, tmux-ide, ccmux, Agent of Empires and Claude Code's agent view, each with its scope and how it differs: [docs/comparison.md](docs/comparison.md).

## Credits and licence

- **[tmux](https://github.com/tmux/tmux)** — the engine: sessions, grouped sessions, hooks, formats, popups.
- **[tmux-resurrect](https://github.com/tmux-plugins/tmux-resurrect)** and **[tmux-continuum](https://github.com/tmux-plugins/tmux-continuum)** — keeping sessions across restarts.
- **[Herdr](https://github.com/herdrdev/herdr)** (Apache-2.0) — ideas: the machine catalogue with online, reconnecting and attention states; the last known tree dimmed while a machine is offline; the narrow layout at 64 columns or less; the reconnect backoff; the seen/unseen state (kept per server here); the notification delay with recheck; capability-based protocol compatibility; resyncing from a fresh snapshot when events were lost. No code is copied.
- **[OpenSSH](https://www.openssh.com)** — the only transport.
- **[Claude Code](https://github.com/anthropics/claude-code)**, **[OpenCode](https://opencode.ai)** and **[Codex](https://github.com/openai/codex)** — the agents whose state is shown.
- **[whisper.cpp](https://github.com/ggml-org/whisper.cpp)**, **[llama.cpp](https://github.com/ggml-org/llama.cpp)**, **[bubblewrap](https://github.com/containers/bubblewrap)** and **[ntfy](https://ntfy.sh)** — external programs the optional parts call.

Licence: **GPL-3.0**, full text in [`LICENSE`](LICENSE). Copyright (C) 2026 akunito. Daneel is not affiliated with the tmux project, Herdr, Anthropic, the OpenCode authors or Tailscale; their names are trademarks of their owners. R. Daneel Olivaw is a character created by Isaac Asimov; this project is not affiliated with his estate.
