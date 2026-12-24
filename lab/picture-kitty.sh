#!/usr/bin/env bash
# lab/picture-kitty.sh: the bar's picture (our tmux patches 0003 and 0004) in real kittys, to look at. Run inside `nix develop`, from the repo:
#   lab/picture-kitty.sh             kittys on this DISPLAY
#   lab/picture-kitty.sh :91         on another X server (a hidden Xvfb: then the probes read its pixels)
# Three kittys: the patched tmux at 129 columns and a second client of it at 100, and a stock tmux (DANEEL_TMUX_ALT, no patches) with the
# same bar, which must look as it always did. 21 tabs, 4 groups, two that ask. Keys in this terminal: s h o (the forms side, header, off),
# j k (the bar's lines down and up, as the wheel: the line on top, then a layout), r (the first kitty to 110 columns and back), q. Its servers have their own HOME, XDG_* and sockets, ended with it.
set -u
[ -n "${IN_NIX_SHELL:-}" ] || { echo "run it inside nix develop" >&2; exit 1; }
patched=$(command -v tmux); stock=${DANEEL_TMUX_ALT:?the dev shell names the stock tmux}
conf=$(nix build --no-link --print-out-paths .#tmux-conf) || exit 1
L=$(mktemp -d "/tmp/dt-$(id -u)/pk.XXXX") || exit 1
mkdir -p "$L/hm" "$L/run" "$L/kitty" "$L/tt"; chmod 700 "$L/run"
unset TMUX TMUX_PANE KITTY_WINDOW_ID KITTY_LISTEN_ON KITTY_PID
export HOME=$L/hm XDG_RUNTIME_DIR=$L/run XDG_CONFIG_HOME=$L/hm/.config XDG_DATA_HOME=$L/hm/.local/share XDG_STATE_HOME=$L/hm/.local/state
export XDG_CACHE_HOME=$L/hm/.cache TMUX_TMPDIR=$L/tt KITTY_CONFIG_DIRECTORY=$L/kitty
[ -z "${1:-}" ] || export DISPLAY=$1
printf 'remember_window_size no\nupdate_check_interval 0\nconfirm_os_window_close 0\nenable_audio_bell no\nallow_remote_control yes\nlinux_display_server x11\n' >"$L/kitty/kitty.conf"
printf 'source-file %s\nset -g default-shell /bin/sh\nset -g default-command ""\nsetw -g automatic-rename off\n' "$conf" >"$L/tmux.conf"
P() { "$patched" -S "$L/p" "$@"; }
O() { "$stock" -S "$L/s" "$@"; }
kids=()
stop() { for k in "${kids[@]}"; do kill "$k" 2>/dev/null; done; P kill-server 2>/dev/null; O kill-server 2>/dev/null; sleep 0.3; rm -rf -- "${L:?}"; }
trap stop EXIT INT TERM
fill() { # SERVER: 21 tabs in four groups and some alone, two of them asking
  local t=$1 i n=(api api api api api web web web web db db db ops ops ops - - - - - -)
  "$t" -f "$L/tmux.conf" new-session -d -s lab -x 129 -y 30 -n t0 'exec cat'
  for i in $(seq 1 20); do "$t" new-window -d -t lab -n "t$i" 'exec cat'; done
  for i in $(seq 0 20); do [ "${n[$i]}" = - ] || "$t" set -w -t "lab:$i" @daneel_group "${n[$i]}"; done
  "$t" set -p -t lab:2 @claude ask; "$t" set -p -t lab:16 @claude ask
}
fill P; fill O
open() { # CLASS COLUMNS TMUX SOCKET
  kitty --class "$1" -o initial_window_width="$2c" -o initial_window_height=16c --listen-on "unix:$L/$1.k" -- "$3" -S "$4" attach -t lab >"$L/$1.log" 2>&1 &
  kids+=("$!")
}
open picture 129 "$patched" "$L/p"; open second 100 "$patched" "$L/p"; open stock 129 "$stock" "$L/s"
for _ in $(seq 80); do [ "$(P list-clients | wc -l)" = 2 ] && [ "$(O list-clients | wc -l)" = 1 ] && break; sleep 0.25; done
layout() { P run-shell -b '#{@daneel_rows}'; O run-shell -b '#{@daneel_rows}'; }
form() { P set-environment -gh DANEEL_BAR_GROUPS "$1"; O set-environment -gh DANEEL_BAR_GROUPS "$1"; layout; echo "form $1"; }
scroll() { # BY: the line on top of both bars moved, as the wheel's binding does, and the layout that draws it
  local t top
  for t in P O; do top=$($t display -p -t lab '#{?@daneel_bar_top,#{@daneel_bar_top},0}'); top=$((top + $1)); [ "$top" -ge 0 ] || top=0; $t set -t lab @daneel_bar_top "$top"; done
  layout; echo "top line $(P display -p -t lab '#{@daneel_bar_top}') of $(P display -p -t lab '#{@daneel_glines}')"
}
show() { P list-clients -F '  #{client_name}: #{client_width} columns of #{client_cell_width}x#{client_cell_height} px, picture #{client_picture}'; }
form side; sleep 1; show
echo "keys: s h o (forms), j k (scroll), r (resize), q"
while read -rsn1 k; do
  case $k in
    s) form side ;; h) form header ;; o) form off ;; j) scroll 1 ;; k) scroll -1 ;;
    r) kitty @ --to "unix:$L/picture.k" resize-os-window --unit=cells --width=110 --height=16 >/dev/null; sleep 2; show
       kitty @ --to "unix:$L/picture.k" resize-os-window --unit=cells --width=129 --height=16 >/dev/null; sleep 2; show ;;
    q) break ;;
  esac
done
