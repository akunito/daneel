# Daneel: rules for agents

## Publishable at every commit
The repository is public. Nothing private goes into code, comments, configs, test fixtures, file names or commit messages: no IP addresses, ports of real services, user names, home paths, real host names, people's names, employers, ticket ids, private project names or e-mail addresses. Use neutral placeholders (`host-a`, `host-b`, `example.org`). `scripts/scan-private-terms` runs in the pre-commit hook with the generic patterns of `.private-terms.example` plus the owner's own `.private-terms` (gitignored, never committed).

## Rust std only
- Zero third-party crates, from crates.io or git, in any build. Small stable pieces (JSON, TOML, args, TUI) are written here; anything that is cryptography, TLS, SSH or a model runs as an external process (`ssh`, `tmux`, `curl`, `sha256sum`, …) with an argv and no shell.
- `unsafe` lives only in `daneel-sys`, with exact C types; every other crate inherits `[workspace.lints]` (`unsafe_code = "forbid"`).
- Every crate has a role (common, client, full-only, hub-only, binary, test-only). The role table is in `scripts/check-crate-graph`; a new crate is added there first. Thin builds never link `daneel-sync`, `daneel-host` or `daneel-hub-shell`; `daneel-hub-shell` never links `daneel-core` or `daneel-toml`.
- `testkit` exists only in lab builds. Releases are built with `-p <one package>` (a workspace build unifies features); `scripts/check-release-guard` and the crate-graph check enforce it.
- macOS too (DD24): no Linux-only call or path (`/proc`, `prctl`, memfd) without a `cfg(target_os = "macos")` path beside it; values that differ live in `daneel-sys`, each with a test in `crates/daneel-sys/tests/values.rs`. `scripts/check-darwin` compiles for both Macs.
- The release profile uses `panic = "abort"`, so a panic dumps core: return an error code instead (for example when there is no tty).

## Never the live tmux server
- Every tmux command in tests and probes uses `-S <absolute short path>` under the lab root (outside `/run/user/$UID/tmux-$UID/`), `-f /dev/null` or a given config, and `default-shell /bin/sh`. Never `-L`, never the default socket.
- Use `lab/tmux-lab.sh` (`dtl_start`, `dtl_stop`, `dtl_leak_check`); one-off probes follow the same rules and end with `kill-server` and removing the socket. A shell lab's server is ended by any later `dtl_start` an hour after its starter (the shell that called `dtl_start`) is gone: a probe kept across tool calls for longer sets `DTL_OWNER` to a pid that lives as long.
- Run `lab/check-live-tmux-dir` after every test run and every probe; it fails on a stray socket in the live tmux dirs or a stray tmux lock in the runtime dir.
- The lab has its own HOME and XDG_* (`daneel_lab::lab_env`, `dtl_start`): whatever starts a tmux server or a shell for a test gets them, never the developer's. `scripts/check-lab-hermetic` runs the tests with empty canaries and fails when anything lands there (in `checks.test`, with a negative check).

## Verification first
- Every version is pinned: `flake.lock` is committed, and `nix/versions.txt` lists what each tool must be; `checks.versions` fails when a bump changes one without saying so there. A bump is a commit of its own, decided, never a side effect of another change; that goes for new tools and inputs too. A flake that uses this one must not make its inputs follow its own (`inputs.daneel.inputs.nixpkgs.follows`). One tmux is supported and developed on: `tmuxSupported` in `flake.nix` (3.8a now, fetched by hash, with the patches of `nix/tmux-patches`, exported as `lib.tmux`); the gate runs on it. The bar check also runs on the same version without those patches (`STOCK_TMUX`), because a user may have it. The next one is a candidate (`tmux-next`, `.#candidate.*`), in the gate only as the server of another version that three tests need (while there is no candidate: the version just left); moving to it is `scripts/tmux-upgrade`, then one bump with the configuration's pin.
- Toolchains come from `nix develop` only; nothing is installed on the host. `nix flake check` is the gate; the pre-commit hook (`git config core.hooksPath .githooks`) runs the fast part.
- Work in cycles: change, test, read the output (not just the exit code), adjust, until the result is the expected one. A skipped test is never green.
- A test whose verdict rests on wall time (a bound in ms, "within one poll", calls counted over seconds, a host timeout) is listed in `tests/timed.txt`: checks.test and checks.test-service skip it (`--skip NAME --exact`), checks.timed runs the list one test at a time on a quiet machine (`scripts/timed-inside`: the 1-minute load under 1 a CPU, read between files, 180 s of waiting at most, else `timed: too busy`, exit 75, no verdict; a red stays a red). `tests/guards.rs` refuses a wall-time assertion in `tests/` or `crates/` that is neither in the list nor, with its reason, in `UNTIMED_BOUNDS`; a pure lower bound (`took >= …`) needs neither. A plain `nix flake check` shows a machine too busy as a red with that line in it: once it is quieter, `nix build .#checks.<system>.timed`, then the check again.
- A new or changed driven test runs 20 rounds on two busy CPUs before it lands: `scripts/slow-rounds 20 'FILE:FILTER'` (on a builder: DANEEL_BUILDERS). Its keys name the screen they wait for: `Server::press_when`; `tests/guards.rs` counts the calls that do not, the older helpers' too, and the count only goes down.
- Every guard ships with a negative test proving it can fail. A test that passes on retry is a test bug, fixed in the same cycle.
- Claims about tmux, OpenSSH or any tool are measured against the installed version, and the measurement is written down where it is used.

