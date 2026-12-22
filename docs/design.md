# Design

<p><a href="../README.md">← README</a> · <a href="design.md">Design</a> · <a href="concepts.md">Concepts</a> · <a href="roadmap.md">Roadmap</a> · <a href="comparison.md">Compared with</a> · <a href="design.es.md">Español</a></p>

How Daneel is built and checked. This is the whole design, of which a part exists: [what works today](../README.md#status-and-roadmap).

## Rust, standard library only, and the heavy parts as external programs

Daneel is one Rust workspace with **no third-party crates** in the published binary: only `std`, plus `extern "C"` declarations of a few libc functions, all in one crate (`daneel-sys`), the only place where `unsafe` is allowed. `nix flake check` fails if `Cargo.lock` gains a registry or git package. Small, stable pieces are written in-house: JSON, a full TOML parser with a lossless editor, argument parsing, the event loop, a terminal UI renderer and input parser, plain HTTP/1.1 for local model servers.

Everything that is heavy, security-sensitive or already solved runs as an **external program** with an argv (never a shell string): `ssh` for every connection, `curl` for HTTPS (URL, headers and keys go through its stdin, never argv), `tmux`, `rsync`, `git`, `tar`, `sha256sum`, `bubblewrap` for the plugin sandbox, `pw-record` / `arecord` for audio, and local model servers such as [whisper.cpp](https://github.com/ggml-org/whisper.cpp) and [llama.cpp](https://github.com/ggml-org/llama.cpp). Why:

- **Security updates without rebuilding Daneel** — SSH, TLS and cryptography stay in programs your distribution audits and patches; Daneel does not reimplement them.
- **Keys and their memory stay outside Daneel's process** — `ssh` and `curl` hold the key material, Daneel never loads it, so a memory-disclosure bug in Daneel cannot leak it. Daneel runs as your Unix user, so this is not a sandbox: a bug that lets someone run code as you can still read your files.
- **Failures stay isolated** — a crashing model server or a hung connection is a child process with a timeout, not a crash of the bar.
- **Size and start-up** — *measured* in a container benchmark of the same small TUI: 294 KB binary, +0.12 ms start-up and 1.9 MB of memory at rest with `std` only, against 549 KB, +0.48 ms and 71 crates with a popular TUI crate stack.

The same code builds two binaries: a **thin client** (for a container, a phone's Linux userland or any machine that hosts no agents) and a **full node** that also hosts sessions and syncs them. Which one runs is set by configuration, never by host name.

## tmux upstream first, no fork

tmux stays the engine, and Daneel will not fork it. When something can only be fixed inside tmux, the fix is proposed **upstream**, one topic per patch, with a case that reproduces the problem written in the style of tmux's own `regress/` tests, a man page change, a change-log entry and one sentence on why it is useful beyond this project.

To be plain about how that work is done, for tmux's maintainers and everyone else: much of Daneel's code is written by an AI coding agent (Claude) under the owner's direction, and so would be any tmux patch. Each patch then gets two independent reviews by AI models (one Claude, one DeepSeek), both briefed to judge it from the point of view of tmux's maintainers; every finding is checked in the code; the patch is built and tested against the latest tmux release and against master; and it is sent upstream only after the owner has reviewed it and agrees. AI-assisted, AI-reviewed, human-approved.

The patches live in their own directory of this repository, `tmux-patches/`, under tmux's own ISC licence rather than the GPL, so they can be submitted as they are. Upstream comes first: a patch is carried as a short patch list on top of the latest tmux release only until upstream ships it, and then it leaves the list.

Today almost nothing needs a patch: the design is meant to work on stock tmux 3.8a. The candidates are a one-line change to `wait-for` (needed only if live push ends up using it, see [Concepts](concepts.md#tmux)) and an optional mouse-movement binding that would allow a real hover preview. Every tmux upgrade restarts the tmux server on each machine, so upgrades are planned, not automatic.

## Verification-first development

The design was reviewed by several independent AI audits (each finding checked in the plan and the code before it was applied) before a line of product code exists, and the tests are designed alongside it. Each check runs in the cheapest layer that can see the defect, and every defect found higher up leaves a regression test in the lowest layer that reproduces it:

| Layer | What runs |
|---|---|
| L0 static | format, lints, the crate graph (no registry crates; host-only crates never in the thin client; `unsafe` in one crate only) |
| L1 unit and properties | unit tests, golden frames, the TOML (toml-test) and JSON corpora, property tests with saved failing seeds, random-input tests, and a secret-redactor corpus that keeps every bypass an audit found |
| L1r replay | recorded inputs to the pure core with a fake clock: waits, retries and lease timeouts replayed deterministically |
| L2 real tmux | real tmux servers on private sockets, on tmux 3.8a; panel frames captured through an outer tmux |
| L2.5 several hosts on one machine | one unprivileged `sshd` per fake host on loopback plus one private tmux server per host; freezing a host is a `SIGSTOP`, a crash is a killed connection: multi-host scenarios in seconds, no second machine |
| L3 terminal and desktop | a headless nested compositor running a real terminal, tmux and Daneel: clipboard, notifications, real key encoding |
| L4 virtual machines | NixOS VM tests with two or three nodes: reboots, network loss, clock skew, mixed versions |
| L5 real machines | two real machines over the private network, in a separate test namespace |
| L6, L7, L8 | phone over adb, a Windows VM, and weekly compatibility runs against tmux master |

What exists today, and where it runs:

- L0, L1, L2 and L2.5 run in `nix flake check`, on the one supported tmux (3.8a), with the lab's own home, and decoys of what a developer's machine has and no test may touch: a tmux server at the default socket, an installed agent (`scripts/check-lab-hermetic`). The gate builds the commit, not the working tree, and the pre-push hook lets a commit out on the record of that run: nothing is tested twice. The next tmux is a candidate whose checks run on demand, never in the gate (`docs/tmux-versions.md`).
- In L1, property tests with saved seeds exist for the panel, the palette and the rename editor (`crates/daneel-tui/src/props.rs`), and property tests without one yet for the JSON parser; random-input tests for the terminal input parser and the secret redactor; one table of hostile names for every way Daneel passes them on (`tests/hostile.rs`). Mutation testing covers the secret redactor and shell quoting: `scripts/check-mutants` (about half an hour on a laptop, so in a night window, not in a hook) fails when a mutant survives that `nix/mutants-baseline.txt` does not list (24 today, each judged equivalent, unreachable or not worth a test); the flake checks its comparison, with a new survivor as the negative.
- One L4 test exists (`nix build .#vm-test`, two NixOS virtual machines) and runs by hand: it needs KVM.
- L1r, L3 and L5 to L8 do not exist yet.

Two rules matter more than the table. A test in L0–L2 that passes on a retry is a test bug fixed in the same cycle, not something to quarantine. And tests never touch a live tmux server: every probe uses an absolute private socket, and a leak check fails the run if anything is left in the real tmux directory. For the same reason, development and the test lab run on a separate machine, not on the one used for daily work. *Measured* while designing: a private tmux server starts in 6.6–8.0 ms (median), so hundreds of real-tmux tests stay fast.

## Repository layout

The crates of the router, the plugins, voice, sync, host side, hub and providers are still empty, and `integrations/`, `tmux-patches/` and `EXCEPTIONS.md` do not exist yet:

| Path | What |
|---|---|
| `crates/daneel-sys` | the only `unsafe` code: a few libc calls with exact C types |
| `crates/daneel-json`, `daneel-toml` | JSON and a full TOML parser with a lossless editor |
| `crates/daneel-core` | state model, action registry, config tree, i18n catalogue, error codes, the pure core |
| `crates/daneel-proto`, `daneel-engine`, `daneel-transport` | protocol and tmux formats, the tmux adapter plus a fake engine, SSH masters per role |
| `crates/daneel-infra` | providers: host inventory, liveness, notifications, wake, persistence, each with a `none` option |
| `crates/daneel-term`, `daneel-tui`, `daneel-client` | terminal input and output, the panel, the client service |
| `crates/daneel-router`, `daneel-plugins`, `daneel-voice` | routing matrix, plugin host and sandbox, voice |
| `crates/daneel-sync`, `daneel-host`, `daneel-hub-shell` | full-node only: sync adapter, host side, the optional hub's forced command |
| `crates/daneel-cli` | the `daneel` binary |
| `agent/daneel-agent` `save-filter` | the resurrect save filter that keeps views out of saves (in the agent, as every host has it) |
| `integrations/claude-code/` | planned: the Claude Code hook that writes the agent state on its pane, and the resume step of the restore |
| `integrations/opencode/` | planned: the OpenCode plugin that writes the agent state on its pane |
| `tmux-patches/` | patches proposed to tmux, under tmux's ISC licence |
| `nix/` | flake outputs and the Home Manager module, all options off by default |
| `tests/` | private-socket tmux tests, multi-host loopback tests, NixOS VM tests |
| `EXCEPTIONS.md` | every external program Daneel calls: why, minimum version, how secrets are passed, what happens without it |

Rules for this repository:

- **Code only.** No user configuration lives here: host names, addresses, keys and per-machine settings belong to the consumer's own config. The repository must stay publishable at any commit.
- Nothing secret, nothing personal, no machine-specific paths in code or tests; tests use throwaway tmux servers on private sockets.
- Commits that touch persistence (save and restore) or the agent-state hooks need a test that runs on a private tmux server.
- tmux patches live in `tmux-patches/` under tmux's ISC licence; the rest of the repository is GPL-3.0.
