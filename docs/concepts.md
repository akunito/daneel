# Concepts and technologies

<p><a href="../README.md">← README</a> · <a href="design.md">Design</a> · <a href="concepts.md">Concepts</a> · <a href="roadmap.md">Roadmap</a> · <a href="comparison.md">Compared with</a> · <a href="concepts.es.md">Español</a></p>


This section explains the pieces Daneel uses or plans to use, for a reader who knows basic SSH and little else. They stack in five layers: a **private network** lets your machines reach each other; **SSH** runs over it and carries every byte; **tmux** on each machine holds the sessions; **coding agents** run inside tmux panes and report their state; **clients** (a desktop terminal, Windows, a container, a phone) show it all.

```
clients    any terminal · Windows Terminal (later) · container (later) · phone SSH app
             │  agent counts, host chips and pills in your own tmux bar
agents     Claude Code · OpenCode · Codex  ── hooks (or OSC 7501) put the state on their tmux pane
tmux       one server per machine → sessions → windows → panes; "views" = grouped sessions
SSH        OpenSSH with keys; one master connection per machine and role, many channels inside it
network    a tailnet (Tailscale or Headscale), or any VPN, or a LAN
```

## Daneel's own pieces

What of this is built today: [Status and roadmap](../README.md#status-and-roadmap).

- **`daneel-agent`** — a small command on every machine that hosts sessions, run over SSH. Its verbs are those its `hello` line announces (`CAPABILITIES` in `agent/daneel-agent`): `hello`, `snapshot`, `snapshot2` (the same panes, each with whether it is dead and whether its start command names an agent, as a flag), `view`, `history`, `new`, `new-check`, `dirs`, `close`, `seen`, `rename`, `unseen`, `retitle`, `unrename`, `look`, `peek` (with `peek-type`), `paste` and `put` (a file sent from your own machine, written into a new folder of its own under Daneel's state folder there, mode 0600, removed after 7 days; at most 32 MiB a file and 1 GiB in all), besides `forced`, which a restricted key runs, and `save-filter`, for tmux-resurrect; the move steps come later. It keeps no state and never starts a tmux server that is not running (see [Persistence](#persistence)). It can be installed, or streamed as a POSIX shell script over the SSH connection so a host needs nothing installed.
- **The Daneel client service** (`daneel client run`; the Home Manager module runs it as the systemd user service `daneel`) — on each machine you look from: polls every configured machine, keeps the latest snapshot in memory, serves it to the panel, the palette and `daneel status` through a local socket (`daneel ls` takes the running service's answer when every host's there is current, and otherwise asks the machines itself), and writes counts, chips and pills into your local tmux bar only when something changed. It is a service rather than part of the panel because the bar must update while the panel is closed.
- **`daneel panel`** — Daneel's own terminal UI (standard library only), in a tmux popup.
- **The protocol** — plain text lines over the SSH channel: a hello line that announces the host and its capabilities, full snapshots, `DOWN` when the tmux server is not running, `ERR`. Full snapshots, no diffs: *measured* about 160 bytes per pane. The tmux format strings that produce a snapshot are defined once and shared by the shell agent and the Rust parser.
- **A pure core behind ports** — the core never reads the clock, the network or tmux directly; it receives events and returns commands. That is what makes the fake tmux engine and the deterministic replays in [Verification-first development](design.md#verification-first-development) possible.

## Private network

- **Tailscale** — a mesh VPN built on WireGuard: every device gets a private address on your "tailnet" and talks to the others directly, end-to-end encrypted. In Daneel: the recommended network; with `tailscale.program` set, Daneel also reads which machines it says are online (below).
- **Headscale** — an open-source, self-hosted implementation of the Tailscale coordination server; the normal Tailscale apps connect to it. Works the same, for people who want no third-party account.
- **NAT traversal and DERP relays** — Tailscale opens direct connections between devices behind home routers or mobile networks; when it cannot, it sends the already-encrypted packets through a relay that sees only ciphertext. Nothing to configure; a remote tab over a relay just feels slower.
- **Tailnet ACLs** — the policy file says which device may reach which machine and port. Planned use: a client reaches only the `sshd` port of the machines that host sessions.
- **Online / last seen** — `tailscale status --json` lists every node with an `Online` flag (*measured* in about 10 ms). It is a hint, not a liveness test: after an abrupt suspend the flag can stay true for minutes (read in Headscale's code). Daneel reads it only with `tailscale.program` set, and only after an SSH poll of a host failed: once tailscale says that peer is offline, the host shows as asleep or off since a time, not as lost ([configuration.md](configuration.md), `tailscale.program`; `crates/daneel-client/src/asleep.rs`). It still keeps trying the machine over SSH, and a try to a machine that is off waits out its whole timeout.
- **Tagged and ephemeral nodes, userspace networking** — the planned container client joins as a tagged, ephemeral node (deleted some time after it goes offline) and connects through `ssh -o ProxyCommand='tailscale nc %h %p'`, without a kernel network interface.
- **Tailscale SSH** — not used. Plain OpenSSH with declared keys keeps one login path that works on any network, and the boundary stays a key you added on purpose.
- **Other networks** — plain WireGuard, another VPN or a home LAN all work. Daneel relies on short timeouts and its reconnect backoff on every network, Tailscale too.

| Option | What it is | For Daneel |
|---|---|---|
| Tailscale | WireGuard mesh, hosted coordination | recommended; its online hint is read with `tailscale.program` |
| Headscale | same apps, self-hosted coordination | same as Tailscale, no third-party account |
| WireGuard, other VPN | tunnels you configure yourself | works |
| Home LAN | machines on one network | works at home only |
| `sshd` open to the internet | every scanner reaches your `sshd` | not needed, not recommended |
| Relay or remote-control service | a vendor's cloud carries your session | avoided: your terminal traffic would leave your network |

## SSH

- **Keys and known hosts** — host keys are declared in configuration (for example NixOS `programs.ssh.knownHosts`), never accepted on first use: a background service cannot answer "are you sure you want to continue connecting?", and *measured*, `BatchMode=yes` to an undeclared host simply fails.
- **ControlMaster (multiplexing)** — one SSH connection (the master) carries many channels; a new `ssh` to the same host reuses it and skips the handshake. Daneel uses one for the service's polls (`ControlMaster=auto`, `ControlPersist=60`, a socket under a short hashed name, as the path must stay under 108 bytes); every tab of another machine is an SSH connection of its own (`-S none`, `ControlMaster=no`: `crates/daneel-transport/src/ssh.rs`), so a tab that ends takes no other with it.
- **One control path per role** — OpenSSH's control path (`%C`) does not include the key used, so a shared path could put a call of one key inside another key's master. Daneel's socket names include the host, the role (the service's polls, and one-off checks that always open a new connection) and the key (`ssh.identity`), and views use no master at all.
- **Keepalives** — `ServerAliveInterval` / `ServerAliveCountMax` make a client probe the connection and give up after a few missed answers, so a machine that suspended is noticed in seconds and its last state is shown dimmed.
- **Agent forwarding** — always off. *Measured*: tmux copies `SSH_AUTH_SOCK` into a session when a client attaches, so panes opened in a view would inherit the visitor's forwarded agent, and on hosts where `sudo` trusts the SSH agent that becomes sudo without a password.
- **Your ssh configuration, with the options that matter set on the command line** — Daneel's `ssh` reads your own ssh configuration unless `ssh.config` names another file (`ssh -F`), and sets on its command line the options that would change what it does (`BatchMode`, `StrictHostKeyChecking`, no forwarding, no `RemoteCommand` or `LocalCommand`, its keepalives and timeouts: `crates/daneel-transport/src/ssh.rs`), so most of what you set for interactive use cannot change it.
- **`sshd` settings that matter** — `ClientAliveInterval` / `ClientAliveCountMax` let the server drop clients that vanished; without them a phone that lost its signal can stay attached as a "ghost" for a long time and keep holding a window's size. Values too short cut legitimate long commands over flaky Wi-Fi, so pick them per host.
- **mosh** — optional, only for phones on bad networks; it needs UDP ports, does not forward an agent, and tmux already gives you scrollback and reconnection.

## tmux

tmux is the engine and stays the engine. These are the parts Daneel relies on.

- **Server, session, window, pane, client** — one tmux **server** per user and socket holds everything; a **session** is a named set of **windows** (the tabs in your bar); a window is split into **panes**; a **client** is a terminal attached to a session. Every remote tab you open is one more client on the other machine's server.
- **The socket** — the agent always names the socket with an absolute path, because a non-interactive SSH login may not carry the variables that point tmux at your usual socket, and tmux would quietly talk to another, empty server (*measured*).
- **Sessions of their own as "views"** — each remote tab is a short-lived session of its own on the other machine (`_dnl_` and a number), into which the agent links the one window you chose (`link-window`), with its status bar off and no prefix key; the session's own `client-detached` hook ends it when its client goes (`view` in `agent/daneel-agent`).
- **Window size and views** — with `window-size latest`, a client attached with `-f ignore-size` is left out of the size calculation, but only while another client **without** `ignore-size` is attached (read in tmux's `resize.c` and measured). So a view is a client that does not resize the desktop's windows while the desktop's own terminal is attached (it can still type); if nobody else is attached, the view's size wins, and the desktop restores its size when it attaches again. "Take control" is `refresh-client -f '!ignore-size'` (*measured*). A Peek is such a client too: on a machine where no terminal is attached, the peeked window takes the Peek's size while it is open and keeps it after, until a terminal attaches there; a view of the same pane that is open while the Peek is open is drawn at that size (seen in a release check, not pinned).
- **Read-only is not a boundary** — `attach -r` stops stray keys, but the same Unix user can lift the flag (*measured*). Only `server-access` separates Unix users.
- **A read-only client and `send-keys`** — while a View only tab or a Peek of a pane is open, Daneel's client is attached read-only on that machine, and tmux refuses `send-keys` without `-c` there ("client is read-only") whenever it takes that client for the command's: the most recently active one, which ours often is, as you are at your own desk (*measured* on 3.8a; tests/view.rs pins it). A Peek of a pane of this machine does the same here, for as long as it is open. A script on that machine that drives a pane sends keys with `send-keys -c <a client of its own>`, or text with `set-buffer` then `paste-buffer -d -t <pane>`, which works whatever is attached (a newline in it is Enter; both *measured* once, not pinned). Do not leave a View only tab or a Peek open on a server whose panes something drives by `send-keys`.
- **Peek is no longer read-only by nature** — with an agent that lists `peek-type`, `i` in a Peek lets your own keys through to the pane, in the same popup, over your own login only (the restricted key still refuses `peek`). Daneel presses nothing itself. tmux on that machine checks every key against what the pane was when you pressed `i`: the window's active pane, on that server, open, not in copy mode, not synchronised, the same program and conversation, its agent's state of the same kind (at its prompt, each kind of question, working, in error, none). A key that fails it reaches nothing and the Peek is read-only again; your tmux prefix stops typing (`C-]` when you have none), so Esc still reaches the agent. A new typing client drops every key for 0.3 s, so keys typed ahead are not sent. **The hole that is left** (*measured* on 3.8a): inside one bracketed paste only its first and last markers pass the check, so when the pane changes in the middle of a paste, the rest of that paste still arrives, a line end in it too; and a paste that your terminal begins and never ends keeps the check off until its end comes (tmux 3.8a gives up on a paste only when a client first connects). A paste or a click is never let through any other way: tmux passes those on before any key table, but never for a read-only client, so the first 0.3 s are a read-only client and the stop key or a key that fails the check make the client read-only before anything else; while typing, clicks go through the key table, which lets none through. And while you type, anything opened on your client on that machine takes your keys before any key table, so the check never sees them: a popup, a menu, a prompt or a pane that captures every key (tmux 3.8a gives them the keys first). A tmux command run there without naming a client goes to the most recently active one, which may be yours. None of this reaches the pane you are answering, but what you type then goes to whatever was opened; it needs someone on that machine to open it. The popup's border shows Peek's read-only keys, drawn when it opens; while you type, the status line inside says TYPING and names the stop key, and every other key, Enter and Esc too, goes to the agent. Two questions of the same kind, one answered elsewhere and the next shown at once, look the same to tmux.
- **A view's session and commands without `-t`** — every view is a session of its own on the other machine (`_dnl_N`), attached, so it is often the most recently active one there, and a tmux command run outside tmux without `-t` goes to it: `tmux new-window` made its window in the view's session, and it went with the view (*measured* on 3.8a; tmux 3.8a has no way to leave a session out of that choice). Scripts there name their session or pane with `-t`.
- **A view whose agent was killed** — an agent killed outright on the other machine (SIGKILL, out of memory) cannot end its view: its sinks (`_dnl_N_25` … the sessions a View only or Peek keeps for its keys) stay there, and the view's own session (`_dnl_N`) too unless tmux ended it as its client went (both seen), unattached, holding the window linked, and show in `tmux ls` and choose-tree (*measured* on 3.8a). The next view there ends them: each holds its agent's pid, and one whose agent is gone and that no client is attached to is ended as its agent would have. One left by an older agent holds no pid and stays until that server ends.
- **`update-environment` and `attach -E`** — when a client attaches, tmux copies variables such as `SSH_AUTH_SOCK` from the client into the session; `-E` skips that. Views are created with `-E`, so attaching from another machine never changes the environment of your panes (*measured*: a plain remote attach left the session pointing at the visitor after it left).
- **User options (`@name`)** — free-form variables on a pane, window or session. Agents' hooks write their state there (`@claude`); a view tab takes the other machine's from the title its view writes, and marks its window with `@daneel_host`. Any program in a pane can write these too, so they are validated as untrusted text.
- **Hooks and the notification queue** — hooks are arrays, so Daneel uses its own indexes and leaves yours alone. A `run-shell` without `-b` in a notification hook stalls tmux's single notification queue (*measured*: 1222 ms), so Daneel's hooks never block.
- **`wait-for` is a parity latch, not a counter** — `tmux wait-for -S <channel>` wakes a waiter; with nobody waiting, one signal is kept for the next waiter, but a **second** signal with nobody waiting cancels the first (1 and 3 signals wake, 2 and 4 do not; *measured*, same on 3.8a and master). It therefore cannot be used as a reliable latch, and Daneel does not use it as one: the first release polls, and a push channel is chosen later by measurement (a non-blocking FIFO, a control-mode client, or OSC 7501 format subscriptions in tmux's development version, expected in 3.9). A one-line upstream patch would make `wait-for` usable, and is proposed only if push ends up needing it.
- **Control mode (`tmux -C`)** — a text protocol in which tmux reports events to a program. One catch, *measured*: a control client fires `client-attached` / `client-detached` hooks like any client, so anything hooked to those (restores, saves) must filter on `#{client_control_mode}`.
- **Popups and floating panes** — `display-popup` opens a box over the current window. Floating panes arrived in tmux 3.7 (moved and resized with the mouse only) and became fully usable in 3.8; in tmux's development version (expected in 3.9) popups themselves become modal floating panes. The panel opens in a popup; on 3.8 and newer a pinned helper, such as a translation, can live in a floating pane.
- **Nesting** — a remote tab is a tmux client running inside a pane of your local tmux. The view has no prefix, so your prefix key goes to your local tmux.
- **OSC 7501** — the program status protocol: a program writes its state (`idle`, `working`, `done`, `blocked` with a kind, `error`) as an escape sequence. tmux's development version (expected in 3.9) parses it and exposes `#{pane_program_state}` (absent from 3.8a, read in its code); Daneel uses the same vocabulary from day one and reads the agents' hooks on 3.8. The message field is untrusted text.
- **Version pinning and restarts** — a tmux server keeps the binary it started with, so every upgrade is a server restart on each machine. tmux 3.8 reads 3.7 layouts but 3.7 cannot read layouts saved by 3.8, so going back after a 3.8 save loses layouts. Pin one version everywhere and test a full restore on a private server first.

## Persistence

- **tmux-resurrect and tmux-continuum** — resurrect saves sessions, windows, panes, layouts, folders and chosen programs to a file and restores them; continuum saves every few minutes and restores when the tmux server starts. The sessions you see are the ones these restore.
- **Agent sessions per pane** — a hook stores each pane's Claude Code session id on the pane; after a reboot the restore runs `claude --resume <id>` there instead of a blank agent. Planned in `integrations/claude-code/`; your own hook works too if it writes the same pane option.
- **Never start a server by looking** — starting a tmux server triggers continuum's restore, which resumes every saved agent. `snapshot` answers `DOWN` instead of starting tmux; only an explicit action starts it.
- **Keeping views out of saves** — resurrect saves grouped sessions too and restores them as permanent sessions; it can even pick a view as a group's "original" (reproduced on the prototypes). Daneel ships one filter for resurrect's save (`daneel-agent save-filter`, at its post-save-layout hook, before the user's own hook there) that drops the view rows, so a save with views open is the same save minus the view rows. The same save writes Daneel's own record of the view tabs, and a step in front of resurrect's post-restore-all hook brings them back after a restore. Close view ends the view's client there outright, so that none of the user's hooks runs there; where the agent there cannot (see the configuration's views for when), the view ends by a hangup as before, and a hook of the user's may run.

## Coding agents

- **Claude Code sessions** — each conversation has a session id (a UUID) and a transcript file. `claude --resume <id>` continues it; `--fork-session` continues a copy under a new id. The session id identifies an agent across machines; pane numbers restart with the tmux server and are not used for that.
- **Hooks that report state** — Claude Code runs your commands on events (a prompt submitted, a permission requested, the turn finished, the session ended); a small hook turns them into the state on the pane; OpenCode does the same through a plugin. Daneel plans to ship both, in `integrations/claude-code/` and `integrations/opencode/`, and you can use your own as long as they write the same pane options. Agents that speak OSC 7501 report it directly in tmux's development version (expected in 3.9).
- **Screen checks** — a fallback, planned only for panes stuck in "working" or "asks" for several minutes, to clear a state the hooks left behind.
- **OpenCode sessions** — kept in a local database that also holds account data, so it is never copied; states are shown, moving OpenCode sessions is refused with a clear reason.

## Session sync and moving

Moving a Claude Code session needs its files on both machines and a rule that only one machine writes them.

- **Hub** — one always-on machine every other machine reaches over SSH; it holds the latest copy of each session's files. Daneel can use an existing lease-based sync tool through a command adapter, and plans an optional built-in hub. With sync set to `none`, move reports `feature_disabled`.
- **Lease** — a lock per session id, held on the hub by one machine at a time: only the holder writes that transcript. A lease has a TTL, so the lease of a machine that died expires on its own.
- **Release on exit and shutdown** — ending the agent uploads its files and then releases the lease; a clean shutdown does the same.
- **Fork when it is open elsewhere** — resuming a session whose lease another machine holds never writes to it: you get a copy with a new id and a visible name. This is how "never two writers" holds.
- **Checked before typing** — a session id is checked against the UUID pattern before it is typed into a remote shell; anything else would be command injection between machines.

| Travels | Does not travel |
|---|---|
| the transcript (the whole conversation) | rewind checkpoints, which stay on the source |
| tool calls and their results, as recorded | uncommitted code and local branches |
| the session id and its name | MCP servers configured on one machine only, and their credentials |
| | permissions granted for that one session, a turn in progress, background jobs |

## Desktop and terminals

- **Terminals** — any terminal that runs tmux. `TERM` inside tmux is tmux's `default-terminal`, so a remote host never needs your terminal's own terminfo entry; Daneel sets `TERM` explicitly on its views.
- **Truecolor and Shift+Enter** — 24-bit colour passes through nested tmux when declared; Shift+Enter as `ESC [13;2u` crossed two nested tmux servers intact (*measured*).
- **OSC 52 clipboard** — lets a program set your local clipboard. tmux sends it to every client showing the pane, so a copy in a shared window lands on the clipboard of every client showing it. A Daneel view of another machine's pane lets none through: neither a clipboard write nor a passthrough (`DCS tmux;`) of a program there reaches your tmux or your terminal; no DCS of the other machine passes, so sixel images do not show in a view (*measured*: without the filter both did, whatever the view's `TERM`). It is a deny list: the clipboard write, every DCS, APC, PM, SOS and screen's rename string go, and everything else passes, OSC 8 links, titles and progress (OSC 9;4) among them. A string that never ends is over 5 s after it began, as tmux ends one (*measured*: before, an unended `ESC P q` from the other machine left the view showing nothing more, for good).
- **Focus events** — a pane counts as focused if any focused client shows it. This is one reason "seen" is kept per server: focus is not reported reliably per client (phones and ghost clients often report none).
- **Character widths** — the width that counts is tmux's own, so Daneel calibrates its tables against the server with `display -p '#{w:…}'` instead of trusting the C library.

## Power and availability

- **Suspend schedule with RTC wake** — a system timer suspends a machine in the evening and the real-time clock wakes it; an inhibitor can keep it awake while an agent works. That is the machine's own setup, not Daneel's: Daneel neither suspends nor holds a machine awake.
- **Wake-on-LAN** — a "magic packet" wakes a machine that is asleep or off; it usually needs a wired network card, and from outside the LAN something on the LAN must send it. Daneel does not send one.

## Mobile clients

- **Thin client** — the phone runs no plugins and hosts no sessions; it views and answers over SSH inside your private network.
- **Hardware-backed keys** — the Android Keystore keeps the private key in secure hardware; some phones only support ECDSA P-256 there. A fingerprint can be required to use the key.
- **Push notifications** — [ntfy](https://ntfy.sh) is a notification server you can host yourself; its app receives messages with the app closed and without Google's push service. The notification text (host, session, a short message) goes to the server you configure.
- **Why not a cloud remote-control service** — vendor remote-control features relay your session through the vendor's servers; Daneel keeps the traffic in your own network and works for any program in a tmux pane.

## Packaging

- **Nix flake and Home Manager module** — the flake builds Daneel; the Home Manager module installs it per user, writes its configuration and runs the service that watches the hosts, and offers the keys and bar lines for your tmux configuration to use; it does nothing until you enable it. Host names, keys and per-machine settings live in your own config, never in this repository.
- **TOML configuration** — layered (defaults, `config.toml`, `config.d/*.toml`, a per-machine section, `local.toml`); secrets only by reference (a file, an environment variable or a command), never inline. The first release reads JSON generated by the Home Manager module with the same tree of keys.
- **Hooks keep their paths** — a running tmux server keeps the hook commands it was given; after an update the new ones are re-applied on activation, so the bar changes reach a running server without a restart. The bar also records its own undo in the server (`@daneel_undo`), which the next load runs first when it is another generation, so that a rollback leaves no key, hook or format of the newer one. What a person set in the meantime stays, a key bound over one of Daneel's too.