## Writing code
- Performance first: no allocation in getters or per call on hot paths, no collection built per call, cached work instead of repeated work. Measure before optimising and say what was measured.
- Comments only for what a future session needs: a decision and its reason, a measured gotcha (kept verbatim), a constraint the code does not show.
- Never hard-wrap prose in Markdown, messages or docs: one paragraph, one line.
- After any `cargo fmt`, read a Rust file again before the next exact-text edit of it: rustfmt reflows lines, and an exact-text edit against the old layout misses (about twenty such misses in one day of work).
- A gate's output goes to a file, never through `| tail` or `| head`: the exit code and the failing line get lost. `scripts/flake-check` writes its log and prints the path and a summary.

## Delegating to an external model (DeepSeek)
- Bulk work goes to a DeepSeek worker: a change over more than 3 files, or a mechanical key-by-key change. It runs sandboxed, writing only in a git worktree of its own, one writing worker a tree.
- The brief: the task in the project's words, the files to read, what not to touch, the tests to add; for a review, the diff in the prompt. Its commands use no pipes. Read its answer even when it reports an error (a refused read-only command makes it report one), then the list of changed paths it prints and the diff, before building anything; check that no key or token was written.
- It cannot build here: build, test and audit what it wrote, and commit it yourself.
- What stays with the main model, never delegated, even when the change is bulk: `agent/daneel-agent` (the forced command), `crates/daneel-transport` and key setup (`fix`), the OSC 52 and passthrough filter, anything that runs a command on another host, and redaction. A delegated diff that touches one of these anyway is not merged: that part is redone by the main model and audited.

## Commands
```sh
nix develop                      # cargo, rustc, clippy, rustfmt, tmux, openssh, shellcheck, cargo-mutants, jq
cargo build --workspace
cargo test --workspace           # DANEEL_REQUIRE_TMUX=1, _SSHD=1, _SHELLS=1 turn a missing tool into a failure
scripts/check-crate-graph
scripts/check-darwin             # clippy for aarch64- and x86_64-apple-darwin (about a minute)
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
nix flake check                  # everything above in the sandbox, plus negative tests of the guards
scripts/flake-check -L           # the same on the commit (work may go on in the tree meanwhile), written down: pre-push asks for that record and runs no test again; its log goes to a file it names; with DANEEL_HEAVY_LOCK checks.timed before the rest, here (no builders) under that lock exclusive, its binaries built before it (timed-build), and with builders the rest built on them alone from the start (max-jobs 0), whose red ends the gate at once (DANEEL_HEAVY_TURN_AFTER: the seconds it lets shared holders pass before it takes the turn, 1800), and exit 75 with nothing written down when the machine stays too busy for it
scripts/land                     # fetch, rebase on origin/main, flake-check, push, the SHA confirmed (DANEEL_HEAVY_LOCK: lands keep their order on <it>.land, checks.timed runs under it alone and tmux-bar shared; DANEEL_BUILDERS; both optional; --dry-run); on flake-check's 75 it waits up to 10 minutes for a quiet machine and checks again, three checks at most, then exits 75 with nothing pushed
```
