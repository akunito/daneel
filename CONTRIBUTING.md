# Contributing

- Toolchain: `nix develop` (Rust, tmux, shellcheck, jq). Nothing needs to be installed on the host.
- Versions are pinned. `flake.lock` and `nix/versions.txt` change together, in a commit of their own; `nix flake check` fails when they disagree. To use Daneel from your flake, add it as an input and leave its inputs alone: with `inputs.daneel.inputs.nixpkgs.follows` you would run versions nobody tested.
- Enable the hooks once per clone: `git config core.hooksPath .githooks`. The pre-commit hook checks formatting, clippy with warnings as errors, the crate graph (no third-party crates, role boundaries) and the staged content for private terms.
- Private terms: copy `.private-terms.example` to `.private-terms` (gitignored) and add your own host names, user names and domains, one extended regular expression per line.
- Before sending a change, `nix flake check` must be green. When `checks.<system>.timed` fails with `timed: too busy`, no test was red: the machine was too loaded to judge the tests that measure time. Run `nix build .#checks.<system>.timed` once it is quieter, then `nix flake check` again.
- Tests that need tmux use private servers through `lab/tmux-lab.sh` and never touch your running tmux server; `lab/check-live-tmux-dir` verifies it.
- Golden files (`tests/golden`) say what the screen must look like. A commit that changes one changes nothing else and says why in a `Golden-Change:` trailer; the hooks check it.
- Code is GPL-3.0 (`LICENSE`). Dependencies on crates.io or git crates are not accepted.
