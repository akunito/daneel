# Our tmux patches

Daneel's supported tmux (`tmuxSupported` in flake.nix) is the release with these patches applied, in this order. They are ours: written in tmux's own style, one change each, and never sent upstream unless the owner decides it.

- `0001-status-lines-13.patch`: the `status` option takes up to 13 lines (a stock tmux stops at 5).
- `0002-mouse-move-status.patch`: mouse moves can be bound (`MouseMoveStatus` and the other locations; a move has no button number), the terminal is asked for every move only while the root table binds one over the status line or `MouseLeaveStatus`, a move over the status line with the pane in copy mode (or another mode) reaches the root table, and `MouseLeaveStatus` fires once when the pointer leaves the status line for a pane, which still gets its own moves as before (only if it asked for them). A stock tmux refuses the names ("invalid key").

Rules:

- Daneel runs on a tmux without them. It tries what a patch adds and does without it when tmux refuses (measured on 3.8a: `status 13` is "unknown value: 13"); it never reads the version to guess.
- A patch is a change of the tmux: `nix/versions.txt` names each one with the start of its hash (`tmux-patches`), and `checks.versions` fails when one changes without it.
- `lib.tmux` exports the list (`patches`): a configuration that pins its hosts' tmux applies the same files, and its own check compares them.
- The tests know which tmux carries which patch from `DANEEL_TMUX_PATCHES` (the tmux on PATH) and `DANEEL_TMUX_ALT_PATCHES` (DANEEL_TMUX_ALT), set by the flake; a patched behaviour is asserted where the patch is, the stock refusal where it is not.
- A move to another tmux release (`scripts/tmux-upgrade`) carries the patches over: each must apply to the candidate and its tests pass there before the move.
- A new tmux build on a machine takes effect at that machine's next tmux server start: its owner is told first, and nobody restarts a live server.
