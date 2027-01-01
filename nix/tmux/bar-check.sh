#!/usr/bin/env bash
# The bar's configuration loaded and used on real tmux servers (checks.tmux-bar, and candidate.tmux-bar-next on the next tmux). What it is given:
#   TMUXES              the tmux binaries it all runs on
#   SUPPORTED_TMUX, SUPPORTED_VERSION   the one that Daneel supports
#   STOCK_TMUX          the same release without our patches
#   STATUS_LINES        the format a menu counts the status lines by (bar.nix)
#   ICOUNT              icount.c built: a process's user-space instructions while a command runs (the frame cost)
#   BAR_ON, BAR_OFF, BAR_ON_LIGHT       the lines of the bar, those that take it out, and the light theme's
#   LIVE_ON, LIVE_OLD, LIVE_OFF   what a deploy sources into a running server (live.nix): this generation, one from before the selection,
#                       and what takes Daneel out; LIVE_NEXT: this one with a line changed; LIVE_WHOLE: one whose recorded undo takes out
#                       what was set meanwhile too (the negative); LIVE_OFF_OLD: off around LIVE_OLD's own undo; LIVE_NOPANES: this one without the pane titles; OFF_BEFORE: the latter's undo as it was before the record, with no prologue
#   BAR_ON_LIGHT_LOW    a light bar that cannot be read: the contrast check's negative
#   BAR_NO_SAVE         the drag's lines without a command to save with
#   PANES_ON, PANES_OFF   the pane titles' lines alone, without the bar's, and what takes them out
#   SAFE_MENUS          the right presses that an undo binds to safe copies of tmux's menus, as lines
#   TAB_MENU, STRIP_CONF, STRIP_COLS, BORDERLESS, PANE_STOCK, MENU_STOCK, ROOT_STOCK, STATUS_STOCK, AWAY_SCRIPT   parts of the bar (nix/tmux/bar.nix, pane.nix); STRIP_COLS is a format
#   PREFIX_STOCK        tmux's own prefix table (nix/tmux/prefix-stock.conf)
#   DARK_COLOURS, LIGHT_COLOURS         each theme's, as an SGR writes them
# Only from the flake: it needs TMPDIR to be its own and ends its servers with it. Every tmux command has -S (CLAUDE.md).
# Pairs of numbers ("X Y", a pane's place) are split on purpose: set -- $(tcell "$p").
# shellcheck disable=SC2046
set -euo pipefail
# as nixpkgs' setup has them, under which this was written
shopt -s inherit_errexit nullglob
# The tab menu's keys are board 26's (letter table), of what is built: ⏎ v i Space S │ r p o a x P l z e Y @ │ < > t n │ R X (e and @: board 30's submenus; v View only
# and i Type into it on a view's tab, board 45, one of them at a time; Space Peek, board 45; S Send a file…, the letter table's send to; P Private, not for the reviewer; l Role ▸, the roles of roles.<name>).  p is Put in group ▸, o Take out and a the tab's group's own menu (the mockup gives g, which is tmux's own move). Never j k g G q: tmux reads an
# item's key before its own moves (menu.c). The keys are what follows each item's quoted name. R's and X's question is not in this menu: `daneel bar-menu` asks it.
keys=$(grep -oE '"[^"]*" ("[^"]*"|[^ "{}]+) \{' "$TAB_MENU" | sed -E 's/^"[^"]*" //; s/ \{$//; s/^""$/Enter/' | tr '\n' ' ')
[ "$keys" = "Enter v i Space S r p o a x P l z e Y < > t n @ R X " ] || { echo "tab menu keys: $keys" >&2; exit 1; }
# snooze.minutes reaches the menu: what the service pushed, else the registry's default (nix/settings-defaults.json)
# The tab menu's command goes into tmux through `source-file -` only (crates/daneel-client/src/prefix_keys.rs): as an argument one of about
# 16 KB or more is refused (measured on 3.8a). Bounded all the same, with room, so that its growth is seen; and the bound can fail.
small() { [ "$(wc -c <"$1")" -lt 24000 ]; }
small "$TAB_MENU" || { echo "the tab menu's command is $(wc -c <"$TAB_MENU") bytes, 24000 at most" >&2; exit 1; }
{ cat "$TAB_MENU" "$TAB_MENU"; } >"$TMPDIR/menu-twice"
if small "$TMPDIR/menu-twice"; then echo "a tab menu twice as long passed the size bound" >&2; exit 1; fi
grep -qF 'Snooze #{?#{!=:#{DANEEL_SNOOZE_M},},#{DANEEL_SNOOZE_M},15} m' "$TAB_MENU" || { echo "the tab menu does not say snooze.minutes" >&2; exit 1; }
# save: run after a move when given; with none, no empty run-shell (lib.hasInfix overflows the stack on these strings)
grep -qF "run-shell -b '#{@daneel_save}'" "$BAR_ON"
# Every run-shell that runs a program (not -C, which runs tmux commands) can never put a pane in view mode: what such a program prints,
# or its failure, tmux shows over the active pane in view mode, which takes the keys typed next (bar.nix `guarded`, measured on 3.8a).
# Allowed: a call of a guarded option (@daneel_rows, @daneel_save, @daneel_away; each one's value is the guard), `{ … ; } >/dev/null 2>&1
# || :`, or one simple command (no ; & | ` or $( once formats and '…' are taken out) and `>/dev/null 2>&1 || :`. Prints what is not.
unquiet() {
  awk '
    function report(what) { print FILENAME ":" FNR ": " what; bad = 1 }
    # a value of a guarded option, as tmux keeps it after the line is read
    /^set -g @daneel_(rows|save|away) "/ {
      v = $0; sub(/^set -g @daneel_[a-z]+ "/, "", v); sub(/"$/, "", v)
      if (v !~ /^\/bin\/sh -c '"'"'\{ .* ; \} >\/dev\/null 2>&1 \|\| .* >\/dev\/null 2>&1 ; exit 0'"'"' [^ ]+$/) report("an option not guarded: " $0)
    }
    {
      line = $0
      while ((i = index(line, "run-shell")) > 0) {
        line = substr(line, i + 9)
        rest = line
        skip = 0
        # its flags: -d, -t and -c take a value
        while (match(rest, /^ -[A-Za-z]+/)) {
          f = substr(rest, 2, RLENGTH - 1); rest = substr(rest, RLENGTH + 1)
          if (f ~ /C/) skip = 1
          if (f ~ /[dtc]$/ && match(rest, /^ [^ ]+/)) rest = substr(rest, RLENGTH + 1)
        }
        if (skip) continue
        if (rest !~ /^ /) continue
        rest = substr(rest, 2)
        if (rest ~ /^(;|}|$)/) continue
        if (!match(rest, /^\\*["'"'"']/)) { report("unquoted: run-shell " substr(rest, 1, 80)); continue }
        q = substr(rest, 1, RLENGTH); body = substr(rest, RLENGTH + 1)
        # the closing quote: the same, not escaped once more
        end = 0; from = 1
        while ((k = index(substr(body, from), q)) > 0) {
          at = from + k - 1
          if (at == 1 || substr(body, at - 1, 1) != "\\" || q ~ /^'"'"'$/) { end = at; break }
          from = at + 1
        }
        if (!end) { report("no end: run-shell " substr(rest, 1, 80)); continue }
        c = substr(body, 1, end - 1)
        if (c ~ /^#+\{@daneel_(rows|save|away)\}( |$)/) continue
        if (c ~ /^\{ .* ; \} >\/dev\/null 2>&1 \|\| :$/) continue
        if (c ~ / >\/dev\/null 2>&1 \|\| :$/) {
          s = c; sub(/ >\/dev\/null 2>&1 \|\| :$/, "", s)
          while (gsub(/#+\{[^{}]*\}/, "F", s)) {}
          gsub(/\\*'"'"'[^'"'"']*\\*'"'"'/, "Q", s)
          if (s !~ /[;&|`]/ && index(s, "$(") == 0) continue
        }
        report("not silenced: run-shell " q c q)
      }
    }
    END { exit bad }
  ' "$@"
}
unquiet "$BAR_ON" "$BAR_ON_LIGHT" "$BAR_OFF" "$LIVE_ON" "$LIVE_OFF" "$PANES_ON" "$PANES_OFF" || { echo "a run-shell of the bar can put a pane in view mode (above)" >&2; exit 1; }
# and it can fail: one unsilenced call, one silenced in part, one of a guarded option that is not guarded, each is seen
for bad in 'bind -n F12 run-shell -b "/bin/x"' "bind -n F12 run-shell '/bin/x'" 'bind -n F12 run-shell -b "echo a; false >/dev/null 2>&1 || :"' \
  'bind -n F12 { run-shell -b \"x | y >/dev/null 2>&1 || :\" }' 'set -g @daneel_save "/bin/x"'; do
  { cat "$BAR_ON"; printf '%s\n' "$bad"; } >"$TMPDIR/unquiet.conf"
  if unquiet "$TMPDIR/unquiet.conf" >/dev/null; then echo "the view-mode guard passed: $bad" >&2; exit 1; fi
done
if grep -qE "run-shell -b ['\"]['\"]" "$BAR_NO_SAVE"; then echo "with no command to save with, the drag runs an empty one" >&2; exit 1; fi
[ "$(grep -o 'run-shell -b' "$BAR_NO_SAVE" | wc -l)" -gt 0 ]
# await WHAT SECONDS COMMAND...: until COMMAND succeeds; when it does not, the check fails and says WHAT never came. (The loops here before
# went on in silence when their time was up.) Not inside a $( ) whose exit code nobody looks at: it can only end that.
await() {
  local what=$1 end=$((SECONDS + $2)); was=; shift 2
  until "$@"; do
    if [ "$SECONDS" -gt "$end" ]; then
      echo "$t: it never came: $what${was:+ (the last was: $was)}" >&2
      [ ! -S "${o:-}" ] || "$t" -S "$o" capture-pane -p -t lab >&2 || true
      exit 1
    fi
    sleep 0.02 # sleep: the step of await
  done
}
# eq WANT COMMAND...: COMMAND prints WANT. not COMMAND...: it fails.
eq() { local want=$1; shift; was=$("$@" 2>/dev/null || true); [ "$was" = "$want" ]; }
not() { ! "$@"; }
for t in $TMUXES; do
  s=$TMPDIR/s; tm() { "$t" -S "$s" "$@"; }
  # One key of a table: 3.7b's `list-keys -T TABLE KEY` prints nothing (measured), so the whole table, filtered; the binding must exist
  rootKey() { tm list-keys -T root | grep -E "^bind-key +-T root +$1 " || { echo "$t: no $1 binding" >&2; return 1; }; }
  # what tmux's own right-press menus do with names and words of the screen (the scene of the right presses, below)
  holes='rename-(window|session)[^;}]*%%|respawn-window|run-shell -C [^;]*session_name|#\{q:mouse_'
  tm -f /dev/null new-session -d -s main /bin/sh
  tm set -g default-shell /bin/sh
  stock=$(rootKey MouseDown3Status) stockRoot=$(tm list-keys -T root)
  stockWheel=$(tm list-keys -T root | grep -E ' Wheel(Up|Down)Status' | tr -s ' ')
  stockCtrl=$(rootKey C-MouseDown1Status)
  tm source-file "$BAR_ON"
  rootKey C-MouseDown1Status | grep -qF '@daneel_select_cmd' || { echo "$t: Ctrl+click does not choose a tab" >&2; exit 1; }
  [ "$(tm list-keys -T daneel-drag | wc -l)" -gt 10 ] || { echo "$t: no drag table" >&2; exit 1; }
  [ "$(tm list-keys -T daneel-pane-drag | wc -l)" -gt 10 ] || { echo "$t: no pane drag table" >&2; exit 1; }
  # a line with a % in it is blank past 8191 bytes (tmux's strftime, measured): every option of the drag's that #{E:} reads stays under
  longDrag() { local o; for o in $(tm show -g | sed -n 's/^\(@daneel_drag_[a-z]*\) .*/\1/p'); do [ "$(tm show -gv "$o" | wc -c)" -lt 8191 ] || echo "$o"; done; }
  [ -n "$(tm show -gv @daneel_drag_tab)" ] && [ -z "$(longDrag)" ] || { echo "$t: too long to be drawn: $(longDrag)" >&2; exit 1; }
  tm set -g @daneel_drag_long "$(printf '%8200s' x)"
  [ -n "$(longDrag)" ] || { echo "$t: an option of 8200 bytes passed the length check" >&2; exit 1; }
  tm set -gu @daneel_drag_long
  # The status lines themselves are under the same limit, with what a configuration or a change of the bar may add: 1000 bytes of room
  longLines() { local n; for n in 0 1 2 3 4 5 6 7 8 9 10 11 12; do [ "$(tm show -gv "status-format[$n]" | wc -c)" -lt 7191 ] || echo "$n"; done; }
  [ -n "$(tm show -gv 'status-format[12]')" ] && [ -z "$(longLines)" ] || { echo "$t: status lines near 8191 bytes: $(longLines)" >&2; exit 1; }
  kept=$(tm show -gv 'status-format[11]'); tm set -g 'status-format[11]' "$(printf '%7200s' x)"
  [ "$(longLines)" = 11 ] || { echo "$t: a status line of 7200 bytes passed the length check" >&2; exit 1; }
  tm set -g 'status-format[11]' "$kept"
  # where the bar has its picture a held tab leaves the resting ones their paper to it (tests/bar_grid.rs draws it)
  dragPicture() { case $(tm show -gv @daneel_dpaper) in '#{?#{client_picture},default,'*) tm show -gv @daneel_drag_tab | grep -qF '#{E:@daneel_dpaper}' ;; *) return 1 ;; esac; }
  dragPicture || { echo "$t: the drag paints resting tabs over the picture: $(tm show -gv @daneel_dpaper)" >&2; exit 1; }
  kept=$(tm show -gv @daneel_dpaper); tm set -g @daneel_dpaper '#{@daneel_gcolour}'
  if dragPicture; then echo "$t: a paper with no picture branch passed the drag's check" >&2; exit 1; fi
  tm set -g @daneel_dpaper "$kept"
  tm show-hooks -g | grep -q 'client-detached\[12\]' || { echo "$t: no pane drag detach hook" >&2; exit 1; }
  # shown is seen (SEEN_HOOKS, tests/bar.rs drives them with clients): its three hooks, and a window that no client looks at keeps its done
  seenHooks() { tm show-hooks -g | grep -cF '[13] if-shell -F "#{?#{==:#{window_panes},1},#{==:#{@claude},done},#{m:*done*,#{P:#{@claude} }}}"'; }
  [ "$(seenHooks)" = 3 ] || { echo "$t: not the three hooks of shown is seen: $(tm show-hooks -g | grep -F '[13]')" >&2; exit 1; }
  tm new-window -d -t main:9 /bin/sh; tm set -p -t main:9 @claude 'done'; tm select-window -t main:9
  [ "$(tm show -pqv -t main:9 @claude)" = 'done' ] || { echo "$t: a window that no client looks at was marked seen" >&2; exit 1; }
  tm select-window -t main:0; tm kill-window -t main:9
  tm list-keys -T prefix g | grep -q 'daneel' || tm list-keys -T prefix | grep -q ' g .*daneel' || { echo "$t: no prefix g" >&2; exit 1; }
  # board 31: Daneel's prefix keys are where `keys apply` put them (@daneel_key_<action>_at; with no configuration the defaults g a b u v);
  # prefix y stays tmux-yank's (the owner's answer, 2026-12-12), and no other key of the prefix runs Daneel. Its negative: a stray bind y
  # that runs it.
  ats() { for a in panel next back tab_menu palette; do tm show -gqv "@daneel_key_${a}_at"; done; }
  [ "$(ats | tr '\n' ' ')" = "g a b u v " ] || { echo "$t: the prefix keys are not the defaults: $(ats | tr '\n' ' ')" >&2; exit 1; }
  ownKeys() { tm list-keys -T prefix | grep -i 'daneel' | sed -E 's/^bind-key +(-r +)?-T prefix +([^ ]+) .*/\2/' | grep -vxF -f <(ats) && return 1 || return 0; }
  ownKeys || { echo "$t: a prefix key that is not the strip's runs Daneel" >&2; exit 1; }
  tm bind y run-shell -b "daneel panel"
  if ownKeys >/dev/null; then echo "$t: prefix y runs Daneel and the check passed" >&2; exit 1; fi
  tm unbind y
  # The apply runs the configuration's tmux: a server with no tmux on its PATH gets the keys all the same (audit: with a bare `tmux` it bound
  # none and said nothing). Its negative: the same line without the PATH it is given binds nothing there.
  np=$TMPDIR/np nobin=$TMPDIR/nobin
  env PATH="$nobin" "$t" -S "$np" -f /dev/null new-session -d /bin/sh
  said=$("$t" -S "$np" source-file "$BAR_ON" 2>&1)
  [ "$("$t" -S "$np" show -gqv @daneel_key_panel_at)" = g ] || { echo "$t: with no tmux on the server's PATH the apply bound no key" >&2; exit 1; }
  # and the keep of a person's own bindings runs there (its shell by its path); its negative, a bare sh, says it kept nothing
  case $said in *"was not kept"*) echo "$t: with no sh on the server's PATH the keep did not run: $said" >&2; exit 1 ;; esac
  sed -E 's|/nix/store/[a-z0-9]+-bash-[^/ ]*/bin/bash (/nix/store/[a-z0-9]+-mouse-keep.sh)|sh \1|' "$BAR_ON" >"$TMPDIR/bare-keep.conf"
  ! cmp -s "$BAR_ON" "$TMPDIR/bare-keep.conf" || { echo "$t: no keep's shell to take away for the negative" >&2; exit 1; }
  case $("$t" -S "$np" source-file "$TMPDIR/bare-keep.conf" 2>&1) in *"was not kept"*) ;; *) echo "$t: a keep by a bare sh on a server with no sh said nothing: the check above sees nothing" >&2; exit 1 ;; esac
  # a socket of its own: a client of the one just killed can still reach the server while it exits ("server exited unexpectedly", once
  # in a gate run at load)
  "$t" -S "$np" kill-server; np2=$TMPDIR/np2
  env PATH="$nobin" "$t" -S "$np2" -f /dev/null new-session -d /bin/sh
  { grep '^set -g @daneel_key_' "$BAR_ON"; grep 'keys apply --load' "$BAR_ON" | sed 's/PATH=[^ ]* //'; } >"$TMPDIR/bare-apply.conf"
  "$t" -S "$np2" source-file "$TMPDIR/bare-apply.conf"
  [ -z "$("$t" -S "$np2" show -gqv @daneel_key_panel_at)" ] || { echo "$t: the apply without its PATH bound a key there: the check above sees nothing" >&2; exit 1; }
  "$t" -S "$np2" kill-server; rm -f "$np" "$np2"
  # an agent's state as the core reads it (state.rs from_wire): blocked and blocked:* are ask, working is busy, in the tab and in the
  # pane's title (hand check D4, round 3: the bar knew only ask)
  for w in ask:ask blocked:ask blocked:permission:ask blocked:auth:ask working:busy busy:busy done:done error:error; do
    tm set -p -t main @claude "${w%:*}"
    got=$(tm display -p -t main '#{E:@daneel_tab_state}')
    [ "$got" = "${w##*:}" ] || { echo "$t: @claude ${w%:*} is $got in the tab, not ${w##*:}" >&2; exit 1; }
  done
  for w in blocked:question working; do
    tm set -p -t main @claude "$w"
    tm display -p -t main '#{E:pane-border-format}' | grep -qE '! asks|working' || { echo "$t: @claude $w is not in the pane's title: $(tm display -p -t main '#{E:pane-border-format}')" >&2; exit 1; }
  done
  # bar.ctx: yellow (working) from bar.ctx.warn_pct, 85 by default (board Legend; it was 80); what the service pushed wins, and
  # bar.ctx.show 0 hides it. The current tab's format, expanded for an agent's pane.
  tm set -p -t main @claude ask
  ctxAt() { tm set -p -t main @claude_ctx "$1"; tm display -p -t main '#{E:window-status-current-format}'; }
  yellow() { ctxAt "$1" | grep -qF '#[fg=#e6c07b]#[bold] ctx  '"$1"; } # the number is padded to 3 columns
  ctxAt 84 | grep -qF ' ctx  84' || { echo "$t: no ctx" >&2; exit 1; }
  if yellow 84; then echo "$t: 84 is yellow" >&2; exit 1; fi
  yellow 85 || { echo "$t: 85 is not yellow" >&2; exit 1; }
  tm set-environment -gh DANEEL_CTX_WARN 90
  if yellow 85; then echo "$t: a pushed warn_pct is not read" >&2; exit 1; fi
  yellow 90 || { echo "$t: 90 is not yellow at 90" >&2; exit 1; }
  tm set-environment -gh DANEEL_CTX_SHOW 0
  if ctxAt 95 | grep -qF ' ctx '; then echo "$t: bar.ctx.show 0 still shows it" >&2; exit 1; fi
  tm set-environment -gu DANEEL_CTX_SHOW; tm set-environment -gu DANEEL_CTX_WARN
  # hosts.<n>.alias (D4e): a view tab's host tag is its machine's alias (DANEEL_ALIASES), else its name; another machine's
  # alias is not this one's
  tm set -w -t main @daneel_host host-a
  tag() { tm display -p -t main '#{E:window-status-current-format}'; }
  tag | grep -qF 'host-a' || { echo "$t: a view tab without an alias does not say its host" >&2; exit 1; }
  tm set-environment -gh DANEEL_ALIASES '␞host-b␟other␞'
  tag | grep -qF 'host-a' || { echo "$t: another machine's alias took this tab's" >&2; exit 1; }
  tm set-environment -gh DANEEL_ALIASES '␞host-b␟other␞host-a␟lap top␞'
  { tag | grep -qF 'lap top' && ! tag | grep -qF 'host-a'; } || { echo "$t: the alias is not the tab's host tag: $(tag)" >&2; exit 1; }
  # the tab menu's title says the alias too, of this machine and of a view's (hand check D4, round 3: it said the name); names only:
  # tmux writes · and — as _ in this sandbox's locale
  title=$(grep -oE -- '-T "[^"]*"' "$TAB_MENU" | head -1 | sed -E 's/^-T "//; s/"$//')
  # the tab the menu is of: its id, as a press sets it (bar.nix ofTab)
  tm set-environment -gh DANEEL_TAB "$(tm display -p -t main '#{window_id}')"
  tm set-environment -gh DANEEL_SELF host-c
  tm set-environment -gh DANEEL_ALIASES '␞host-a␟lap top␞host-c␟desk␞'
  tm display -p -t main "$title" | grep -qF 'lap top ' || { echo "$t: a view's tab menu does not say its alias: $(tm display -p -t main "$title")" >&2; exit 1; }
  tm set -wu -t main @daneel_host
  { tm display -p -t main "$title" | grep -qF 'desk ' && ! tm display -p -t main "$title" | grep -qF 'host-c'; } || { echo "$t: the tab menu does not say this machine's alias: $(tm display -p -t main "$title")" >&2; exit 1; }
  tm set-environment -gu DANEEL_SELF
  tm set-environment -gu DANEEL_ALIASES; tm set -wu -t main @daneel_host
  # bar.key_strip: the strip shows under prefix only while it is not 0 (what the service pushed, else true)
  grep -qF '#{&&:#{==:#{client_key_table},prefix},#{!=:#{?#{!=:#{DANEEL_KEY_STRIP},},#{DANEEL_KEY_STRIP},1},0}}' "$BAR_ON" || { echo "$t: the key strip does not read bar.key_strip" >&2; exit 1; }
  # mouse.drag.dwell_ms and motion.drop_flash_ms: run-shell -d takes no format, so an outer run-shell -C expands the delay
  grep -qF 'run-shell -C "run-shell -b -C -d #{e|/|f|3:#{?#{!=:#{DANEEL_DRAG_DWELL},},#{DANEEL_DRAG_DWELL},350},1000}' "$BAR_ON" || { echo "$t: the dwell is not mouse.drag.dwell_ms" >&2; exit 1; }
  grep -qF '#{DANEEL_DROP_FLASH},200},1000}' "$BAR_ON" || { echo "$t: the drop flash is not motion.drop_flash_ms" >&2; exit 1; }
  # the two delays the drag is judged by in its order, not by the clock (below): the pre-arm at half the dwell, "cancelled" for 1 s (drag.nix)
  grep -qF 'run-shell -b -C -d #{e|/|f|3:#{e|/|:#{?#{!=:#{DANEEL_DRAG_DWELL},},#{DANEEL_DRAG_DWELL},350},2},1000}' "$BAR_ON" || { echo "$t: the pre-arm is not at half of mouse.drag.dwell_ms" >&2; exit 1; }
  grep -qF "run-shell -b -C -d 1 \"if -F '##{==:##{DND_G},#{DND_G}}' { set-environment -gu DND_V ;" "$BAR_ON" || { echo "$t: \"cancelled\" is not taken off after 1 s" >&2; exit 1; }
  if grep -qE 'run-shell -b -C -d 0\.(35|2) ' "$BAR_ON"; then echo "$t: a fixed delay is left" >&2; exit 1; fi
  # panel.size: the popup in a wide client is what the service pushed, else 66%x68%
  grep -qF -- '-w #{?#{!=:#{DANEEL_PANEL_W},},#{DANEEL_PANEL_W},66}% -h #{?#{!=:#{DANEEL_PANEL_H},},#{DANEEL_PANEL_H},68}%' "$BAR_ON" || { echo "$t: the panel is not panel.size" >&2; exit 1; }
  # the mouse switches: off falls back to what tmux does (its own menu; switch-client -t = for a press), or to nothing
  rootKey MouseDown3Status | grep -qF 'DANEEL_RIGHT_MENU' || { echo "$t: the right click does not read mouse.right_click_menu" >&2; exit 1; }
  rootKey MouseDown3Status | grep -qF 'New At End' || { echo "$t: no tmux menu when Daneel's is off" >&2; exit 1; }
  rootKey MouseDown1Status | grep -qF 'DANEEL_DRAG_ON' || { echo "$t: the press does not read mouse.drag.enabled" >&2; exit 1; }
  # Every press the configuration binds (MouseDown, SecondClick, TripleClick; root's and the drag table's status presses) takes
  # DANEEL_PRESSED before anything else, whichever branch it then runs: a stale one lets a release with no press of its own reach a program
  # (pane.nix). Ours are what the configuration changed in tmux's tables, however it bound them; tmux's own (MouseDown1Border…) are left. A
  # double click is no press (tmux fires it after the release). list-keys prints `bind-key -T TABLE KEY COMMAND \; …` (measured on 3.8a).
  # Spaces are squeezed on both sides: list-keys pads its columns to the longest key bound, which is longer than any of tmux's own here.
  # Its negative: one press bound again to take it in a branch only is told, by the same path.
  takesFirst() { case $1 in "set-environment -gu DANEEL_PRESSED \\; "*) return 0 ;; *) return 1 ;; esac; }
  pressGuard() { # TABLE KEYS-GLOB FLOOR
    local n=0 k b
    while read -r k b; do
      # shellcheck disable=SC2254 # the glob is the argument's
      case $k in $2) ;; *) continue ;; esac
      n=$((n + 1)); takesFirst "$b" || { echo "$t: $k ($1) does not take DANEEL_PRESSED first: ${b:0:120}" >&2; return 1; }
    done < <(tm list-keys -T "$1" | tr -s ' ' | grep -vxF -f <(printf '%s\n' "$stockRoot" | tr -s ' ') | sed -nE "s/^bind-key +(-r +)?-T $1 +(([CMS]-)?(MouseDown|SecondClick|TripleClick)[0-9][A-Za-z0-9]*) +/\\2 /p")
    [ "$n" -ge "$3" ] || { echo "$t: only $n presses of $1 were read, $3 at least" >&2; return 1; }
  }
  pressGuard root '*' 15 || exit 1
  pressGuard daneel-drag '*Status' 3 || exit 1
  tm bind -n SecondClick2Pane if-shell -F 1 'set-environment -gu DANEEL_PRESSED'
  if pressGuard root '*' 15 2>/dev/null; then echo "$t: a press that takes it in a branch only passed" >&2; exit 1; fi
  grep -E '^bind -n SecondClick2Pane ' "$BAR_ON" >"$TMPDIR/press-back.conf"; tm source-file "$TMPDIR/press-back.conf"
  pressGuard root '*' 15 || exit 1
  # and every right press of root's, tmux's own menus included (MouseDown3StatusLeft, MouseDown3Empty, the M- ones): each takes it first
  rightPresses() {
    local n=0 k b
    while read -r k b; do
      n=$((n + 1)); takesFirst "$b" || { echo "$t: $k does not take DANEEL_PRESSED first: ${b:0:120}" >&2; return 1; }
    done < <(tm list-keys -T root | sed -nE 's/^bind-key +(-r +)?-T root +(([CMS]-)?MouseDown3[A-Za-z0-9]*) +/\2 /p')
    [ "$n" -ge 9 ] || { echo "$t: only $n right presses were read, 9 at least" >&2; return 1; }
  }
  rightPresses || exit 1
  # its negative: one of tmux's own put back as it was is told
  grep ' MouseDown3Empty ' "$MENU_STOCK" >"$TMPDIR/stock-empty.conf"; tm source-file "$TMPDIR/stock-empty.conf"
  if rightPresses 2>/dev/null; then echo "$t: tmux's own right press passed" >&2; exit 1; fi
  grep -E '^bind -n MouseDown3Empty ' "$BAR_ON" >"$TMPDIR/empty-back.conf" || :; [ -s "$TMPDIR/empty-back.conf" ] || { echo "$t: no MouseDown3Empty line in the bar's" >&2; exit 1; }; tm source-file "$TMPDIR/empty-back.conf"
  rightPresses || exit 1
  rootKey MouseDown1Status | grep -qF 'switch-client -t =' || { echo "$t: no tmux press when the drag is off" >&2; exit 1; }
  rootKey MouseDown1Status | grep -qF 'DANEEL_COUNTS_CLICK' || { echo "$t: the counts do not read mouse.counts_click" >&2; exit 1; }
  rootKey DoubleClick1Status | grep -qF 'DANEEL_DOUBLE_CLICK' || { echo "$t: the double click does not read mouse.double_click" >&2; exit 1; }
  # mouse.drag.threshold_cells and edge_pct: the drag's formats read what the service pushed
  tm list-keys -T daneel-drag | grep -qF '#{DANEEL_DRAG_CELLS}' || { echo "$t: the drag does not read mouse.drag.threshold_cells" >&2; exit 1; }
  tm list-keys -T daneel-drag | grep -qF '#{DANEEL_DRAG_EDGE}' || { echo "$t: the drag does not read mouse.drag.edge_pct" >&2; exit 1; }
  # motion.drop_flash_ms 0: no flash, not one frame of it
  tm list-keys -T daneel-drag | grep -qF 'if-shell -F "#{&&:#{!=:#{?#{!=:#{DANEEL_DROP_FLASH},},#{DANEEL_DROP_FLASH},200},0},#{!=:#{?#{!=:#{DANEEL_MOTION},},#{DANEEL_MOTION},full},off}}"' || { echo "$t: a drop flash of 0, or with ui.motion off, still flashes" >&2; exit 1; }
  # away.enabled: the away script asks it first
  awayScript=$(grep -oE '/nix/store/[a-z0-9]+-daneel-away' "$BAR_ON" | head -1)
  grep -qF 'DANEEL_AWAY_ON' "$awayScript" || { echo "$t: the away script does not read away.enabled" >&2; exit 1; }
  # board 23: a right click on a toast dismisses it, a click opens the panel (the toast is range=user|toast on the hosts line)
  rootKey MouseUp3Status | grep -qF 'toast dismiss' || { echo "$t: a right click does not dismiss a toast" >&2; exit 1; }
  rootKey MouseDown1Status | grep -qF '#{==:#{mouse_status_range},toast}' || { echo "$t: a click on a toast opens nothing" >&2; exit 1; }
  # away.show_s: the line says it and the script that clears the line waits it, both from what the service pushed, else 8
  grep -qF 'shown for #{?#{!=:#{DANEEL_AWAY_S},},#{DANEEL_AWAY_S},8} s' "$BAR_ON" || { echo "$t: the away line does not say away.show_s" >&2; exit 1; }
  awayScript=$(grep -o '/nix/store/[^ ]*-daneel-away' "$BAR_ON" | head -1)
  grep -qF "display -p -t \"\$s\" '#{?#{!=:#{DANEEL_AWAY_S},},#{DANEEL_AWAY_S},8}'" "$awayScript" || { echo "$t: the away script does not wait away.show_s" >&2; exit 1; }
  ! grep -q 'sleep 8' "$awayScript" || { echo "$t: the away script still waits 8 s" >&2; exit 1; }
  # The key strip is as wide as the layout counts it (it shows only where that fits): tmux's #{w:} skips styles (measured)
  tm source-file "$STRIP_CONF"
  # with each prefix key as `keys apply` put it, a wider one, and one action without: the strip names only the keys there are
  stripFits() { [ "$(tm display -p '#{w:#{E:@daneel_strip}}')" = "$(tm display -p "$STRIP_COLS")" ]; }
  stripFits || { echo "$t: the key strip is $(tm display -p '#{w:#{E:@daneel_strip}}') columns, not $(tm display -p "$STRIP_COLS")" >&2; exit 1; }
  tm set -g @daneel_key_back_at C-M-F12; tm set -gu @daneel_key_panel_at
  { stripFits && [ "$(tm display -p '#{w:#{E:@daneel_strip}}')" = 52 ]; } || { echo "$t: the key strip without panel and with C-M-F12 is $(tm display -p '#{w:#{E:@daneel_strip}}') columns, not $(tm display -p "$STRIP_COLS")" >&2; exit 1; }
  { tm display -p '#{E:@daneel_strip}' | grep -qF 'C-M-F12' && ! tm display -p '#{E:@daneel_strip}' | grep -qE 'panel|keys'; } || { echo "$t: the key strip says a key that is not there: $(tm display -p '#{E:@daneel_strip}')" >&2; exit 1; }
  tm set -g @daneel_key_back_at b; tm set -g @daneel_key_panel_at g
  tm set -gu @daneel_strip # this check's own, not the bar's
  # tmux's own prefix table is PREFIX_STOCK's (the prefix keys' first load and clash check read it): a server that never had Daneel; and
  # its negative, the file with one line changed
  "$t" -S "$TMPDIR/p" -f /dev/null new-session -d /bin/sh
  "$t" -u -S "$TMPDIR/p" list-keys -T prefix -F "$(printf '#{key_string}\t#{key_repeat}\t#{key_note}\t#{key_command}')" >"$TMPDIR/prefix-own"
  "$t" -S "$TMPDIR/p" kill-server
  cmp -s "$TMPDIR/prefix-own" "$PREFIX_STOCK" || { echo "$t: $PREFIX_STOCK is not tmux's own prefix table" >&2; diff "$TMPDIR/prefix-own" "$PREFIX_STOCK" >&2; exit 1; }
  sed '1s/$/ x/' "$PREFIX_STOCK" >"$TMPDIR/prefix-changed"
  if cmp -s "$TMPDIR/prefix-own" "$TMPDIR/prefix-changed"; then echo "$t: a changed line of the prefix table passed the stock check" >&2; exit 1; fi
  # board 28 (D4a): a right-click is for what is under it: a pill, its tab menu; the counts, a chip (hN), the rest of the bar,
  # `daneel menu`; a left click on a chip, the panel for that host; the menus have the popups they open
  r3=$(tm list-keys -T root | grep ' MouseDown3Status ') # 3.7b: list-keys -T TABLE KEY prints nothing
  u3=$(tm list-keys -T root | grep ' MouseUp3Status ' || true)
  d3=$(tm list-keys -T root | grep ' MouseDragEnd3Status ' || true)
  # the tab menu at the release, and at the release of a hand that slipped, without -O: at the press, or with -O, the submenu that an item
  # opens lies under a button still held (bar.nix)
  # by its run-shell -C
  for k in "$u3" "$d3"; do
    printf '%s' "$k" | grep -qF 'run-shell -C "display-menu -M ' || { echo "$t: the right release opens no tab menu without -O" >&2; exit 1; }
  done
  if printf '%s' "$r3" | grep -qF 'run-shell -C "display-menu'; then echo "$t: the right press opens the tab menu" >&2; exit 1; fi
  # hand check D4: what `daneel menu` opens from the press closed at the release (measured, bar.nix): those open at the release,
  # and nothing of theirs is left on the press
  for want in 'menu counts #{mouse_x}' "menu host '@#{s/^h//:mouse_status_range}' #{mouse_x}" 'menu bar #{mouse_x}'; do
    printf '%s' "$u3" | grep -qF "$want" || { echo "$t: the right release has no '$want'" >&2; exit 1; }
    if printf '%s' "$r3" | grep -qF "$want"; then echo "$t: '$want' opens on the press, and closes at the release" >&2; exit 1; fi
  done
  # a chosen tab's menu and a group name's (`daneel bar-menu`) open at the release too, and a chosen tab's press opens no tab menu
  for want in '@daneel_barmenu_cmd} tabs ' '@daneel_barmenu_cmd} group '; do
    printf '%s' "$u3" | grep -qF "$want" || { echo "$t: the right release has no '$want'" >&2; exit 1; }
    if printf '%s' "$r3" | grep -qF "$want"; then echo "$t: '$want' opens on the press, and closes at the release" >&2; exit 1; fi
  done
  # a slipped release too: a chosen tab's menu is the selection's there as well
  printf '%s' "$d3" | grep -qF '@daneel_barmenu_cmd} tabs ' || { echo "$t: a slipped release on a chosen tab opens the tab menu" >&2; exit 1; }
  tm list-keys -T root | grep ' MouseUp3StatusDefault ' | grep -qF 'menu bar #{mouse_x}' || { echo "$t: a right-click on the bare bar opens no menu" >&2; exit 1; }
  if tm list-keys -T root | grep -q ' MouseDown3StatusDefault '; then echo "$t: the bare bar's press is bound" >&2; exit 1; fi
  # a toast goes at the release, not the press (audit of the hand check D4: the release then opened the bar's menu)
  printf '%s' "$u3" | grep -qF 'toast dismiss' || { echo "$t: the release does not dismiss a toast" >&2; exit 1; }
  if printf '%s' "$r3" | grep -qF 'toast dismiss'; then echo "$t: the press dismisses a toast" >&2; exit 1; fi
  # nothing a menu's run-shell prints reaches a pane (hand check D4): every daneel run-shell of the right-click and the tab menu
  bad=$( (printf '%s\n%s\n' "$r3" "$u3"; cat "$TAB_MENU") | grep -oE 'run-shell -b "[^"]*daneel[^"]*"' | grep -v '>/dev/null 2>&1 || :' || true)
  [ -z "$bad" ] || { echo "$t: a run-shell prints to a pane: $bad" >&2; exit 1; }
  # board 30: the tab menu's submenus open at the tab, by window id
  for sub in 'menu export #{DANEEL_TAB} W' 'menu tab-host #{DANEEL_TAB} W'; do
    grep -qF "$sub" "$TAB_MENU" || { echo "$t: the tab menu has no $sub" >&2; exit 1; }
    # the right release's is the same, escaped once for its run-shell -C
    printf '%s' "$u3" | grep -qF "${sub//#/##}" || { echo "$t: the right release's tab menu has no $sub" >&2; exit 1; }
  done
  # its Host ▸ label names the host the submenu is of: @daneel_target's, by `s|…|` (`/` is in the target)
  label=$(grep -oE '"[^"]*,Host [^"]*"' "$TAB_MENU" | head -1 | tr -d '"')
  [ -n "$label" ] || { echo "$t: no Host item in the tab menu" >&2; exit 1; }
  tm set -w @daneel_target 'host-a/12-34/5'
  # (this tmux prints ▸ as _ without a UTF-8 client: the name before it is what is checked)
  case "$(tm display-message -p "$label")" in "Host host-a "?) ;; *) echo "$t: the Host label says: $(tm display-message -p "$label")" >&2; exit 1 ;; esac
  tm set -wu @daneel_target
  # hand check D4: no Host ▸ on a tab of this machine (an empty label is no item)
  [ -z "$(tm display-message -p "$label")" ] || { echo "$t: a local tab has a Host item: $(tm display-message -p "$label")" >&2; exit 1; }
  # Copy target id: a view tab's target, or this machine's HOST/PID-START/PANE, as the panel's Y
  # (read late, ## for #: the item gives it to set -F)
  target=$(grep -oE 'set -gF @daneel_copy "[^"]*"' "$TAB_MENU" | head -1 | sed -E 's/^set -gF @daneel_copy "//; s/"$//; s/##/#/g')
  tm set-environment -gh DANEEL_SELF host-c
  want="host-c/$(tm display -p '#{pid}-#{start_time}')/$(tm display -p '#{pane_id}' | tr -d %)"
  [ "$(tm display -p "$target")" = "$want" ] || { echo "$t: the local target id is $(tm display -p "$target"), not $want" >&2; exit 1; }
  tm set -w @daneel_target 'host-a/12-34/5'
  [ "$(tm display -p "$target")" = 'host-a/12-34/5' ] || { echo "$t: a view tab's target id is $(tm display -p "$target")" >&2; exit 1; }
  tm set -wu @daneel_target; tm set-environment -gu DANEEL_SELF
  tm list-keys -T root | grep ' MouseDown1Status ' | grep -qF 'panel --host @#{s/^h//:mouse_status_range}' || { echo "$t: a click on a chip opens no panel for it" >&2; exit 1; }
  for o in @daneel_panel_cmd @daneel_palette_cmd; do
    tm show -gv $o | grep -qF "display-popup" || { echo "$t: $o has no popup" >&2; exit 1; }
  done
  [ "$(tm show -gv @daneel_panel_cmd | grep -o ' @ARGS@' | wc -l)" = 2 ] || { echo "$t: @daneel_panel_cmd has not two places for the arguments" >&2; exit 1; }
  # esc cancels a drag (letter table, board 19): Escape in the drag's table ends it. 3.7b: `list-keys -T TABLE KEY` prints nothing
  # by the key's column: other bindings of the table say Escape too (select.nix unbinds its own)
  tm list-keys -T daneel-drag | grep -E ' -T daneel-drag +Escape ' | grep -q 'set-environment -gu DND_S' || { echo "$t: Escape does not end a drag" >&2; exit 1; }
  [ -n "$(tm show -gqv @daneel_rows)" ] || { echo "$t: no @daneel_rows for the service" >&2; exit 1; }
  # the layout's own command, for the runs by hand below
  layoutCmd=$(tm show -gqv @daneel_rows)
  case $(tm show -gqv @daneel_save) in "/bin/sh -c '{ /bin/daneel-save-probe ; } "*) ;; *) false ;; esac || { echo "$t: no @daneel_save for daneel group set" >&2; exit 1; }
  tm set -g @daneel_rows_at 2
  # board 21: a title row only in a window of two panes or more, not while one is zoomed (the owner's answer, 2026-12-13); the
  # window-layout-changed hook keeps it so, and the load sets the windows there already. Each check is a function, so that its
  # negative below can show it fails.
  bs() { tm show -wv -t "$1" pane-border-status 2>/dev/null; }
  hooks() { tm show-hooks -gw | grep -c 'window-layout-changed\[12\]'; }
  [ "$(hooks)" = 1 ] || { echo "$t: no title hook" >&2; exit 1; }
  [ "$(bs main:0)" = off ] || { echo "$t: a window of one pane has a title row: $(bs main:0)" >&2; exit 1; }
  tm split-window -d -t main:0 /bin/sh
  [ "$(bs main:0)" = top ] || { echo "$t: a window of two panes has no title row" >&2; exit 1; }
  tm resize-pane -Z -t main:0.0; z=$(bs main:0); tm resize-pane -Z -t main:0.0
  [ "$z" = off ] && [ "$(bs main:0)" = top ] || { echo "$t: a zoomed pane keeps its title row ($z)" >&2; exit 1; }
  # the load, on a window that is not the current one too (#{W:} has a format of its own for the current window)
  tm new-window -d -t main:9 /bin/sh; tm split-window -d -t main:9 /bin/sh
  tm set -uw -t main:0 pane-border-status; tm set -uw -t main:9 pane-border-status; tm source-file "$BAR_ON"
  [ "$(bs main:0)" = top ] && [ "$(bs main:9)" = top ] || { echo "$t: the load did not set the windows that were there" >&2; exit 1; }
  tm kill-window -t main:9
  tm kill-pane -t main:0.1
  [ "$(bs main:0)" = off ] || { echo "$t: one pane again, the title row stays" >&2; exit 1; }
  # a floating pane is no second pane: the tab drag's shadow is one (audit: every drag over one pane gave it a title row)
  tm new-pane -d -t main:0 -x 10 -y 3 -X 1 -Y 1 /bin/sh
  [ "$(bs main:0)" = off ] || { echo "$t: a floating pane gave a window of one pane a title row" >&2; exit 1; }
  tm kill-pane -t "$(tm list-panes -t main:0 -f '#{pane_floating_flag}' -F '#{pane_id}')"
  # tmux 3.8 draws a border round a floating pane, inside the rect it was given (drag.nix borderless): the drags' shadows and
  # flashes are made without one, so the rect is the pane; and each new-pane Daneel makes says so
  tm run-shell -C "new-pane -d $BORDERLESS -t main:0 -x 20 -y 5 -X 3 -Y 2 /bin/sh"
  fp=$(tm list-panes -t main:0 -f '#{pane_floating_flag}' -F '#{pane_left},#{pane_top} #{pane_width}x#{pane_height}')
  tm kill-pane -t "$(tm list-panes -t main:0 -f '#{pane_floating_flag}' -F '#{pane_id}')"
  [ "$fp" = "3,2 20x5" ] || { echo "$t: a shadow made at 3,2 20x5 is $fp" >&2; exit 1; }
  # not tmux's own menus on empty space, bound again as they are (pane.nix menuPresses): their New Pane is tmux's
  [ "$(grep -cE '^bind -n (M-)?MouseDown3Empty .*new-pane ; join-pane' "$BAR_ON")" = 2 ] || { echo "$t: tmux's own menus on empty space are not the two the count leaves out" >&2; exit 1; }
  n=$(grep -vE '^bind -n (M-)?MouseDown3Empty ' "$BAR_ON" | grep -o 'new-pane [^ ]* [^ ]*' | wc -l); b=$(grep -oF "new-pane -d $BORDERLESS" "$BAR_ON" | wc -l)
  [ "$n" -gt 0 ] && [ "$n" = "$b" ] || { echo "$t: $((n - b)) of $n new-pane in on.conf without borderless" >&2; exit 1; }
  # A view tab, made the way own.rs makes it (new-window, then set-option -w @daneel_host in the same list, current): its row on
  # with one pane, and its line the view header (board 45), while a window of here keeps its title; red with no window-linked hook
  # and with its command, by which its pane is told from one that somebody splits off
  mkdir -p "$TMPDIR/a dir"; printf '#!/bin/sh\nexec sleep 600\n' >"$TMPDIR/a dir/daneel"; chmod +x "$TMPDIR/a dir/daneel" # sleep: a program that stays
  view() { tm new-window -t main: -n v "$TMPDIR/a dir/daneel" view hostb 1-1 7 \; set-option -w -t main: @daneel_host hostb; }
  view; await "the title row of a view tab of one pane" 3 eq top bs main:v; vh=$(tm display -p -t main:v '#{E:pane-border-format}'); lh=$(tm display -p -t main:0 '#{E:pane-border-format}')
  # A pane split off in it is one of here: its own title row (it said "connecting" for good), and its menu's Split and Close work; the
  # view's pane keeps its header and has them greyed.
  vp=$(tm display -p -t main:v '#{pane_id}'); tm split-window -b -t main:v /bin/sh; sp=$(tm display -p -t main:v '#{pane_id}')
  sh_=$(tm display -p -t "$sp" '#{E:pane-border-format}'); vh2=$(tm display -p -t "$vp" '#{E:pane-border-format}')
  greyed() { # PANE ITEM: is it greyed in the title's menu, as its template says
    g=$(tm list-keys -T root MouseDown3Control3 | grep -oE "#\{\?[^\"]*,-,\}$2" | head -1 || :); [ -n "$g" ] || { echo "$t: no $2 in a title's menu" >&2; exit 1; }
    case $(tm display -p -t "$1" "$g") in -*) echo 1 ;; *) echo 0 ;; esac
  }
  # the tab's mark with the cursor in either: what the agent in the pane of here waits for; nothing of a view that has not said it yet
  # (its title may have a | too)
  # and the tab's name is the window's there, without the index and the folder that the view's title has after it
  tm select-pane -t "$vp" -T 'busy|web|4 mobile'; nm=$(tm display -p -t "$vp" '#{E:window-status-format}'); tm select-pane -t "$vp" -T ''
  case $nm in *'|4'*|*mobile*) echo "$t: a view tab's name: $nm" >&2; exit 1 ;; *' web'*) ;; *) echo "$t: a view tab without its name: $nm" >&2; exit 1 ;; esac
  # R1b: the pill of a view tab is the other machine's state, from the title its view writes (STATE|NAME, the agent's VIEW_TITLE: that
  # machine's @claude as it is), and that machine's chip, in the same pill; read from the window (the pill when it is not the current tab),
  # with the view's pane active.
  # Its words map as a pane of here's do (claudeState): the drawn pill of blocked:permission is ask's, of working busy's (audit of R1b: they
  # drew no mark), and each of those draws a mark that a pill without a state has not.
  tm select-pane -t "$vp"
  rp() { tm select-pane -t "$vp" -T "$1"; printf '%s %s' "$(tm display -p -t main:v '#{E:@daneel_tab_state}')" "$(tm display -p -t main:v '#{E:window-status-format}')"; }
  ra=$(rp 'ask|web'); rq=$(rp 'blocked:permission|web'); rk=$(rp 'blocked|web'); rb=$(rp 'busy|web'); rw=$(rp 'working|web'); rd=$(rp 'done|web'); rn=$(rp '|web')
  # with a pane of here active, the tab says that pane's agent, not the view's (the README says so; re-review of R1b: nothing held it)
  tm select-pane -t "$vp" -T 'ask|web'; tm select-pane -t "$sp"; ro=$(tm display -p -t main:v '#{E:@daneel_tab_state}')
  tm set -p -t "$sp" @claude blocked:permission; rs=$(tm display -p -t main:v '#{E:@daneel_tab_state}'); tm set -pu -t "$sp" @claude
  # Another machine's pane snoozed or in doubt (the service names it by the tab's @daneel_target) marks the tab only while the view is the
  # active pane: a pane of here that asks beside it keeps its ask's plate (audit of the shown pane: ◷ or the dim mark over its live ask).
  # Read by the plate's bold ! (the sandbox prints ◷ as _), and by the plates the picture draws (@daneel_gasked); red with the target looked
  # for on any tab of another machine.
  tm set -w -t main:v @daneel_target hostb/1-1/7; tm set-environment -gh DANEEL_UNTIL 99999999999; tm select-pane -t "$vp" -T 'ask|web'
  plate() {
    case $(tm display -p -t main:v '#{E:window-status-format}') in *'#[bold]!'*) printf p ;; *) printf - ;; esac
    case $(tm display -p -t main:v '#{E:@daneel_gasked}') in 1) printf g ;; *) printf - ;; esac
  }
  sz=; for l in SNOOZED DOUBT; do
    tm set-environment -gh "DANEEL_$l" ' hostb/1-1/7 '; tm select-pane -t "$vp"; sz="$sz$(plate)"
    tm select-pane -t "$sp"; tm set -p -t "$sp" @claude blocked:permission; sz="$sz$(plate)"; tm set -pu -t "$sp" @claude
    tm set-environment -gu "DANEEL_$l"; tm select-pane -t "$vp"; sz="$sz$(plate)"
  done
  tm set -wu -t main:v @daneel_target; tm set-environment -gu DANEEL_UNTIL
  tm select-pane -t "$vp" -T ''; tm select-pane -t "$sp"
  [ "$ro/$rs" = /ask ] || { echo "$t: a view tab with a pane of here active, its agent none / asks: $ro/$rs" >&2; exit 1; }
  # view snoozed, a pane of here asking, nothing named; the same in doubt
  [ "$sz" = --pgpg--pgpg ] || { echo "$t: a view tab's ask plate, the view snoozed / a pane of here asking / none named, then in doubt: $sz" >&2; exit 1; }
  case "${ra%% *}/${rq%% *}/${rk%% *}/${rb%% *}/${rw%% *}/${rd%% *}/${rn%% *}" in ask/ask/ask/busy/busy/done/) ;; *)
    echo "$t: a view tab's state from its machine: ${ra%% *}/${rq%% *}/${rk%% *}/${rb%% *}/${rw%% *}/${rd%% *}/${rn%% *}" >&2; exit 1 ;; esac
  [ "${rq#* }" = "${ra#* }" ] && [ "${rk#* }" = "${ra#* }" ] && [ "${rw#* }" = "${rb#* }" ] || { echo "$t: a view tab's pill differs for one state's words: blocked:permission $rq / blocked $rk / ask $ra / working $rw / busy $rb" >&2; exit 1; }
  for r in "$ra" "$rb" "$rd"; do [ "${r#* }" != "${rn#* }" ] || { echo "$t: a view tab's pill draws no mark for ${r%% *}: $r" >&2; exit 1; }; done
  for r in "$ra" "$rb" "$rn"; do printf '%s' "$r" | grep -qF 'hostb' || { echo "$t: a view tab's pill without its machine's chip: $r" >&2; exit 1; }; done
  tm set -p -t "$sp" @claude blocked:permission; tm select-pane -t "$sp" -T 'docs | api'
  marks="$(tm display -p -t "$vp" '#{E:@daneel_tab_state}')/$(tm display -p -t "$sp" '#{E:@daneel_tab_state}')"
  g=; for p in "$vp" "$sp"; do for i in Split Close; do g="$g$(greyed "$p" "$i")"; done; done
  tm kill-window -t main:v; tm select-window -t main:0
  if printf '%s' "$sh_" | grep -q 'connecting' || ! printf '%s' "$sh_" | grep -qF 'range=control|3'; then echo "$t: a pane split off in a view tab has the view's header: $sh_" >&2; exit 1; fi
  printf '%s' "$vh2" | grep -q ' hostb #\[bg=default\].* connecting' || { echo "$t: the view's own pane lost its header by a split: $vh2" >&2; exit 1; }
  [ "$marks" = /ask ] || { echo "$t: the mark of a view tab, with the cursor in the view / in a pane of here that asks: $marks" >&2; exit 1; }
  [ "$g" = 1100 ] || { echo "$t: Split and Close of the view's pane, then of a pane of here beside it, greyed: $g" >&2; exit 1; }
  # (ASCII only: the sandbox has no UTF-8 locale, and display -p prints › as _)
  printf '%s' "$vh" | grep -q ' hostb #\[bg=default\].* connecting' || { echo "$t: a view tab's row is not the view header: $vh" >&2; exit 1; }
  if printf '%s' "$lh" | grep -q 'connecting' || ! printf '%s' "$lh" | grep -qF 'range=control|3'; then echo "$t: a window of here lost its title: $lh" >&2; exit 1; fi
  [ "$(tm show-hooks -g | grep -c 'window-linked\[12\]')" = 1 ] || { echo "$t: no view tab hook" >&2; exit 1; }
  tm set-hook -gu 'window-linked[12]'; view
  sleep 0.2 # sleep: nothing is to come
  vb=$(bs main:v); tm kill-window -t main:v; tm select-window -t main:0
  [ "$vb" != top ] || { echo "$t: with no window-linked hook a view tab still had its row: the check sees nothing" >&2; exit 1; }
  # over the bar of before: its layout hooks on a rename and a title are window hooks, which run its own program by its path and wrote
  # `status` over this layout's; loading takes them, and its arrows, away. The probe runs first, so that the check can fail.
  for h in window-renamed pane-title-changed; do tm set-hook -g "${h}[14]" 'set -g @daneel_oldran 1'; done
  tm set -g @daneel_arrow_l x; tm set -g @daneel_arrow_r x
  tm rename-window -t main:0 old-one
  await "the old bar's probe hook" 10 eq 1 tm show -gqv @daneel_oldran
  tm set -gu @daneel_oldran
  tm source-file "$BAR_ON"
  tm rename-window -t main:0 old-two; tm select-pane -t main:0.0 -T another-title
  tm run-shell true
  [ -z "$(tm show -gqv @daneel_oldran)" ] || { echo "$t: a hook of the bar of before still runs" >&2; exit 1; }
  [ -z "$(tm show -gqv @daneel_arrow_l)$(tm show -gqv @daneel_arrow_r)" ] || { echo "$t: the bar of before left its arrows" >&2; exit 1; }
  # a mark of hidden lines takes its colour from the tabs on them, as it is drawn: here one line above the shown one and one under it
  hidden=$(tm new-window -d -P -F '#{window_id}' -t main: /bin/sh)
  tm set -w -t main:0 @daneel_gline 1; tm set -w -t "$hidden" @daneel_gline 0
  for o in "glines 3" "gshown 1" "bar_top 1" "ghidden_any 1"; do tm set -t main "@daneel_${o% *}" "${o#* }"; done
  # -u: a client of no UTF-8 locale, as in this sandbox, gets the marks printed as _
  marksNow() { "$t" -u -S "$s" display -p -t main:0 '#{E:@daneel_gmarks}'; }
  for w in ask:ff9e64:▲1 error:f27a80:▲1 done:8fd18b:▲1 busy:e6c07b:▲1 off:949dad:▲1 ask:ff9e64:▼1 done:8fd18b:▼1; do
    IFS=: read -r state colour mark <<<"$w"
    at=0; [ "${mark#▲}" != "$mark" ] || at=2
    tm set -w -t "$hidden" @daneel_gline $at; tm set -p -t "$hidden" @claude "$state"
    marksNow | grep -qF "#[fg=#$colour]$mark" || { echo "$t: $state on the lines of $mark is not marked so: $(marksNow)" >&2; exit 1; }
  done
  # bar.pill.style: on a tab filled with its group's colour, name and marks in `ground` (a state's colour cannot be read there); else the
  # state's own colour, and with border the group's on the ends. On the group's tinted line the pill is `ground`; with no tint, `pill`
  tm set -w -t "$hidden" @daneel_gslot 1; tm set -p -t "$hidden" @claude 'done'
  look() { tm set-environment -gh DANEEL_PILL_STYLE "$1"; "$t" -u -S "$s" display -p -t "$hidden" '#{E:window-status-format}'; }
  for w in "neutral #[fg=#8fd18b]✓ #[fg=#14181f]" "border #[fg=#8fd18b]✓ #[fg=#7fd4d9]" "fill #[fg=#14181f]✓ #[bg=#7fd4d9]"; do
    read -r style mark end <<<"$w"
    got=$(look "$style")
    { grep -qF "$mark" <<<"$got" && grep -qF "$end" <<<"$got"; } || { echo "$t: a done tab of a group, pill style $style: $got" >&2; exit 1; }
  done
  # bare draws no ends (U+E0B6, U+E0B4), and still the state's mark: the same tab in neutral has both ends, so the check can fail
  lc=$(printf '\356\202\266'); rc=$(printf '\356\202\264')
  got=$(look neutral)
  { grep -qF "$lc" <<<"$got" && grep -qF "$rc" <<<"$got"; } || { echo "$t: a neutral pill has not its two ends: $got" >&2; exit 1; }
  got=$(look bare)
  if grep -qF "$lc" <<<"$got" || grep -qF "$rc" <<<"$got" || ! grep -qF '✓' <<<"$got"; then echo "$t: a bare pill draws an end, or not its mark: $got" >&2; exit 1; fi
  tm set-environment -gh DANEEL_GROUP_BG 0
  got=$(look neutral)
  grep -qF '#[fg=#262c37]' <<<"$got" || { echo "$t: a tab of a group with no tint has not the pill's colour: $got" >&2; exit 1; }
  tm set-environment -gu DANEEL_GROUP_BG
  tm set-environment -gu DANEEL_PILL_STYLE
  # a resting tab's name: bold for done, dim for off, neither else; of another machine's tab too
  tm set -wu -t "$hidden" @daneel_gslot
  named() { tm set -p -t "$hidden" @claude "$1"; tm display -p -t "$hidden" '#{E:window-status-format}'; }
  for host in "" host-a; do
    tm set -w -t "$hidden" @daneel_host "$host"
    named 'done' | grep -qF '#[fg=#c9d1dc]#[bold]' || { echo "$t: host [$host]: a done tab's name is not bold: $(named 'done')" >&2; exit 1; }
    named off | grep -qF '#[fg=#c9d1dc]#[fg=#949dad]' || { echo "$t: host [$host]: an off tab's name is not dim: $(named off)" >&2; exit 1; }
    named busy | grep -qE '#\[fg=#c9d1dc\]#\[(bold|fg=#949dad)\]' && { echo "$t: host [$host]: a busy tab's name is styled: $(named busy)" >&2; exit 1; }
  done
  tm kill-window -t "$hidden"
  tm set -wu -t main:0 @daneel_gline
  for o in glines gshown bar_top ghidden_any; do tm set -u -t main "@daneel_$o"; done
  # Respawn (the tab menu) leaves one pane and fires no hook (measured): the item turns the row off
  grep -qF 'respawn-pane -k -t "#{W:#{?#{==:#{window_id},#{DANEEL_TAB}},#{s/ .*//:#{P/i:#{pane_id} }},}}" ; set -w -t "#{DANEEL_TAB}" pane-border-status off' "$TAB_MENU" || { echo "$t: Respawn leaves the title row" >&2; exit 1; }
  # where something would be lost, Restart… and Close… run the question that a selection's and a group's run
  for act in restart close; do
    grep -qF "@daneel_barmenu_cmd} ask-tab $act " "$TAB_MENU" || { echo "$t: the tab menu's $act asks no question" >&2; exit 1; }
  done
  # never respawn-window -k: on 3.8a it ends the server on a tab of two panes that a client looks at (bar.nix firstOfTab)
  ! grep -qF 'respawn-window' "$TAB_MENU" || { echo "$t: the tab menu respawns a whole window" >&2; exit 1; }
  tm split-window -d -t main:0 /bin/sh
  tm set -p -t main:0.1 @daneel_noclicks 1
  # a pane drag in the middle of it: the undo ends it, its pane's style too
  tm set-environment -gh DPD_S "$(tm display -p -t main:0.0 '#{pane_id}')"; tm set -p -t main:0.0 window-style 'fg=red'
  tm source-file "$BAR_OFF"
  [ -z "$(tm show -pqv -t main:0.0 window-style)" ] || { echo "$t: the undo left a lifted pane's style" >&2; exit 1; }
  [ -z "$(tm show -pqv -t main:0.1 @daneel_noclicks)" ] || { echo "$t: the undo left a pane's clicks switch" >&2; exit 1; }
  # the undo: no window keeps the option, no hook, and tmux's own pane keys are back
  [ -z "$(tm show -w -t main:0 pane-border-status 2>/dev/null)" ] || { echo "$t: the undo left a window's title row" >&2; exit 1; }
  # a window hook: show-hooks -gw lists it, -g never does (measured, 3.7b and 3.8a; a check on -g passed with the hook left)
  [ "$(hooks)" = 0 ] || { echo "$t: the undo left the title hook" >&2; exit 1; }
  [ "$(tm show-hooks -g | grep -c 'window-linked\[12\]')" = 0 ] || { echo "$t: the undo left the view tab hook" >&2; exit 1; }
  tm set-hook -g 'window-linked[12]' 'display-message x'
  [ "$(tm show-hooks -g | grep -c 'window-linked\[12\]')" = 1 ] || { echo "$t: a view tab hook left behind passed the check" >&2; exit 1; }
  tm set-hook -gu 'window-linked[12]'
  ! tm list-keys -T root | grep -qE ' Mouse(Down|Up|Drag|DragEnd)[13]Control3 ' || { echo "$t: the undo left a title's binding" >&2; exit 1; }
  # the pane drag's (board 21): its table, its detach hook, its variables
  [ "$(tm list-keys -T daneel-pane-drag 2>/dev/null | wc -l)" = 0 ] || { echo "$t: the undo left the pane drag table" >&2; exit 1; }
  ! tm show-hooks -g | grep -q 'client-detached\[12\]' || { echo "$t: the undo left the pane drag's detach hook" >&2; exit 1; }
  [ "$(tm show-hooks -g | grep -c '\[13\]')" = 0 ] || { echo "$t: the undo left a hook of shown is seen" >&2; exit 1; }
  tm set-hook -g 'client-focus-in[13]' 'display-message x'
  [ "$(tm show-hooks -g | grep -c '\[13\]')" = 1 ] || { echo "$t: a hook of shown is seen left behind passed the check" >&2; exit 1; }
  tm set-hook -gu 'client-focus-in[13]'
  # the layout's (relayout): window-renamed and pane-title-changed are a window's and a pane's (show-hooks -gw), the rest a session's (-g)
  relayoutHooks() { { tm show-hooks -g; tm show-hooks -gw; } | grep -c '\[14\]' || true; }
  [ "$(relayoutHooks)" = 0 ] || { echo "$t: the undo left a hook of the layout's" >&2; exit 1; }
  tm set-hook -g 'pane-title-changed[14]' 'display-message x'
  [ "$(relayoutHooks)" = 1 ] || { echo "$t: a hook of the layout's left behind passed the check" >&2; exit 1; }
  tm set-hook -gu 'pane-title-changed[14]'
  [ -z "$(tm show-environment -gh 2>/dev/null | grep '^DPD_' || true)" ] || { echo "$t: the undo left a pane drag variable" >&2; exit 1; }
  # negatives: a hook and a variable left behind are seen
  tm set-hook -g 'client-detached[12]' 'display-message x'; tm set-environment -gh DPD_S x
  tm show-hooks -g | grep -q 'client-detached\[12\]' && [ -n "$(tm show-environment -gh 2>/dev/null | grep '^DPD_' || true)" ] || { echo "$t: a pane drag hook or variable left behind passed the check" >&2; exit 1; }
  tm set-hook -gu 'client-detached[12]'; tm set-environment -gu DPD_S
  panes() { tm list-keys -T root | grep -E ' -T root +(MouseDown1Pane|MouseDown2Pane|MouseDrag1Pane|DoubleClick1Pane|TripleClick1Pane|MouseDown3Pane) '; }
  # but MouseDown3Pane, whose menu comes back as the safe copy
  own=$PANE_STOCK ownSafe=$TMPDIR/pane-stock-safe; grep -v ' MouseDown3Pane ' "$own" >"$ownSafe"
  panes | grep -v ' MouseDown3Pane ' >"$TMPDIR/panes"
  cmp -s "$TMPDIR/panes" "$ownSafe" || { echo "$t: the undo did not put tmux's pane keys back" >&2; diff "$TMPDIR/panes" "$ownSafe" >&2; exit 1; }
  # and the file is tmux's own: a server that never had Daneel
  "$t" -S "$TMPDIR/p" -f /dev/null new-session -d /bin/sh
  "$t" -S "$TMPDIR/p" list-keys -T root | grep -E ' -T root +(MouseDown1Pane|MouseDown2Pane|MouseDrag1Pane|DoubleClick1Pane|TripleClick1Pane|MouseDown3Pane) ' >"$TMPDIR/own"
  "$t" -S "$TMPDIR/p" kill-server
  cmp -s "$TMPDIR/own" "$own" || { echo "$t: $own is not tmux's own pane keys" >&2; diff "$TMPDIR/own" "$own" >&2; exit 1; }
  # and its menus on a right press: the undo binds the safe copies (SAFE_MENUS; the whole table is compared below), without a hole of tmux's
  # own; and the file is tmux's own
  menus() { "$t" -S "$1" list-keys -T root | grep -E ' -T root +(MouseDown3StatusLeft|MouseDown3Empty|M-MouseDown3(Pane|Status|StatusLeft|Empty)) '; }
  [ "$(menus "$s" | wc -l)" = "$(wc -l <"$MENU_STOCK")" ] || { echo "$t: the undo did not put tmux's right-press menus back" >&2; menus "$s" >&2; exit 1; }
  if tm list-keys -T root | grep -E "$holes"; then echo "$t: the undo brought back a menu that runs a name, a word or a whole tab's respawn" >&2; exit 1; fi
  "$t" -S "$TMPDIR/p" -f /dev/null new-session -d /bin/sh
  menus "$TMPDIR/p" >"$TMPDIR/own-menus"
  "$t" -S "$TMPDIR/p" list-keys -T root >"$TMPDIR/own-root"
  "$t" -S "$TMPDIR/p" show -g status-format >"$TMPDIR/own-status"
  "$t" -S "$TMPDIR/p" kill-server
  cmp -s "$TMPDIR/own-menus" "$MENU_STOCK" || { echo "$t: $MENU_STOCK is not tmux's own menus" >&2; diff "$TMPDIR/own-menus" "$MENU_STOCK" >&2; exit 1; }
  # and the whole root table, which the keep of a person's own bindings takes for no one's (bar.nix ownLines)
  cmp -s "$TMPDIR/own-root" "$ROOT_STOCK" || { echo "$t: $ROOT_STOCK is not tmux's own root table" >&2; diff "$TMPDIR/own-root" "$ROOT_STOCK" >&2; exit 1; }
  # the off gives a status line still Daneel's tmux's own text (bar.nix): that text is this tmux's
  cmp -s "$TMPDIR/own-status" "$STATUS_STOCK" || { echo "$t: $STATUS_STOCK is not tmux's own status lines" >&2; diff "$TMPDIR/own-status" "$STATUS_STOCK" >&2; exit 1; }
  # negative: a pane key that is not tmux's own is seen
  tm bind -n MouseDown1Pane select-pane -t =; panes >"$TMPDIR/panes"
  if grep -v ' MouseDown3Pane ' "$TMPDIR/panes" | cmp -s - "$ownSafe"; then echo "$t: a changed pane key passed the stock check" >&2; exit 1; fi
  tm source-file "$own"
  # negatives: what each check above is to see, it sees (a hook left behind; a window of one pane with a row; a window's option)
  tm set-hook -g 'window-layout-changed[12]' 'display-message x'
  [ "$(hooks)" = 1 ] || { echo "$t: a title hook left behind passed the check" >&2; exit 1; }
  tm set-hook -gu 'window-layout-changed[12]'
  tm kill-pane -t main:0.1; tm set -w -t main:0 pane-border-status top
  [ "$(bs main:0)" != off ] || { echo "$t: a title row on one pane passed the check" >&2; exit 1; }
  [ -n "$(tm show -w -t main:0 pane-border-status 2>/dev/null)" ] || { echo "$t: a window's option left passed the check" >&2; exit 1; }
  tm set -uw -t main:0 pane-border-status
  # nothing in the hidden environment, nor of the layout on a session (what a service pushed, and the rename marks, the old ones of the
  # whole server too: set here by hand)
  for v in COUNTS UNTIL ROWS_MAX HIDDEN SEL SELECT_ONE ESC RENAMES RENAMER RENAMING DOUBT RMT RMT_N0 RMT_M127 RMT_U5 RMT_FC HV_RN HV_V; do tm set-environment -gh DANEEL_$v 1; done; for v in X0 X63 S11 H P1 V2 W63 G UA UB; do tm set-environment -h -t main DANEEL_RMT_$v 1; done; for o in daneel_hint daneel_room daneel_nrows away away_since away_before away_gen daneel_glines daneel_bar_top daneel_l0 daneel_ggeom daneel_gdrop; do tm set -t main @$o 1; done; tm set -t main @hint mine
  tm set -w -t main:0 @daneel_gline 1; tm set -w -t main:0 @daneel_gct 1
  traces() { tm show-environment -gh | grep '^DANEEL_' || true; tm show-environment -h -t main | grep '^DANEEL_' || true; tm show -t main | grep -E '^@(daneel_|away)' || true; tm show -w -t main:0 | grep -E '^@daneel_g' || true; }
  # 18 variables, 10 of the session's own (remote.rs: the layout's lines, the hover's, the marks'), 12 options of the session and 2 of the
  # window, the three rename marks among them
  [ "$(traces | wc -l)" -ge 42 ] && [ "$(traces | grep -cE '^DANEEL_RENAM(ES|ER|ING)=')" = 3 ] && [ "$(traces | grep -cE '^DANEEL_RMT_([XSHPVWG]|U[AB0-9])')" = 11 ] || { echo "$t: the traces set by hand are not seen" >&2; exit 1; }
  tm source-file "$BAR_OFF"; [ -z "$(traces)" ] || { echo "$t: the undo left:" >&2; traces >&2; exit 1; }
  [ "$(tm show -qv -t main @hint)" = mine ] || { echo "$t: the undo took a person's own @hint" >&2; exit 1; }
  [ -z "$(tm show -gqv @daneel_rows)$(tm show -gqv @daneel_rows_at)" ] || { echo "$t: the undo left the layout's options" >&2; exit 1; }
  # and every global option of the bar's (audit D3a: undrag was checked for two)
  { [ "$(tm list-keys -T root | grep -E ' Wheel(Up|Down)Status' | tr -s ' ')" = "$stockWheel" ]; } || { echo "$t: the undo did not put tmux's wheel back" >&2; exit 1; }
  ! tm list-keys -T root | grep -qE ' Mouse(Down|Up)3StatusDefault | Mouse(Up|DragEnd)3Status ' || { echo "$t: the undo left a right-click binding" >&2; exit 1; }
  left=$(tm show -g | grep -E '^@daneel_' || true)
  [ -z "$left" ] || { echo "$t: the undo left: $left" >&2; exit 1; }
  # the selection's (select.nix): tmux's Ctrl+click swaps windows again, its other keys and Escape are bound to nothing, no detach hook
  [ "$(rootKey C-MouseDown1Status)" = "$stockCtrl" ] || { echo "$t: the undo did not put tmux's Ctrl+click back" >&2; exit 1; }
  selectKeys() { tm list-keys -T root | grep -E ' -T root +([MS]-(MouseDown1|SecondClick1|TripleClick1)Status|C-(SecondClick1|TripleClick1)Status|Escape) ' || true; }
  [ -z "$(selectKeys)" ] || { echo "$t: the undo left:" >&2; selectKeys >&2; exit 1; }
  if tm show-hooks -g | grep -qE 'client-(detached|session-changed)\[15\]'; then echo "$t: the undo left a hook of the selection's" >&2; exit 1; fi
  tm bind -n Escape send-keys Escape; [ -n "$(selectKeys)" ] || { echo "$t: a selection's key left behind passed the check" >&2; exit 1; }
  tm unbind -n Escape
  # an Escape of a person's own is not the undo's to take; the selection's, bound while DANEEL_ESC says so, is
  escapeKey() { tm list-keys -T root | grep -E ' -T root +Escape ' || true; }
  tm bind -n Escape set-option -g @mine 1; tm source-file "$BAR_OFF"
  grep -qF '@mine' <<<"$(escapeKey)" || { echo "$t: the undo took a person's own Escape" >&2; exit 1; }
  tm set-environment -gh DANEEL_ESC 1; tm bind -n Escape if -F '#{E:@daneel_chosen}' 'display-message x'; tm source-file "$BAR_OFF"
  [ -z "$(escapeKey)" ] || { echo "$t: the undo left the selection's Escape: $(escapeKey)" >&2; exit 1; }
  [ "$(tm list-keys -T daneel-drag 2>/dev/null | wc -l)" = 0 ] || { echo "$t: the undo left the drag table" >&2; exit 1; }
  # tmux's own menu but its Respawn and Rename, which are ours made safe (bar.nix firstPane: respawn-window -k ends a 3.8a server on a tab of
  # two panes; stockRename: a tab's name ran as a command), and the safe menus' mark (bar.nix safeMark)
  noOurs() { sed -E 's/#\{@daneel_safe\}//; s/Respawn R \{.*\} "#\{\?pane_marked/Respawn R {} "#{?pane_marked/; s/Rename n \{.*\} ("")?(\x27\x27)? "New After"/Rename n {} "New After"/'; }
  back=$(rootKey MouseDown3Status)
  [ "$(noOurs <<<"$back")" = "$(noOurs <<<"$stock")" ] || { echo "$t: the undo did not put tmux's menu back" >&2; exit 1; }
  grep -qF 'Respawn R { respawn-window -k }' <<<"$stock" || { echo "$t: tmux's own Respawn is not what the copy replaced: $stock" >&2; exit 1; }
  if ! grep -qF 'respawn-pane -k' <<<"$back" || grep -qF 'respawn-window' <<<"$back"; then echo "$t: the menu put back respawns a whole window: $back" >&2; exit 1; fi
  grep -qF 'Rename n { command-prompt -F -I "#W"' <<<"$stock" || { echo "$t: tmux's own Rename is not what the copy replaced: $stock" >&2; exit 1; }
  # the copy's Rename, whole, as list-keys prints it (it leaves out the --s): each part of it keeps a name from running (bar.nix stockRename)
  want='Rename n { set-option -Fg -t "#{window_id}" @rename_from "##{window_name}" ; command-prompt -b -I "##{@rename_from}" -p (rename-window) { set-option -w -t "#{window_id}" @rename_to "%1" ; rename-window -t "#{window_id}" "##{@rename_to}" ; set-option -uw -t "#{window_id}" @rename_to } ; set-option -gu @rename_from }'
  got=$(sed -E 's/.*(Rename n \{.*\}) \x27\x27 "New After".*/\1/' <<<"$back")
  [ "$got" = "$want" ] || { echo "$t: the menu put back does not rename as bar.nix's copy does: $got" >&2; exit 1; }
  # a line that tmux refuses fails the load, as it must. Measured on 3.7b: an unterminated "…" at the end of a file loads
  # with rc 0; an unknown command or a bind with too few arguments fails with rc 1.
  printf 'bind -n\n' >"$TMPDIR/bad.conf"
  if tm source-file "$BAR_ON" "$TMPDIR/bad.conf" 2>/dev/null; then echo "$t: a broken line loaded" >&2; exit 1; fi
  tm kill-server; rm -f "$s"
  # A deploy into a running server (live.nix): a generation's lines run the undo that the server has recorded before their own, so a
  # rollback leaves nothing of the newer one. On a server of its own.
  lv=$TMPDIR/lv; tv() { "$t" -S "$lv" "$@"; }
  tv -f /dev/null new-session -d -s main /bin/sh
  tv set -g default-shell /bin/sh
  record() { tv show -gqv @daneel_undo; }
  # list-keys pads its columns to the longest key bound: squeezed
  ctrlClick() { tv list-keys -T root | grep -E ' -T root +C-MouseDown1Status ' | tr -s ' '; }
  # what of the selection is left: its Ctrl+click, an Escape that names its option, its hooks, what is chosen and that Escape is ours
  selection() {
    tv show-environment -gh | grep -E '^DANEEL_(SEL|ESC)=' || true
    [ "$(ctrlClick)" = "$(tr -s ' ' <<<"$stockCtrl")" ] || echo "Ctrl+click: $(ctrlClick)"
    tv list-keys -T root | grep -E ' -T root +Escape .*@daneel_chosen' || true
    tv show-hooks -g | grep -E 'client-(detached|session-changed)\[15\]' || true
  }
  # this generation, with something chosen on the bar: the Escape that `daneel select` binds then
  choose() { tv source-file "$LIVE_ON"; tv set-environment -gh DANEEL_SEL ' c@1 '; tv run-shell -C '#{@daneel_esc_on}'; }
  choose
  [ "$(selection | grep -c .)" = 6 ] || { echo "$t: the selection is not all there: $(selection)" >&2; exit 1; }
  newer=$(record)
  # a rollback to a generation that has the record: the newer one's undo runs, then its own
  tv source-file "$LIVE_OLD" || { echo "$t: the older generation did not load over the newer" >&2; exit 1; }
  [ -z "$(selection)" ] || { echo "$t: the rollback left: $(selection)" >&2; exit 1; }
  case $newer in /*-daneel-undo-*.conf) ;; *) echo "$t: no record of the undo: '$newer'" >&2; exit 1 ;; esac
  older=$(record); [ -n "$older" ] && [ "$older" != "$newer" ] || { echo "$t: the rollback recorded '$older' after '$newer'" >&2; exit 1; }
  [ -n "$(tv show -gqv @daneel_rows)" ] && [ "$(tv list-keys -T daneel-drag | wc -l)" -gt 10 ] || { echo "$t: the older generation is not on" >&2; exit 1; }
  # a record that the store no longer has adds nothing: the own undo runs, the newer one's keys stay, the record is the own
  choose
  tv set -g @daneel_undo /nix/store/00000000000000000000000000000000-daneel-undo-0000000000000000.conf
  tv set -g @daneel_state 1
  tv source-file "$LIVE_OLD" || { echo "$t: a record that is gone failed the load" >&2; exit 1; }
  [ "$(selection | grep -c .)" = 6 ] || { echo "$t: with the record gone, left of the selection: $(selection)" >&2; exit 1; }
  [ -z "$(tv show -gqv @daneel_state)" ] || { echo "$t: with the record gone the own undo did not run" >&2; exit 1; }
  [ "$(record)" = "$older" ] || { echo "$t: the record after one that is gone: $(record)" >&2; exit 1; }
  # only a file that is a generation's undo in the store is run from the record: one outside it, one reached through the store by `..` (tmux's
  # fnmatch lets `*` match a `/`), and a pattern (source-file globs what it is given: it ran every undo there is) are not
  evil=$TMPDIR/x-daneel-undo-y; echo 'set -g @marker 1' >"$evil"
  store=${LIVE_ON%/*}
  for bad in "$evil" "$store/../..$evil" "$store/*-daneel-undo-*"; do
    choose; tv set -g @daneel_undo "$bad"
    tv source-file "$LIVE_OLD" || { echo "$t: a record of $bad failed the load" >&2; exit 1; }
    [ -z "$(tv show -gqv @marker)" ] && [ "$(selection | grep -c .)" = 6 ] || { echo "$t: a record of $bad was run" >&2; exit 1; }
    choose; tv set -g @daneel_undo "$bad"; tv source-file "$LIVE_OFF_OLD"
    [ -z "$(tv show -gqv @marker)" ] && [ "$(selection | grep -c .)" = 6 ] || { echo "$t: off ran a record of $bad" >&2; exit 1; }
  done
  # off runs the recorded undo (its own lines here know no selection), and takes the record out, one that is gone too
  choose; tv source-file "$LIVE_OFF_OLD"
  [ -z "$(selection)$(record)" ] || { echo "$t: off after the newer one left: $(selection) $(record)" >&2; exit 1; }
  choose; tv set -g @daneel_undo /nix/store/00000000000000000000000000000000-daneel-undo-0000000000000000.conf; tv source-file "$LIVE_OFF_OLD"
  [ -z "$(record)" ] || { echo "$t: off left the record: $(record)" >&2; exit 1; }
  # a rollback to a generation from before the record runs only what that one knows: the selection stays (documented)
  choose; tv source-file "$OFF_BEFORE"
  [ "$(selection | grep -c .)" = 6 ] || { echo "$t: an undo from before the record took the selection out: $(selection)" >&2; exit 1; }
  # and the record stays, for its one-command cure
  tv source-file -F '#{@daneel_undo}'
  [ -z "$(selection)$(record)" ] || { echo "$t: the recorded undo by hand left: $(selection) $(record)" >&2; exit 1; }
  # the same lines again run no undo (no blink): an option that only the undo unsets stays; with another record it goes
  tv source-file "$LIVE_ON"; tv set -g @daneel_state 1; tv source-file "$LIVE_ON"
  [ "$(tv show -gqv @daneel_state)" = 1 ] || { echo "$t: the same generation again ran its undo" >&2; exit 1; }
  tv set -g @daneel_undo /nix/store/00000000000000000000000000000000-daneel-undo-0000000000000000.conf; tv source-file "$LIVE_ON"
  [ -z "$(tv show -gqv @daneel_state)" ] || { echo "$t: with another record the undo did not run" >&2; exit 1; }
  # a choice that came in while a load was on its way (source-file lets other commands in) has its Escape at the end of the load
  tv set-environment -gh DANEEL_SEL ' c@1 '; tv source-file "$LIVE_ON"
  [ "$(selection | grep -c .)" = 6 ] || { echo "$t: chosen tabs and no Escape after a load: $(selection)" >&2; exit 1; }
  # off, after on: no option of Daneel's is left, the record neither
  ours() { { tv show-options -g; tv show-options -gw; tv show-options -s; } | grep -E '^@daneel_' || true; }
  [ -n "$(ours)" ] || { echo "$t: no option of Daneel's is seen" >&2; exit 1; }
  tv source-file "$LIVE_OFF"
  [ -z "$(ours)" ] || { echo "$t: off left: $(ours)" >&2; exit 1; }
  tv kill-server; rm -f "$lv"
  # A change of generation keeps what was set meanwhile, and resizes no pane (undo-names.nix). A client, as the layout is a client's: in a pane
  # of another server. Twelve tabs in two groups, one folded, so that there are several status lines; hosts hidden, an away line, a title row.
  lv=$TMPDIR/kv; lo=$TMPDIR/ko; winch=$TMPDIR/winch
  to() { "$t" -S "$lo" "$@"; }
  # a configuration and a state folder of its own, for `daneel group fold` and the layout that reads it
  kc=$TMPDIR/kc ks=$TMPDIR/ks; mkdir -p "$kc/daneel" "$ks"; echo '{}' >"$kc/daneel/config.json"
  env XDG_CONFIG_HOME="$kc" XDG_STATE_HOME="$ks" "$t" -S "$lv" -f /dev/null new-session -d -s main -x 90 -y 24 /bin/sh
  tv set -g default-shell /bin/sh
  to -f /dev/null new-session -d -s lab -x 90 -y 24 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $lv attach -t main"
  # a pane that counts its SIGWINCHes, the upper one of its window: the row of its title is one of its lines
  # (a shell runs a trap when its foreground child ends, hence the short sleeps; in `read` bash did not run it, measured)
  printf 'trap "echo w >>%s" WINCH\necho ready >>%s\nwhile :; do sleep 0.02; done\n' "$winch" "$winch" >"$TMPDIR/winch.sh" # sleep: the step of the counting loop
  winches() { grep -c w "$winch" || true; }
  winched() { [ "$(winches)" -ge "$1" ]; }
  kept() {
    tv show-environment -gh | grep -E '^DANEEL_(HIDDEN|COUNTS|UNTIL|BACK_[0-9]+|NEXT_[0-9]+)=' || true
    tv show -g | grep -E '^@daneel_(gauto|status_room) ' || true
    tv show -t main | grep -E '^(status |@daneel_(gshown|glines|bar_top|l[0-9]+|gheads) |@away)' || true
    for w in $(tv list-windows -t main -F '#{window_id}'); do
      echo "$w $(tv show -wqv -t "$w" pane-border-status)/$(tv show -wqv -t "$w" @daneel_border) $(tv show -w -t "$w" | grep -E '^@daneel_g(line|col|slot|fold) ' | tr '\n' ' ')"
    done
  }
  settle() { tv run-shell "#{@daneel_rows}"; }
  # the state, on the generation in $1
  setUp() {
    tv source-file "$1"
    await "a client" 10 eq 1 tv display -p -t main '#{session_attached}'
    tv set-environment -gh DANEEL_CELL_MIN 40; tv set-environment -gh DANEEL_UNTIL 9999999999; tv set-environment -gh DANEEL_COUNTS C
    tv set-environment -gh DANEEL_HIDDEN '␞1.1 host-a␞'; tv set -t main @away 'since 10:00'
    # where `prefix a` and `b` of a client have been (by its pid)
    tv set-environment -gh "DANEEL_BACK_$(tv display -p '#{client_pid}')" x; tv set-environment -gh "DANEEL_NEXT_$(tv display -p '#{client_pid}')" y
    TMUX=$lv,1,0 XDG_CONFIG_HOME=$kc XDG_STATE_HOME=$ks sh -c "$(tv show -gv @daneel_group_cmd) fold two" >/dev/null
    settle
  }
  # of selection()'s lines: the two variables and the Escape key itself
  chosenAndEscape='^DANEEL_|-T root +Escape '
  tv source-file "$LIVE_ON"
  for n in 2 3 4 5 6 7 8 9 10 11 12; do tv new-window -d -t main -n "tab$n" /bin/sh; done
  for n in 1 2 3 4 5 6; do tv set -w -t "main:$n" @daneel_group one; done
  for n in 7 8 9; do tv set -w -t "main:$n" @daneel_group two; done
  : >"$winch"
  tv split-window -d -b -t main:0 "sh $TMPDIR/winch.sh"
  await "the counting pane" 10 grep -q ready "$winch"
  pane=$(tv list-panes -t main:0 -F '#{pane_id}' | head -1)
  setUp "$LIVE_ON"
  before=$(kept)
  for want in DANEEL_HIDDEN= DANEEL_BACK_ DANEEL_NEXT_ '@daneel_gauto ' '^status [3-9]' '@daneel_gfold 1' ' top/' '@away '; do
    grep -qE -- "$want" <<<"$before" || { echo "$t: the state to keep has no $want: $before" >&2; exit 1; }
  done
  # the control: a real resize is counted
  : >"$winch"; tv resize-pane -t "$pane" -U 2; await "a resize counted" 10 winched 1
  tv resize-pane -t "$pane" -D 2; await "the second resize counted" 10 winched 2
  before=$(kept)
  # tmux 3.8a sends a resize at once and holds the next ones for 250 ms (server-client.c, server_client_check_pane_resize): those become one
  # SIGWINCH, or two where the size ends as it was (it resizes twice then, so that the program sees a change). So a quiet time before the load and after it: without it the load's own could not be told.
  quiet() { sleep 0.4; } # sleep: longer than tmux's 250 ms resize timer
  quiet; : >"$winch"
  # chosen tabs go with the load, whole: what is chosen, its Escape and that the Escape is ours
  tv set-environment -gh DANEEL_SEL ' c@1 '; tv run-shell -C '#{@daneel_esc_on}'
  [ "$(selection | grep -cE "$chosenAndEscape")" = 3 ] || { echo "$t: nothing chosen before the load: $(selection)" >&2; exit 1; }
  # loaded(FILE): FILE sourced, and the layout run that ends it waited for: it is in the background, and may change the status lines late
  loaded() {
    local ran=$TMPDIR/ran; rm -f "$ran"
    sed "s|run-shell -b \"#{@daneel_rows}\" }\$|run-shell -b \"#{@daneel_rows} ; : >$ran\" }|" "$1" >"$TMPDIR/loaded.conf"
    grep -qF ": >$ran" "$TMPDIR/loaded.conf" || { echo "$t: $1 ends with no layout run" >&2; exit 1; }
    tv source-file "$TMPDIR/loaded.conf"; await "the layout run at the end of the load" 10 test -e "$ran"
  }
  if (loaded /dev/null) 2>/dev/null; then echo "$t: a load with no layout run was waited for as done" >&2; exit 1; fi
  loaded "$LIVE_NEXT"; [ "$(tv show -gqv @daneel_qq)" = 1 ] || { echo "$t: the next generation did not load" >&2; exit 1; }
  settle
  [ "$(kept)" = "$before" ] || { echo "$t: a change of generation lost what was set:" >&2; diff <(echo "$before") <(kept) >&2; exit 1; }
  if selection | grep -qE "$chosenAndEscape"; then echo "$t: a change of generation left part of the selection: $(selection)" >&2; exit 1; fi
  quiet
  [ "$(winches)" = 0 ] || { echo "$t: a change of generation resized the pane: $(winches) SIGWINCH" >&2; exit 1; }
  # and the count still counts after it
  tv resize-pane -t "$pane" -U 2; await "the resize after the load" 10 winched 1
  tv resize-pane -t "$pane" -D 2
  # negative: a recorded undo that takes out what was set, too
  setUp "$LIVE_WHOLE"; before=$(kept)
  quiet; : >"$winch"
  loaded "$LIVE_NEXT"; settle
  if [ "$(kept)" = "$before" ]; then echo "$t: an undo of everything left what was set as it was" >&2; exit 1; fi
  quiet
  [ "$(winches)" -ge 2 ] || { echo "$t: an undo of the title rows and the lines again were $(winches) SIGWINCH: the count would not see a resize" >&2; exit 1; }
  # M1: a generation without the pane titles (they are a configuration's choice) leaves no row and no format of an older one's, which
  # nothing would take out any more; a person's own format stays
  titles() { tv list-windows -t main -F '#{window_id}' | while read -r w; do tv show -wqv -t "$w" pane-border-status; done | grep -c top || true; }
  daneelFormat() { tv show -gv pane-border-format | grep -qF 'control|3'; }
  tv source-file "$LIVE_ON"
  { [ "$(titles)" -ge 1 ] && daneelFormat; } || { echo "$t: no title row before the generation without them" >&2; exit 1; }
  tv source-file "$LIVE_NOPANES"
  [ "$(titles)" = 0 ] || { echo "$t: a generation without the pane titles left $(titles) title rows" >&2; exit 1; }
  if daneelFormat; then echo "$t: a generation without the pane titles left their format" >&2; exit 1; fi
  tv set -g pane-border-format mine; tv source-file "$LIVE_NOPANES"
  [ "$(tv show -gv pane-border-format)" = mine ] || { echo "$t: a generation without the pane titles took a person's own format" >&2; exit 1; }
  # and a window's own pane-border-status where Daneel set no row (no @daneel_border) stays, though the format is Daneel's
  tv set -gu pane-border-format; tv source-file "$LIVE_ON"; tv set -w -t main:3 pane-border-status bottom; tv set -wu -t main:3 @daneel_border
  tv source-file "$LIVE_NOPANES"
  [ "$(tv show -wqv -t main:3 pane-border-status)" = bottom ] || { echo "$t: a generation without the pane titles took a window's own pane-border-status" >&2; exit 1; }
  tv set -wu -t main:3 pane-border-status
  # an Escape of a person's own, over which Daneel declined to bind (the click is the bar's own command): no load takes it over, so no clear
  # of the selection unbinds it
  tv source-file "$LIVE_ON"
  client=$(tv list-clients -F '#{client_name}') session=$(tv display -p -t main '#{session_id}')
  selectCmd() { TMUX=$lv,1,0 XDG_CONFIG_HOME=$kc XDG_STATE_HOME=$ks sh -c "$(tv show -gv @daneel_select_cmd) $1" >/dev/null; }
  theirs() { tv list-keys -T root | grep -E -- '-T root +Escape ' | grep -qF '@mine'; }
  tv bind -n Escape set-option -g @mine 1
  selectCmd "one '$client' '$session' window '$(tv display -p -t main:2 '#{window_id}')'"
  { tv show-environment -gh | grep -q '^DANEEL_SEL=' && theirs; } || { echo "$t: nothing chosen beside a person's Escape: $(selection)" >&2; exit 1; }
  tv source-file "$LIVE_ON"
  theirs || { echo "$t: a load bound Escape over a person's own: $(tv list-keys -T root | grep -E ' Escape ')" >&2; exit 1; }
  selectCmd "clear '$client'"
  theirs || { echo "$t: the selection's end took a person's Escape" >&2; exit 1; }
  if tv show-environment -gh | grep -qE '^DANEEL_(SEL|ESC)='; then echo "$t: the selection left: $(selection)" >&2; exit 1; fi
  tv unbind -n Escape
  tv kill-server; to kill-server; rm -f "$lv" "$lo"
  # The undo is whole. All that a line of a configuration can set, of a server with Daneel on, used, and then off, is that of a server that
  # never had it: the keys of every table, the options of every scope, the hooks and both environments. So a name that a line of the bar sets
  # and no undo takes back is red here, whoever forgot to list it. A client on both, as the layout is a client's.
  wa=$TMPDIR/wa wb=$TMPDIR/wb wo=$TMPDIR/wo; ws() { "$t" -S "$TMPDIR/$1" "${@:2}"; }
  # upServer NAME: three tabs, the second of two panes, and a client in a tab of the server wo
  upServer() {
    env XDG_CONFIG_HOME="$kc" XDG_STATE_HOME="$ks" "$t" -S "$TMPDIR/$1" -f /dev/null new-session -d -s main -x 90 -y 24 /bin/sh
    ws "$1" set -g default-shell /bin/sh
    ws "$1" new-window -d -t main -n two /bin/sh; ws "$1" split-window -d -t main:1 /bin/sh; ws "$1" new-window -d -t main -n three /bin/sh
    if [ -S "$wo" ]; then ws wo new-window -d "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $TMPDIR/$1 attach -t main"
    else ws wo -f /dev/null new-session -d -s lab -x 90 -y 24 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $TMPDIR/$1 attach -t main"; fi
    await "a client of $1" 10 eq 1 ws "$1" display -p -t main '#{session_attached}'
  }
  # list-keys pads its columns to the longest key bound: squeezed
  stateOf() {
    local w p
    ws "$1" list-keys | tr -s ' ' | sort | sed 's/^/key: /'
    ws "$1" show-options -s | sed 's/^/server: /'; ws "$1" show-options -g | sed 's/^/session, global: /'; ws "$1" show-options -gw | sed 's/^/window, global: /'
    ws "$1" show-hooks -g | sed 's/^/hook: /'; ws "$1" show-hooks -gw | sed 's/^/window hook: /'
    ws "$1" show-environment -g | sed 's/^/environment: /'; ws "$1" show-environment -gh | sed 's/^/hidden environment: /'
    ws "$1" show-options -t main | sed 's/^/session: /'; ws "$1" show-hooks -t main | sed 's/^/session hook: /'; ws "$1" show-environment -t main | sed 's/^/session environment: /'
    for w in 0 1 2; do ws "$1" show-options -w -t "main:$w" | sed "s/^/window $w: /"; done
    for p in 0.0 1.0 1.1 2.0; do ws "$1" show-options -p -t "main:$p" | sed "s/^/pane $p: /"; done
  }
  # What differs on purpose, and nothing else does:
  #   - six right presses have tmux's menus as Daneel's safe copies: tmux's own paste a tab's or a session's name and words of the screen into
  #     commands (pane.nix). The control server is given the same text.
  safeMenus() { ws "$1" source-file "$SAFE_MENUS"; }
  #   - what a person gave a tab with `daneel group set` is theirs, and there again when Daneel is on again.
  meant='^window [0-9]: @daneel_group '
  differs() { diff <(stateOf wb) <(stateOf wa | grep -vE "$meant"); }
  upServer wb; safeMenus wb
  # an agent's state in the second pane of the tab of two: an agent's own, which the off leaves, on both
  ws wb set -p -t main:1.1 @claude blocked:x
  # the control is tmux's own but for those six keys, whose holes it has not
  [ "$(ws wb list-keys -T root | grep -cE "$holes")" = 0 ] || { echo "$t: the safe menus have a hole: $(ws wb list-keys -T root | grep -E "$holes")" >&2; exit 1; }
  # used CONF: Daneel on by it, with a group, a tab chosen, a layout, a title row, a pane that takes no clicks, what the service pushes
  used() {
    ws wa source-file "$1"
    ws wa set -w -t main:2 @daneel_group one
    ws wa set-environment -gh DANEEL_CELL_MIN 40; ws wa set-environment -gh DANEEL_UNTIL 9999999999; ws wa set-environment -gh DANEEL_COUNTS C
    ws wa set-environment -gh DANEEL_HIDDEN '␞1.1 host-a␞'; ws wa set -t main @away 'since 10:00'; ws wa set -p -t main:1.1 @daneel_noclicks 1
    ws wa set-environment -gh DANEEL_SEL ' c@1 '; ws wa run-shell -C '#{@daneel_esc_on}'
    # the tab of two panes asks from its inactive one: its window's word (bar.nix wclaudeLines), which the off takes out
    ws wa set -p -t main:1.1 @claude blocked:x
    [ "$(ws wa show -wqv -t main:1 @daneel_wclaude)" = ask ] || { echo "$t: the tab of two panes has no word to take back: $(ws wa show -w -t main:1)" >&2; exit 1; }
    ws wa run-shell "#{@daneel_rows}"
    [ -n "$(ws wa show -qv -t main status)" ] && [ "$(ws wa show -wqv -t main:1 pane-border-status)" = top ] || { echo "$t: no layout or no title row to take back" >&2; exit 1; }
    [ "$(differs | grep -c '^>')" -ge 200 ] || { echo "$t: with Daneel on only $(differs | grep -c '^>') things differ: the comparison sees nothing" >&2; exit 1; }
  }
  for w in "$BAR_ON $BAR_OFF" "$LIVE_ON $LIVE_OFF"; do
    upServer wa; used "${w% *}"; ws wa source-file "${w#* }"
    [ -z "$(differs)" ] || { echo "$t: on and off (${w#* }) is not a server without Daneel (< without, > after the off):" >&2; differs | cut -c1-300 >&2; exit 1; }
    ws wa kill-server; rm -f "$wa"
  done
  # its negatives: one name of each kind that no undo knows is seen, and so is one of tmux's own that is gone
  upServer wa; used "$LIVE_ON"
  for line in 'bind y display-message x' 'bind -T daneel-other x display-message x' 'set -s @daneel_qq 1' 'set -g @daneel_qq 1' 'set -gw @daneel_qq 1' 'set -g status-left x' \
    "set-hook -g 'window-renamed[77]' 'display-message x'" "set-hook -g 'client-attached[77]' 'display-message x'" 'set-environment -g QQ 1' 'set-environment -gh QQ 1' \
    'set -t main @daneel_qq 1' 'set -w -t main:1 @daneel_qq 1' 'set -p -t main:1.1 @daneel_qq 1' 'unbind -n MouseDown1Status' 'unbind g' "set -gu 'status-format[1]'"; do
    printf '%s\n' "$line" >"$TMPDIR/forgotten.conf"; cat "$LIVE_OFF" "$TMPDIR/forgotten.conf" >"$TMPDIR/off-forgets.conf"
    ws wa source-file "$TMPDIR/off-forgets.conf"
    [ "$(differs | grep -c '^[0-9]')" = 1 ] || { echo "$t: '$line', which no undo takes back, gave $(differs | grep -c '^[0-9]') differences, not one: $(differs | cut -c1-300)" >&2; exit 1; }
    ws wa kill-server; rm -f "$wa"; upServer wa; ws wa source-file "$LIVE_ON"; ws wa set -p -t main:1.1 @claude blocked:x
  done
  # and an off that does not take the windows' words out is told: the comparison sees the word
  ws wa kill-server; rm -f "$wa"; upServer wa; used "$LIVE_ON"
  grep -vF "@daneel_wclaude ; }}" "$LIVE_OFF" >"$TMPDIR/off-keeps-word.conf"
  [ "$(($(wc -l <"$LIVE_OFF") - $(wc -l <"$TMPDIR/off-keeps-word.conf")))" = 1 ] || { echo "$t: the off has not one line that takes the windows' words out" >&2; exit 1; }
  ws wa source-file "$TMPDIR/off-keeps-word.conf"
  [ "$(differs | grep -c '^> window 1: @daneel_wclaude ask$')" = 1 ] && [ "$(differs | grep -c '^[<>]')" = 1 ] || { echo "$t: an off that leaves the windows' words was not told: $(differs | cut -c1-300)" >&2; exit 1; }
  # What a person set over Daneel's since is theirs: an off leaves it, whichever undo runs (the recorded one, the own one, both).
  theirKeys='root:MouseDown1Status root:DoubleClick1Status root:C-MouseDown1Status root:WheelUpStatus root:MouseDown3Status root:MouseUp3Status root:MouseDown1Pane root:M-MouseDown3Pane root:MouseDown1Control3 root:Escape prefix:a prefix:g prefix:u'
  theirs_() {
    local k
    for k in $theirKeys; do ws wa bind -T "${k%:*}" "${k#*:}" display-message mine; done
    ws wa set -g status-style bg=red; ws wa set -g message-style bg=red; ws wa set -g window-status-format mine; ws wa set -g window-status-current-format mine; ws wa set -g 'status-format[1]' mine; ws wa set -g pane-border-format mine
  }
  lost() {
    local k
    for k in $theirKeys; do ws wa list-keys -T "${k%:*}" | grep -E -- "-T ${k%:*} +${k#*:} +display-message mine\$" >/dev/null || echo "$k"; done
    for k in status-style message-style; do [ "$(ws wa show -gv "$k")" = bg=red ] || echo "$k"; done
    for k in window-status-format window-status-current-format 'status-format[1]' pane-border-format; do [ "$(ws wa show -gv "$k")" = mine ] || echo "$k"; done
  }
  gone=/nix/store/00000000000000000000000000000000-daneel-undo-0000000000000000.conf
  for w in recorded own; do
    ws wa source-file "$LIVE_ON"; ws wa set-environment -gh DANEEL_SEL ' c@1 '; ws wa run-shell -C '#{@daneel_esc_on}'
    [ "$(ws wa show-environment -gh DANEEL_ESC)" = DANEEL_ESC=1 ] || { echo "$t: the selection's Escape is not bound" >&2; exit 1; }
    theirs_; [ "$w" = recorded ] || ws wa set -g @daneel_undo "$gone"
    ws wa source-file "$LIVE_OFF"
    [ -z "$(lost)" ] || { echo "$t: off ($w undo) took what a person set: $(lost | tr '\n' ' ')" >&2; exit 1; }
    # and Daneel's lines beside the person's line 1 are tmux's own again, as on the server that never had them (audit: they stayed, read the
    # bar's options, and were the bar)
    # (the whole array but the person's line: lines 0 and 2 tmux's own, no line 3 to 12 left)
    [ "$(ws wa show -g status-format | grep -v '^status-format\[1\] ')" = "$(ws wb show -g status-format | grep -v '^status-format\[1\] ')" ] || { echo "$t: off ($w undo) left Daneel's status lines beside a person's line 1: $(ws wa show -g status-format | cut -c1-60 | tr '\n' ' ')" >&2; exit 1; }
  done
  # What a person bound on the bar's keys BEFORE Daneel's lines is theirs again after an off (bar.nix keepLine and backOf): through a load
  # again, a change of generation and either undo, in both parts (the bar's, the pane titles'), a key Daneel's lines only unbind among them,
  # and a -r with quotes in its command; one bound after Daneel's lines stays. tmux's own is no one's: on a fresh server, and after an off
  # (the safe menus on its keys), nothing is kept, so its menus come back as the safe copies (differs, above).
  wd=$TMPDIR/wd
  ownKeys='MouseDown3Status WheelUpStatus DoubleClick1Status MouseDrag1Status MouseDown3StatusDefault MouseDown1Pane M-MouseDown3Pane MouseDown1Control3'
  mine_() {
    local k
    for k in $ownKeys; do ws wd bind -n "$k" display-message "mine $k"; done
    ws wd bind -r -n MouseDown3Empty display-message 'mine "q" ;x'
  }
  # shellcheck disable=SC2046
  keptKeys() { printf '%s\n' $(ws wd show -gqv @daneel_kept) | sort | tr '\n' ' '; }
  # shellcheck disable=SC2086
  ownSorted() { printf '%s\n' $ownKeys MouseDown3Empty "$@" | sort | tr '\n' ' '; }
  notBack() {
    local k
    for k in $ownKeys; do [ "$(ws wd list-keys -T root "$k" 2>/dev/null | tr -s ' ')" = "bind-key -T root $k display-message \"mine $k\"" ] || echo "$k"; done
    [ "$(ws wd list-keys -T root MouseDown3Empty | tr -s ' ')" = 'bind-key -r -T root MouseDown3Empty display-message "mine \"q\" ;x"' ] || echo MouseDown3Empty
    [ "$(ws wd list-keys -T root WheelDownStatus | tr -s ' ')" = 'bind-key -T root WheelDownStatus display-message late' ] || echo 'WheelDownStatus (bound after the lines)'
    ws wd show -g | grep -E '^@daneel_(was|kept)' | cut -c1-80
  }
  # OFF ON...: the person's bindings, each ON loaded, one bound after them, the recorded undo of the last ON gone where OFF is `own:`, then OFF
  cycle() {
    local off=$1 on
    shift
    upServer wd; mine_
    for on in "$@"; do ws wd source-file "$on"; done
    ws wd bind -n WheelDownStatus display-message late
    case $off in own:*) off=${off#own:}; ws wd set -g @daneel_undo "$gone" ;; esac
    ws wd source-file "$off"
  }
  for w in "$LIVE_OFF" "own:$LIVE_OFF"; do
    upServer wd; mine_; ws wd source-file "$LIVE_ON"
    [ "$(keptKeys)" = "$(ownSorted)" ] || { echo "$t: the keep kept $(keptKeys), not the person's $(ownSorted)" >&2; exit 1; }
    ws wd kill-server; rm -f "$wd"
    cycle "$w" "$LIVE_ON" "$LIVE_ON" "$LIVE_NEXT"
    [ -z "$(notBack)" ] || { echo "$t: off (${w%%:*}) after on, on again, a change of generation did not give back the person's own: $(notBack | tr '\n' ' ')" >&2; exit 1; }
    # and on again over the safe menus and the person's bindings that the off gave back: theirs are kept, the safe menus are not
    ws wd source-file "$LIVE_ON"
    [ "$(keptKeys)" = "$(ownSorted WheelDownStatus)" ] || { echo "$t: on after an off kept $(keptKeys), not the person's $(ownSorted WheelDownStatus)" >&2; exit 1; }
    ws wd kill-server; rm -f "$wd"
  done
  upServer wd; ws wd source-file "$LIVE_ON"
  [ -z "$(keptKeys | tr -d ' ')" ] || { echo "$t: on a fresh server the keep kept tmux's own: $(keptKeys)" >&2; exit 1; }
  ws wd source-file "$LIVE_OFF"; ws wd source-file "$LIVE_ON"
  [ -z "$(keptKeys | tr -d ' ')" ] || { echo "$t: after an off the keep kept the safe menus: $(keptKeys)" >&2; exit 1; }
  ws wd kill-server; rm -f "$wd"
  # its negatives: an off without the give-back, one with it before the undo's own backs (they bind tmux's own over it), a generation whose
  # recorded undo has none (the next one's own undo then finds tmux's own there and drops the records), and a keep that does not know tmux's own
  grep -v 'mouse-back[.]sh' "$LIVE_OFF" >"$TMPDIR/off-no-back.conf"
  [ "$(($(wc -l <"$LIVE_OFF") - $(wc -l <"$TMPDIR/off-no-back.conf")))" = 2 ] || { echo "$t: the off has not two give-backs" >&2; exit 1; }
  awk 'FNR == NR { if ($0 ~ /mouse-back[.]sh/) b = b $0 "\n"; next } /mouse-back[.]sh/ { next } { print } /set-environment -gh DANEEL_MINE / && !done { printf "%s", b; done = 1 }' "$LIVE_OFF" "$LIVE_OFF" >"$TMPDIR/off-back-first.conf"
  if [ "$(wc -l <"$TMPDIR/off-back-first.conf")" != "$(wc -l <"$LIVE_OFF")" ] || cmp -s "$TMPDIR/off-back-first.conf" "$LIVE_OFF"; then echo "$t: the negative with the give-back first is not one" >&2; exit 1; fi
  for w in "own:$TMPDIR/off-no-back.conf|$LIVE_ON" "own:$TMPDIR/off-back-first.conf|$LIVE_ON" "$LIVE_OFF|$LIVE_NO_BACK $LIVE_NEXT"; do
    # shellcheck disable=SC2086
    cycle "${w%%|*}" ${w#*|}
    # (not grep -q: under pipefail its early exit broke notBack's pipe, and the negative read as green)
    # shellcheck disable=SC2143
    [ -n "$(notBack | grep -v '^@daneel_')" ] || { echo "$t: the person's own came back without the give-back where it belongs (${w%%|*}, ${w#*|}): the check sees nothing" >&2; exit 1; }
    ws wd kill-server; rm -f "$wd"
  done
  # (a keep that knows neither tmux's own table nor the undo's bindings, which are tmux's own text where they are not a safe menu: its backs
  # a table of one key no one presses)
  printf '%s\n' 'bind -T daneel-was F12 display-message x' >"$TMPDIR/backs-none.conf"
  sed -E "s|/nix/store/[a-z0-9]+-daneel-mouse-own|/dev/null|; s|/nix/store/[a-z0-9]+-daneel-mouse-backs|$TMPDIR/backs-none.conf|" "$LIVE_ON" >"$TMPDIR/on-keeps-own.conf"
  upServer wd; ws wd source-file "$TMPDIR/on-keeps-own.conf"
  [ -n "$(keptKeys | tr -d ' ')" ] || { echo "$t: a keep that does not know tmux's own kept none of it: the check sees nothing" >&2; exit 1; }
  ws wd kill-server; rm -f "$wd"
  # withScript CONF NAME SED OUT: CONF with its copy of the script NAME (mouse-keep.sh, mouse-back.sh) changed by SED, for a negative
  withScript() {
    local s
    s=$(grep -o "/nix/store/[a-z0-9]*-$2" "$1" | head -1)
    [ -n "$s" ] || { echo "$t: $1 names no $2" >&2; exit 1; }
    sed -e "$3" "$s" >"$TMPDIR/$2"
    ! cmp -s "$s" "$TMPDIR/$2" || { echo "$t: the change of $2 for a negative changed nothing" >&2; exit 1; }
    sed "s|$s|$TMPDIR/$2|g" "$1" >"$4"
  }
  # On a server of another tmux than root-stock.conf's (here: a keep that knows none of tmux's own), tmux's own menus with holes are still
  # no one's; its negative, without that rule, keeps them.
  holed='MouseDown3Status M-MouseDown3Status MouseDown3StatusLeft M-MouseDown3StatusLeft MouseDown3Pane M-MouseDown3Pane'
  keptHoled() { local k; for k in $holed; do case " $(keptKeys) " in *" $k "*) echo "$k" ;; esac; done; }
  withScript "$TMPDIR/on-keeps-own.conf" mouse-keep.sh '/[*]respawn-window[*] |/d' "$TMPDIR/on-keeps-holes.conf"
  for w in "$TMPDIR/on-keeps-own.conf|" "$TMPDIR/on-keeps-holes.conf|no rule"; do
    upServer wd; ws wd source-file "${w%|*}"
    if [ -z "${w#*|}" ]; then [ -z "$(keptHoled)" ] || { echo "$t: a keep that knows none of tmux's own kept its menus with holes: $(keptHoled | tr '\n' ' ')" >&2; exit 1; }
    else [ "$(keptHoled | wc -l)" = 6 ] || { echo "$t: a keep without the holes' rule kept $(keptHoled | tr '\n' ' '): the check sees nothing" >&2; exit 1; }; fi
    ws wd kill-server; rm -f "$wd"
  done
  # A change of generation whose safe menus differ (as a fix of one would): what the older one's undo bound is Daneel's (safeMark), never
  # kept, so the off gives back no older menu; its negative, copies without the mark, are kept.
  for w in "$LIVE_ALT_MARKED|" "$LIVE_ALT_UNMARKED|unmarked"; do
    upServer wd; ws wd source-file "${w%|*}"; ws wd source-file "$LIVE_ON"
    if [ -z "${w#*|}" ]; then [ -z "$(keptKeys | tr -d ' ')" ] || { echo "$t: after a generation with other safe menus the keep kept $(keptKeys)" >&2; exit 1; }
    else [ -n "$(keptKeys | tr -d ' ')" ] || { echo "$t: unmarked safe menus of another generation were not kept: the check sees nothing" >&2; exit 1; }; fi
    ws wd kill-server; rm -f "$wd"
  done
  # From a generation as main's was before the mark (the same safe menus without it): its recorded undo binds them, this one's own undo
  # leaves them as not Daneel's, and only the keep's comparison with the undo's own bindings (as tmux prints them) takes them for no one's;
  # its negative, a keep whose undo's own is one key no one presses, keeps the pane menus (the tab and session menus name @rename_to).
  sed -E "s|/nix/store/[a-z0-9]+-daneel-mouse-backs|$TMPDIR/backs-none.conf|" "$LIVE_ON" >"$TMPDIR/on-no-backs.conf"
  for w in "$LIVE_ON|" "$TMPDIR/on-no-backs.conf|no backs"; do
    upServer wd; ws wd source-file "$LIVE_MAIN_LIKE"; ws wd source-file "${w%|*}"
    if [ -z "${w#*|}" ]; then [ -z "$(keptKeys | tr -d ' ')" ] || { echo "$t: after a generation with the safe menus unmarked the keep kept $(keptKeys)" >&2; exit 1; }
    else [ "$(keptKeys)" = "M-MouseDown3Pane MouseDown3Pane " ] || { echo "$t: a keep without the undo's own kept $(keptKeys), not the two pane menus: the check sees nothing" >&2; exit 1; }; fi
    ws wd kill-server; rm -f "$wd"
  done
  # Unmarked tab and session menus of a generation whose text this one does not know (those between 25 Dec's two bar changes) are no one's
  # by their @rename_to; its negative, a keep without that rule, keeps them.
  renamed='MouseDown3Status M-MouseDown3Status MouseDown3StatusLeft M-MouseDown3StatusLeft'
  keptRenamed() { local k; for k in $renamed; do case " $(keptKeys) " in *" $k "*) echo "$k" ;; esac; done; }
  withScript "$LIVE_ON" mouse-keep.sh '/[*]@rename_to[*]) continue/d' "$TMPDIR/on-keeps-renamed.conf"
  for w in "$LIVE_ON|" "$TMPDIR/on-keeps-renamed.conf|no rule"; do
    upServer wd; ws wd source-file "$LIVE_ALT_UNMARKED"; ws wd source-file "${w%|*}"
    if [ -z "${w#*|}" ]; then [ -z "$(keptRenamed)" ] || { echo "$t: unmarked tab or session menus of another generation were kept: $(keptRenamed | tr '\n' ' ')" >&2; exit 1; }
    else [ "$(keptRenamed | wc -l)" = 4 ] || { echo "$t: a keep without the @rename_to rule kept $(keptRenamed | tr '\n' ' '): the check sees nothing" >&2; exit 1; }; fi
    ws wd kill-server; rm -f "$wd"
  done
  # A key that Daneel's lines only unbind and the person bound again since stays theirs (the give-back's "still unbound"); its negative, a
  # give-back without that gate, takes it.
  # shellcheck disable=SC2016
  withScript "$LIVE_OFF" mouse-back.sh 's/"$t" list-keys -T root "$k" >\/dev\/null 2>&1 ||/false ||/' "$TMPDIR/off-no-gate.conf"
  for w in "$LIVE_OFF|" "$TMPDIR/off-no-gate.conf|no gate"; do
    upServer wd; ws wd bind -n MouseDrag1Status display-message before; ws wd source-file "$LIVE_ON"
    # (the own undo: the recorded one would run the script as built)
    ws wd bind -n MouseDrag1Status display-message since; ws wd set -g @daneel_undo "$gone"; ws wd source-file "${w%|*}"
    got=$(ws wd list-keys -T root MouseDrag1Status | tr -s ' ')
    if [ -z "${w#*|}" ]; then [ "$got" = 'bind-key -T root MouseDrag1Status display-message since' ] || { echo "$t: the off took a binding made since on a key Daneel only unbinds: $got" >&2; exit 1; }
    else [ "$got" = 'bind-key -T root MouseDrag1Status display-message before' ] || { echo "$t: a give-back without the gate left $got: the check sees nothing" >&2; exit 1; }; fi
    ws wd kill-server; rm -f "$wd"
  done
  # A binding too long for one argument (17000 bytes; 16300 pass, 16340 fail, docs/tmux-versions.md 91) is not kept, and the load says so
  # with its key; the others are kept. Its negative: one of 1000 bytes is kept and nothing is said.
  for n in 17000 1000; do
    upServer wd
    printf 'bind -n MouseDown3Status display-message "%s"\n' "$(head -c "$n" /dev/zero | tr '\0' x)" >"$TMPDIR/long.conf"
    ws wd source-file "$TMPDIR/long.conf"; ws wd bind -n WheelUpStatus display-message mine
    said=$(ws wd source-file "$LIVE_ON" 2>&1)
    if [ "$n" = 17000 ]; then
      case $said in *"daneel: a binding of yours was not kept"*"(MouseDown3Status)"*) ;; *) echo "$t: a binding too long to keep was not said: $said" >&2; exit 1 ;; esac
      [ "$(keptKeys)" = "WheelUpStatus " ] || { echo "$t: with one binding too long the keep kept $(keptKeys)" >&2; exit 1; }
      [ -z "$(ws wd show -gqv @daneel_was_failed)" ] || { echo "$t: @daneel_was_failed stayed" >&2; exit 1; }
    else
      [ -z "$said" ] && [ "$(keptKeys)" = "MouseDown3Status WheelUpStatus " ] || { echo "$t: a binding of 1000 bytes: said '$said', kept $(keptKeys)" >&2; exit 1; }
    fi
    ws wd kill-server; rm -f "$wd"
  done
  # and so does an upgrade with their Escape, bound over the selection's while a tab was chosen
  for k in $theirKeys; do ws wa unbind -T "${k%:*}" "${k#*:}"; done
  ws wa source-file "$LIVE_ON"; ws wa set-environment -gh DANEEL_SEL ' c@1 '; ws wa run-shell -C '#{@daneel_esc_on}'
  theirEscape() { ws wa list-keys -T root | grep -qE -- '-T root +Escape +display-message mine$'; }
  ws wa bind -n Escape display-message mine; ws wa source-file "$LIVE_NEXT"
  theirEscape || { echo "$t: an upgrade took an Escape that a person bound over the selection's" >&2; exit 1; }
  # a `daneel select` from before the mark DANEEL_ESC=0 declined to bind over it without a word: the load does not either
  ws wa set-environment -gh DANEEL_SEL ' c@1 '; ws wa source-file "$LIVE_NEXT"
  theirEscape || { echo "$t: a load bound Escape over a person's, declined without a mark" >&2; exit 1; }
  ws wa kill-server; ws wb kill-server; ws wo kill-server; rm -f "$wa" "$wb" "$wo"
  # The candidate's client against a server of the supported tmux (a host after an upgrade until its server restarts): Daneel on and
  # off load through it, and the server's own pane keys come back. Not in the gate, whose tmux is both.
  if [ "$("$t" -V)" != "tmux $SUPPORTED_VERSION" ]; then
    old=$SUPPORTED_TMUX; cs=$TMPDIR/cs
    "$old" -S "$cs" -f /dev/null new-session -d -s main /bin/sh; "$old" -S "$cs" list-keys -T root | grep -F Pane | grep -v MouseDown3Pane >"$TMPDIR/cs-own"
    if ! "$t" -S "$cs" source-file "$BAR_ON" || ! "$t" -S "$cs" source-file "$BAR_OFF"; then echo "$t: on and off through this client to a $SUPPORTED_VERSION server failed" >&2; exit 1; fi
    [ "$("$t" -S "$cs" display -p '#{version}')" = "$SUPPORTED_VERSION" ] || { echo "$t: the server is not $SUPPORTED_VERSION" >&2; exit 1; }
    "$old" -S "$cs" list-keys -T root | grep -F Pane | grep -v MouseDown3Pane >"$TMPDIR/cs-back"
    cmp -s "$TMPDIR/cs-own" "$TMPDIR/cs-back" || { echo "$t: the undo through this client did not put the $SUPPORTED_VERSION server's pane keys back" >&2; diff "$TMPDIR/cs-own" "$TMPDIR/cs-back" >&2; exit 1; }
    "$old" -S "$cs" kill-server; rm -f "$cs"
  fi
  # bar.rows_max: the lines of tabs at most, the last one scrolling. The layout is a client's, so a client: attached in a pane of a
  # second server, 45 columns, twelve tabs. Then the service's push of 2 and its `if -F` (bar.rs, the same text) lay it out again.
  i=$TMPDIR/i o=$TMPDIR/o; ti() { "$t" -S "$i" "$@"; }
  ti -f /dev/null new-session -d -s main -x 45 -y 10 /bin/sh
  ti set -g default-shell /bin/sh
  ti source-file "$BAR_ON"
  # no saver: the stub's does not exist, and its failure is said on line 0 for 5 s (bar.nix `guarded`), over the tabs read below
  ti set -g @daneel_save ''
  ti rename-window -t main:0 one
  # two to five are views of host-b (own.rs VIEW_PANE goes by the start command, `daneel view HOST SERVER PANE`), the others shells
  for w in two three four five; do ti new-window -d -t main -n "$w" "/bin/sh -c 'exec /bin/sh' daneel view host-b 1 1"; done
  for w in six seven eight nine ten eleven twelve; do ti new-window -d -t main -n "$w" /bin/sh; done
  printf 'set -g status off\nset -g default-shell /bin/sh\n' >"$TMPDIR/o.conf"
  "$t" -S "$o" -f "$TMPDIR/o.conf" new-session -d -s lab -x 45 -y 10 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
  # what is on the screen of the inner tmux's client
  screen() { "$t" -S "$o" capture-pane -p -t lab; }
  on_screen() { screen | grep -qE -- "$1"; }
  # how many title rows it shows
  titles() { screen | grep -o '≡' | wc -l; }
  # The bar's lines drawn again, and on the screen (not the panes: their title rows come by a hook, await titles). No sleep: tmux answers the next command only after it has drawn (measured on 3.8, quiet and
  # with 16 busy loops beside it: the client's bytes were out 600 times of 600, and the outer tmux showed them 1200 of 1200).
  redraw() { ti refresh-client -S -t "$c"; ti display -p '' >/dev/null; }
  client() { ti display -p -c "$c" "#{client_$1}"; }
  clients() { ti list-clients | wc -l; }
  lines() { ti show -qv -t main @daneel_glines; }
  laid() { await "$1 lines of the grid" 10 eq "$1" lines; }
  layout() { ti run-shell "#{@daneel_rows}"; }
  # the columns of every pill's left end, a line of the screen each
  ends() { screen | LC_ALL=C.UTF-8 awk -v l="$(printf '\356\202\266')" '/daneel / { next } { o = ""; for (i = 1; i <= length($0); i++) if (substr($0, i, 1) == l) o = o (i - 1) " "; if (o != "") print o }'; } # not the hosts line, whose chip has the same end
  # 45 columns: one column, twelve lines, four shown
  laid 12
  c=$(ti list-clients -F '#{client_name}')
  redraw; await "a pill at column 1 on each of four lines" 5 eq "$(printf '1 \n1 \n1 \n1 ')" ends
  await "the mark of the lines below" 5 on_screen '▼8'
  # board 27's Hide from bar (D4e): views of a machine this client hides are not drawn for it and take no room in its layout
  # (own::hide's ␞PID HOST␞ records); shown again, the layout is what it was
  cpid=$(ti list-clients -F '#{client_pid}.#{client_created}')
  for w in 1 2 3 4; do ti set -w -t main:$w @daneel_host host-b; done
  ti set-environment -gh DANEEL_HIDDEN "␞$cpid host-b␞"; layout
  eq 8 lines || { echo "$t: hidden views still take room: $(lines) lines" >&2; exit 1; }
  # a view's window that holds a pane of this machine too (a shell joined into it): drawn all the same, the agent of here and its ask with it
  here=$(ti split-window -d -P -F '#{pane_id}' -t main:4 /bin/sh); layout
  eq 9 lines || { echo "$t: a hidden machine's tab that holds a pane of here has no line: $(lines) lines" >&2; exit 1; }
  # drawn: it has a line of the layout (a hidden one has none); in host-b's block, after this machine's tabs, so past the four lines shown
  [ -n "$(ti show -wqv -t main:4 @daneel_gline)" ] || { echo "$t: the tab with a pane of here has no line of the layout" >&2; exit 1; }
  ti kill-pane -t "$here"; layout
  eq 8 lines || { echo "$t: the view hidden again took room: $(lines) lines" >&2; exit 1; }
  # the current tab is drawn all the same
  ti select-window -t main:2; layout
  eq 9 lines || { echo "$t: the current tab, hidden, has no line: $(lines)" >&2; exit 1; }
  redraw; await "the current tab, hidden" 5 on_screen three
  if on_screen 'four|five'; then echo "$t: hidden views are drawn:" >&2; screen >&2; exit 1; fi
  ti select-window -t main:0
  ti set -w -t main:2 @daneel_host host-b
  # a second client of the session, which hides nothing: one layout serves both, so the views keep their room; hidden by both, not
  "$t" -S "$o" new-window -d -t lab "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
  await "the second client" 5 eq 2 clients
  layout; eq 12 lines || { echo "$t: a view one client hides took the room another draws it in: $(lines) lines" >&2; exit 1; }
  # the records built here: tmux writes ␞ in a -F of its own as _ in this sandbox's locale
  rec=␞; for k in $(ti list-clients -F '#{client_pid}.#{client_created}'); do rec="$rec$k host-b␞"; done
  ti set-environment -gh DANEEL_HIDDEN "$rec"; layout
  eq 8 lines || { echo "$t: views every client hides still take room: $(lines) lines" >&2; exit 1; }
  "$t" -S "$o" kill-window -t lab:1
  await "the second client's end" 5 eq 1 clients
  ti set-environment -gh DANEEL_HIDDEN "␞1 host-b␞"; layout
  eq 12 lines || { echo "$t: another client's record hid views from this one: $(lines) lines" >&2; exit 1; }
  ti set-environment -gu DANEEL_HIDDEN; for w in 1 2 3 4; do ti set -wu -t main:$w @daneel_host; done
  # bar.rows_max 2: two lines of tabs and the machines', the rest behind the mark. The service's `if -F` (bar.rs, the same text) lays it out
  ti set-environment -gh DANEEL_ROWS_MAX 2
  ti if-shell -F "#{&&:#{@daneel_rows},#{!=:#{@daneel_rows_at},#{DANEEL_ROWS_MAX}/#{DANEEL_CELL_MIN}/#{DANEEL_BAR_GROUPS}}}" 'run-shell -b "#{@daneel_rows}"'
  shownLines() { ti show -qv -t main @daneel_gshown; }
  await "two lines shown" 10 eq 2 shownLines
  eq 3 ti display -p -t main '#{status}' || { echo "$t: rows_max 2 has a status of $was" >&2; exit 1; }
  redraw; await "ten lines behind the mark" 5 on_screen '▼10'
  # the wheel's own commands (bar.nix scrolled), as its binding has them: a line down, then up; never past an end
  notch() { # KEY
    ti list-keys -T root | grep -E " $1 " | sed -E "s/^bind-key +-T root +$1 +//" >"$TMPDIR/notch.conf"
    ti source-file -t main "$TMPDIR/notch.conf"
  }
  notch WheelDownStatus; eq 1 ti show -qv -t main @daneel_bar_top || { echo "$t: a notch down: top $was" >&2; exit 1; }
  redraw; await "one line down" 5 on_screen '▲1'
  if on_screen ' one '; then echo "$t: the first line is still shown:" >&2; screen >&2; exit 1; fi
  # at 80 columns, with much on the hosts line, the marks of the hidden lines are not what is cut (bar.nix @daneel_gtight)
  "$t" -S "$o" resize-window -t lab -x 80; await "80 columns" 5 eq 80 client width
  ti set-environment -gh DANEEL_HOSTS "$(printf '%60s' '' | tr ' ' h)"; layout
  redraw; await "both marks on a full line of 80 columns" 5 on_screen '▲1 ▼'
  ti set-environment -gu DANEEL_HOSTS
  "$t" -S "$o" resize-window -t lab -x 45; await "45 columns again" 5 eq 45 client width; layout
  notch WheelUpStatus; notch WheelUpStatus; eq 0 ti show -qv -t main @daneel_bar_top || { echo "$t: up past the top: $was" >&2; exit 1; }
  ti set-environment -gu DANEEL_ROWS_MAX
  # two clients of one session, 45 and 120 columns: the layout is for the one used last (client_activity counts seconds)
  layout; laid 12
  "$t" -S "$o" new-window -d -t lab "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
  "$t" -S "$o" resize-window -t lab:1 -x 120
  await "the second client" 5 eq 2 clients
  typed() {
    sleep 1.1 # sleep: client_activity counts seconds, and this key must be in a later one than the other client's last
    "$t" -S "$o" send-keys -t "lab:$1" Space
    sleep 0.1 # sleep: the key's way through the outer tmux to the inner one, which says nothing when it has it
    layout
  }
  typed 1; eq 3 lines || { echo "$t: typed into the client of 120 columns, the layout is not its: $(lines) lines" >&2; exit 1; }
  typed 0; eq 12 lines || { echo "$t: typed into the client of 45 columns, the layout is not its: $(lines) lines" >&2; exit 1; }
  "$t" -S "$o" kill-window -t lab:1
  await "the second client's end" 5 eq 1 clients
  # 120 columns, the three forms, with groups: every pill's left end is 1 + side + k (cell + 1)
  "$t" -S "$o" resize-window -t lab -x 120
  await "120 columns" 5 eq 120 client width
  for w in 1 2 3 4 5; do ti set -w -t main:$w @daneel_group api; done
  for w in 6 7; do ti set -w -t main:$w @daneel_group 'web app'; done
  # form: side column, cell, lines. Side: "web app" is 7, the column 10; header: a line more a group
  for case in side:10:26:5 header:0:29:7 off:0:29:3; do
    IFS=: read -r form side cell count <<<"$case"
    ti set-environment -gh DANEEL_BAR_GROUPS "$form"; layout
    got="$(ti show -qv -t main @daneel_gside) $(ti show -qv -t main @daneel_gcell) $(lines)"
    [ "$got" = "$side $cell $count" ] || { echo "$t: the form $form: side, cell, lines $got, not $side $cell $count" >&2; exit 1; }
    redraw
    want=$(for k in 0 1 2 3; do printf '%s\n' $((1 + side + k * (cell + 1))); done | tr '\n' ' ')
    evenly() { ends | { bad=0; while read -r line; do for x in $line; do case " $want" in *" $x "*) ;; *) bad=1 ;; esac; done; done; [ $bad = 0 ]; } && [ "$(ends | wc -l)" -ge 3 ]; }
    await "pills in the form $form's columns ($want)" 5 evenly
    # what a drop on a blank of each line takes (drag.nix): a group by its first tab's id; the form off shows none, and says nothing
    zones=$(ti show -qv -t main @daneel_gdrop)
    case $form in off) [ -z "$zones" ] ;; *) printf '%s' "$zones" | grep -qE '^ 0=none .* [0-9]+=@[0-9]+ ' ;; esac || { echo "$t: the form $form's drop zones: [$zones]" >&2; exit 1; }
  done
  ti set-environment -gu DANEEL_BAR_GROUPS
  for w in 1 2 3 4 5 6 7; do ti set -wu -t main:$w @daneel_group; done
  # A chosen tab (select.nix) is a light pill, the current one with its own colour on its ends; how many, on the hosts line. Another
  # client's records draw nothing here. The record is written by hand: the clicks are tests/select.rs's.
  layout
  ti set-environment -gh DANEEL_SEL " $c$(ti display -p -t main:0 '#{window_id}') $c$(ti display -p -t main:2 '#{window_id}') /dev/other$(ti display -p -t main:1 '#{window_id}') "
  redraw; await "the count of the chosen tabs" 5 on_screen '2 selected'
  # "esc" only where the selection's own Escape is bound
  if on_screen '2 selected · esc'; then echo "$t: the bar says esc with no Escape of the selection's" >&2; exit 1; fi
  ti set-environment -gh DANEEL_ESC 1; redraw; await "esc beside the count" 5 on_screen '2 selected · esc'
  ti set-environment -gu DANEEL_ESC; redraw
  drawn() { ti display -p -c "$c" -t "main:$1" "#{E:window-status$2-format}"; }
  grep -qF '#[bg=#eef2f7]' <<<"$(drawn 2 '')" || { echo "$t: a chosen tab is not light: $(drawn 2 '')" >&2; exit 1; }
  if grep -qF '#[bg=#eef2f7]' <<<"$(drawn 1 '')"; then echo "$t: another client's choice is drawn: $(drawn 1 '')" >&2; exit 1; fi
  { grep -qF '#[bg=#eef2f7]' <<<"$(drawn 0 -current)" && grep -qF '#[fg=#82aaff]' <<<"$(drawn 0 -current)"; } || { echo "$t: the current tab, chosen, is not light with its own ends: $(drawn 0 -current)" >&2; exit 1; }
  "$t" -S "$o" capture-pane -p -e -t lab | grep -qF '48;2;238;242;247' || { echo "$t: no chosen pill is on the screen" >&2; exit 1; }
  ti set-environment -gu DANEEL_SEL; redraw
  if "$t" -S "$o" capture-pane -p -e -t lab | grep -qF '48;2;238;242;247'; then echo "$t: a light pill with nothing chosen" >&2; exit 1; fi
  "$t" -S "$o" resize-window -t lab -x 45
  await "45 columns again" 5 eq 45 client width; layout
  ti set-environment -gh DANEEL_ROWS_MAX 2; layout
  # board 22 "Cancel": Esc in a lifted drag says "cancelled" on line 0's right for 1 s; with nothing lifted, nothing
  # room for it on line 0: a wider client, laid out again (line 0's #() at the redraw)
  "$t" -S "$o" resize-window -t lab -x 140
  await "140 columns" 5 eq 140 client width; redraw
  ti set-environment -gh DND_S "$(ti display -p -t main:1 '#{window_id}')"; ti set-environment -gh DND_L 1; ti set-environment -gh DND_C "$c"
  ti switch-client -c "$c" -T daneel-drag; ti send-keys -K -c "$c" Escape
  shows() { on_screen cancelled; }
  # hand check of the pane titles (2026-12-14): 20 DND_ variables stayed after a drop. When a drag is over and its timers have
  # run, none is left: $1 says which end.
  # The generations N, SG and G stay: an earlier drag's timer must never match a later drag (audit), so they never start again.
  clean() { left=$(ti show-environment -gh | { grep -o '^DND_[A-Z]*' || true; } | { grep -vxE 'DND_(N|SG|G)' || true; } | tr '\n' ' '); [ -z "$left" ] || { echo "$t: after $1: $left" >&2; exit 1; }; }
  await "cancelled after esc" 2 shows
  sleep 1.3 # sleep: it is there for 1 s, and must not be after
  if shows; then echo "$t: cancelled stayed past 1 s" >&2; exit 1; fi
  clean "esc"
  ti switch-client -c "$c" -T daneel-drag; ti send-keys -K -c "$c" Escape
  sleep 0.3 # sleep: nothing is to come
  if shows; then echo "$t: cancelled with nothing lifted" >&2; exit 1; fi
  # The current tab with its ctx chip while another is held is as wide as at rest: the drag's halves took the resting tab's name, 11 columns
  # wider (the chip's room), so the current tab covered the start of the next one, and a pointer resting there made it the target (measured
  # on 3.8a in a real drag: DND_O=r1 where "2 web" was drawn, and the current tab drawn with ⇄)
  ti set-environment -gh DANEEL_CELL_MIN 35; layout
  ti select-window -t main:1; ti set -p -t main:1 @claude busy; ti set -p -t main:1 @claude_ctx 84
  plain() { ti display -p -c "$c" -t main:1 "$1" | sed 's/#\[[^]]*\]//g'; }
  rest=$(plain '#{T:window-status-current-format}')
  ti set-environment -gh DND_S "$(ti display -p -t main:2 '#{window_id}')"; ti set-environment -gh DND_L 1; ti set-environment -gh DND_C "$c"
  held=$(plain '#{T:@daneel_drag_current}'); held=${held# } # the drag draws the blank before each tab in the tab's own format
{ grep -q 'ctx  84%' <<<"$held" && [ "${#held}" = "${#rest}" ]; } || { echo "$t: the current tab while another is held: [$held], at rest: [$rest]" >&2; exit 1; }
  for v in S L C; do ti set-environment -gu "DND_$v"; done; ti set -pu -t main:1 @claude; ti set -pu -t main:1 @claude_ctx
  ti set-environment -gu DANEEL_CELL_MIN; layout
  # board 22 "Pre-arm tint": a lifted tab resting on the near half of another, full motion: J at half the dwell (175 ms), T at
  # 350 ms; reduced: no J, T still. Real mouse events (SGR) typed into the client's pane.
  ti set -g mouse on
  for mode in full reduced; do
    ti set-environment -gh DANEEL_MOTION "$mode"
    cap=$("$t" -S "$o" capture-pane -p -t lab)
    y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1)
    line=$(printf '%s\n' "$cap" | sed -n "${y}p")
    # columns, not bytes: the pills' ends and │ are several bytes each
    col() { echo $(( $(printf '%s' "${line%%"$1"*}" | LC_ALL=C.UTF-8 wc -m) + 1 )); }
    xt=$(col " two"); xf=$(col "3 four")
    m() { "$t" -S "$o" send-keys -t lab -l "$(printf '\033[<%s;%s;%s%s' "$1" "$2" "$y" "$3")"; }
    # 50 ms between events, as a hand does: sent back to back, a motion was once taken before the lift had been noted
    hand() { sleep 0.05; } # sleep: a hand's pace
    # the tab two, pressed and moved until it is lifted
    grab() { m 0 $((xt + 2)) M; hand; m 32 $((xt + 5)) M; hand; }
    # J and T by their ORDER, as the server sets them (the hook below, as the drop's): full sets J at half the dwell, then T at the dwell;
    # reduced T alone. A read between the two steps by the clock was judged only when it fell between 175 and 350 ms, and beside load
    # (17 to 38) none of ten did: red with no fault. The delays themselves are drag.nix's text, checked as text above (dwell/2, dwell).
    want="T=3"; [ "$mode" = full ] && want="J=3 T=3"
    ti set-hook -g 'after-set-environment[99]' 'set -gaF @dnd_order "^^#{hook_arguments}"'
    grab; m 32 $((xf + 20)) M; hand
    ti set -g @dnd_order ''
    m 32 $((xf + 1)) M
    await "the tab armed, $mode" 5 eq DND_T=3 ti show-environment -gh DND_T
    jt=$(ti show -gv @dnd_order | sed 's/\^\^/\n/g' | { grep -E '^-[A-Za-z]+ DND_[JT] [^ ]+$' || :; } | sed -E 's/^-[A-Za-z]+ DND_([JT]) ([^ ]+)$/\1=\2/' | paste -sd ' ')
    ti set-hook -gu 'after-set-environment[99]'
    # cancel before the release, so that no drop menu opens over the client
    ti send-keys -K -c "$c" Escape; m 0 $((xf + 1)) m
    sleep 1.3; clean "esc and a release, $mode" # sleep: past the 1 s of "cancelled"
    [ "$jt" = "$want" ] || { echo "$t: $mode: on a tab the drag set [$jt], not [$want]; y=$y two@$xt four@$xf" >&2; printf '%s\n' "$cap" >&2; exit 1; }
  done
  # board 22 "Drop flash" and D3d "Drop settle", in the gate by their ORDER: what the drag code sets, recorded by the server as it sets it,
  # whatever the machine's load. A hook after each set-environment appends what it did to an option (measured on 3.8a: it runs for each
  # command of a run-shell -C and each timer of run-shell -d, in order). Sampling 17 ms frames turned four gates red with no fault
  # (2026-12-23): the timing is a measurement of its own (BAR_CHECK_TIMING=1, nix build .#measure.tmux-bar-timing), never in the gate.
  # at index 99, as the bar's own hooks are indexed: a bar hook of this name is never overwritten. A record per command, after ^^
  # (in no command of the bar): a ␞ in this -F is written as _ in the sandbox's locale, as the records above
  ti set-hook -g 'after-set-environment[99]' 'set -gaF @dnd_order "^^#{hook_arguments}"'
  # SE, E and F only, a token each: X=v set, E+ (its value is a format, #{DND_S} or #{DND_FS}, as written: hook_arguments is the command
  # as written, measured on 3.8a), X- unset. DND_FS and DND_FC are other names, not F.
  dndOrder() {
    printf '%s' "$1" | sed 's/\^\^/\n/g' | { grep -E '^-[A-Za-z]+ DND_(SE|E|F)( |$)' || true; } |
      sed -E 's/^-[A-Za-z]*u[A-Za-z]* DND_([A-Z]+)$/\1-/; s/^-[A-Za-z]+ DND_E .*/E+/; s/^-[A-Za-z]+ DND_([A-Z]+) ([^ ]+)$/\1=\2/' | paste -sd ' '
  }
  # What each mode sets, in order (measured on 3.8a, 2026-12-23). The board's part: full's settle frames 1 2 3 before E, then F 1 2 3 and
  # E and F gone; reduced's E, then gone, F never set; off's no E at all. The rest are today's command lists' no-op unsets (the press's SE-,
  # the finish's SE-, the flash's F-, the SE- after it): a red from one of those alone may be harmless, a red from the board's part is not.
  # Across timers the order stands on their deadlines, which grow along each list (settle 16 32 48, flash hold +17 +34 +51), and on tmux
  # firing expired timers in deadline order (libevent's min-heap: read, not measured).
  dropWant() {
    case $1 in
      full) echo "SE- SE=1 SE=2 SE=3 SE- E+ F- SE- F=1 F=2 F=3 E- F-" ;;
      reduced) echo "SE- E+ F- SE- E-" ;;
      off) echo "SE- SE-" ;;
    esac
  }
  # the filter's negatives: FS is no F, a value kept, a format E is E+, a record with no flags no token, the order kept as it came
  probe='^^-gu DND_SE^^-Fgh DND_FS "#{window_id}"^^-gh DND_F 2^^-Fgh DND_E "#{DND_S}"^^-gu DND_FC^^DND_E x^^-gu DND_F'
  [ "$(dndOrder "$probe")" = "SE- F=2 E+ F-" ] || { echo "$t: the drop order's filter: [$(dndOrder "$probe")]" >&2; exit 1; }
  # the recorder on this server: two sets in a row, in their order (else every want below would be compared with nothing)
  ti set -g @dnd_order ''; ti set-environment -gh DND_SE 1; ti run-shell -C 'set-environment -gu DND_SE'
  [ "$(dndOrder "$(ti show -gv @dnd_order)")" = "SE=1 SE-" ] || { echo "$t: the hook does not record set-environment: [$(ti show -gv @dnd_order)]" >&2; exit 1; }
  # await what the function $2 says is there, polling with a deadline of 20 s that ends a hang and judges nothing
  pressed() { [ -n "$(ti show-environment -gh DND_S 2>/dev/null)" ]; }
  ended() { [ -z "$(dndLeft)" ]; }
  tailed() { [ "$(ti show -gv @dnd_tail 2>/dev/null)" = 1 ]; }
  awaitThat() {
    local n=0
    until "$2"; do
      n=$((n + 1)); [ "$n" -le 400 ] || { echo "$t: drop order, $1: not in 20 s" >&2; exit 1; }
      sleep 0.05 # sleep: polling for a state, a deadline (20 s), never a measure
    done
  }
  dndLeft() { ti show-environment -gh | { grep -o '^DND_[A-Z]*' || true; } | { grep -vxE 'DND_(N|SG|G)' || true; } | tr '\n' ' '; }
  # one drop in $1: red when what it set is not $2 (its want unless given), compared once after the drop and every timer of it are over
  dropOrder() {
    local want got
    want=${2:-$(dropWant "$1")}
    ti move-window -b -s main:two -t main:three 2>/dev/null || true; ti move-window -r -t main:
    ti set-environment -gh DANEEL_MOTION "$1"; redraw
    cap=$("$t" -S "$o" capture-pane -p -t lab)
    y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "${y}p")
    xt=$(col " two"); xf=$(col "3 four")
    ti set -g @dnd_order ''; ti set -gu @dnd_tail
    grab
    awaitThat "$1, the press" pressed
    m 32 $((xf + 5)) M; hand; m 0 $((xf + 5)) m
    awaitThat "$1, the drop's end" ended
    # a tail timer: its deadline falls after every timer the drop set (all set by now, the latest hold + 51 ms after the 48 ms settle), and
    # tmux fires expired timers in deadline order, so once it has run nothing of the drop can still set a state; no clock judges here
    # measured on 3.8a: a timer set from a command client fires after that client is gone (drag.nix's "end with it" is an attached
    # client's detach); it runs on its own queue, so a stray timer of the drop expiring in the same loop turn could be taken after it
    ti run-shell -C "run-shell -b -C -d 0.4 'set -g @dnd_tail 1'"
    awaitThat "$1, the tail" tailed
    got=$(dndOrder "$(ti show -gv @dnd_order)")
    [ "$got" = "$want" ] || { echo "$t: drop order, $1: [$got], not [$want]; y=$y two@$xt four@$xf" >&2; printf '%s\n' "$line" >&2; exit 1; }
    clean "a drop, $1"
  }
  for mode in full reduced off; do dropOrder "$mode"; done
  # the negative of the comparison, in the gate: a want with F 2 before F 1 is red, and for that reason only
  if (dropOrder full "SE- SE=1 SE=2 SE=3 SE- E+ F- SE- F=2 F=1 F=3 E- F-") 2>"$TMPDIR/order-neg"; then echo "$t: a misplaced state passed the drop order" >&2; exit 1; fi
  grep -qF 'drop order, full: [SE- SE=1 SE=2 SE=3 SE- E+ F- SE- F=1 F=2 F=3 E- F-], not' "$TMPDIR/order-neg" || { echo "$t: the drop order's negative failed for another reason:" >&2; cat "$TMPDIR/order-neg" >&2; exit 1; }
  awaitThat "the negative's end" ended
  ti set-hook -gu 'after-set-environment[99]'; ti set -gu @dnd_order; ti set -gu @dnd_tail
  # The board's timing, held as written, not by a clock: each delay with the command it schedules (the snap has its own 16 and 32 ms frames,
  # so a delay alone proves nothing). after-run-shell is no hook on 3.8a (measured), so the delays tmux is given cannot be recorded live.
  # Every condition is the same placeholder here, X: the delays and the commands are what is held.
  sed -E "s/if -F '[^']*'/if -F 'X'/g" "$BAR_ON" >"$TMPDIR/timers"
  q='\"if -F '"'X'"' { '
  hold='#{?#{!=:#{DANEEL_DROP_FLASH},},#{DANEEL_DROP_FLASH},200}'
  for d in "#{e|/|f|3:16,1000} ${q}set-environment -gh DND_SE 2 ; refresh-client" "#{e|/|f|3:32,1000} ${q}set-environment -gh DND_SE 3 ; refresh-client" \
    "#{e|/|f|3:48,1000} ${q}run-shell -C " "#{e|/|f|3:$hold,1000} ${q}set-environment -gh DND_F 1 ; refresh-client" \
    "#{e|/|f|3:#{e|+|:$hold,17},1000} ${q}set-environment -gh DND_F 2 ; refresh-client" "#{e|/|f|3:#{e|+|:$hold,34},1000} ${q}set-environment -gh DND_F 3 ; refresh-client" \
    "#{e|/|f|3:#{e|+|:$hold,51},1000} ${q}set-environment -gu DND_E ; set-environment -gu DND_F ; refresh-client" \
    "#{e|/|f|3:$hold,1000} ${q}set-environment -gu DND_E ; refresh-client"; do
    grep -qF -- "$d" "$TMPDIR/timers" || { echo "$t: the drop's timer is not in the bar: $d" >&2; exit 1; }
  done
  # its negatives, a delay and a command the bar has, never together: the settle's frame 2 at 32 ms, the flash's F 3 at the hold + 17
  for d in "#{e|/|f|3:32,1000} ${q}set-environment -gh DND_SE 2 ; refresh-client" "#{e|/|f|3:#{e|+|:$hold,17},1000} ${q}set-environment -gh DND_F 3 ; refresh-client"; do
    if grep -qF -- "$d" "$TMPDIR/timers"; then echo "$t: the timer check finds a timer the bar does not have: $d" >&2; exit 1; fi
  done
  # and the snap's own frame is found, so the settle's are told from it by their command alone
  grep -qF -- "#{e|/|f|3:16,1000} ${q}set-environment -gh DND_SE 2 ; set-environment -gh DND_X" "$TMPDIR/timers" || { echo "$t: the snap's frame is not where the timer check looks" >&2; exit 1; }
  if [ "${BAR_CHECK_TIMING:-}" = 1 ]; then
    # board 22 "Drop flash": a quick drop; full holds, then F 1 2 3 and gone; reduced holds only; off never sets E. Before it, in
    # full only, "Drop settle" (D3d): three frames (SE 1 2 3) and then the move, whose flash comes with it.
    # The frames are polled, and a run of them can fall unseen between two reads: a gate at load missed all three of the flash's
    # (f224a0b's, 2026-12-23). One seen frame of a run is enough (the collapses below), so a run is missed only when no read fell
    # inside it: the settle's from the release to the fourth frame, 48 ms; the flash's from the hold to E's end, 51 ms (drag.nix:
    # each step its own timer from one moment, 16 ms apart for the settle, 17 for the flash). Each read is clocked before and after,
    # so the time two reads leave unseen is bounded: from before the earlier to after the later. A run that is missing is "blind"
    # only where that bound covers its whole length; then the drop is made again, and five blind drops in a row fail.
    flashWant() { case $1 in full) echo " :/S E:/ E:F/ :/" ;; reduced) echo " E:/ :/" ;; *) echo " :/" ;; esac; }
    # mode got settle-span flash-span (µs; empty when not measured): ok, bad or blind; the blind ones listed, every other run bad
    flashVerdict() {
      [ "$2" = "$(flashWant "$1")" ] && { echo ok; return; }
      local s=${3:-0} f=${4:-0}
      case "$1|$2" in
        "full| E:/ E:F/ :/") [ "$s" -ge 48000 ] && echo blind || echo bad ;;
        "full| :/S E:/ :/") [ "$f" -ge 51000 ] && echo blind || echo bad ;;
        "full| E:/ :/") { [ "$s" -ge 48000 ] && [ "$f" -ge 51000 ]; } && echo blind || echo bad ;;
        *) echo bad ;;
      esac
    }
    # its negatives: each verdict, each threshold from both sides, the reordered runs, the other modes with long spans
    for vc in "full| :/S E:/ E:F/ :/|||ok" "full| E:/ E:F/ :/|48000||blind" "full| E:/ E:F/ :/|47999||bad" \
        "full| :/S E:/ :/||51000|blind" "full| :/S E:/ :/||50999|bad" "full| :/S E:/ :/|90000||bad" \
        "full| E:/ :/|48000|51000|blind" "full| E:/ :/|48000|50999|bad" "full| E:/ :/|47999|51000|bad" \
        "full| :/S E:F/ E:/ :/|90000|90000|bad" "full| E:/ :/S :/|90000|90000|bad" "full| :/S E:/ E:F/|90000|90000|bad" \
        "reduced| E:/ :/|||ok" "reduced| :/|90000|90000|bad" "reduced| E:/ E:F/ :/|90000|90000|bad" \
        "off| :/|||ok" "off| E:/ :/|90000|90000|bad" "nope| :/S E:/ E:F/ :/|90000|90000|bad"; do
      IFS='|' read -r vm vg vs vf vwant <<<"$vc"
      [ "$(flashVerdict "$vm" "$vg" "$vs" "$vf")" = "$vwant" ] || { echo "$t: flashVerdict $vm [$vg] $vs $vf is not $vwant" >&2; exit 1; }
    done
    # The first read can come before the release is taken (send-keys returns first): the state before the drop, nothing set, then the
    # drop's own runs. Dropped when more follows; off's want is that state alone. Seen in a gate on aa4acbe, all five tries paused:
    # " :/ E:/ :/", the settle unseen for 127 ms, judged bad instead of blind.
    firstRead() { sed -E 's#^ :/( :/S| E:)#\1#'; }
    # its negatives: dropped before the settle or E, kept alone, kept before another empty read
    for vc in " :/ E:/ :/| E:/ :/" " :/ :/S E:/ E:F/ :/| :/S E:/ E:F/ :/" " :/| :/" " :/ :/| :/ :/"; do
      IFS='|' read -r vin vout <<<"$vc"
      [ "$(printf '%s' "$vin" | firstRead)" = "$vout" ] || { echo "$t: the read before the release is not dropped right: [$vin]" >&2; exit 1; }
    done
    # one drop in $1, its read paused 300 ms after E is first seen when $2 is 1 (past the hold, 200 ms, and the whole flash: it must be
    # judged blind); sets got, sspan, fspan
    flashDrop() {
      local b a pb=0 pv=
      # the order of before: the last drop put two after four
      ti move-window -b -s main:two -t main:three 2>/dev/null || true; ti move-window -r -t main:
      ti set-environment -gh DANEEL_MOTION "$1"; redraw
      cap=$("$t" -S "$o" capture-pane -p -t lab)
      y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "${y}p")
      xt=$(col " two"); xf=$(col "3 four")
      grab; m 32 $((xf + 5)) M; hand
      # the clock as digits only, read in place (a $( ) would fork): under pl_PL and es_ES bash writes 1797988050,461075 (measured, bash 5.3.15)
      local rel=${EPOCHREALTIME//[!0-9]/}; m 0 $((xf + 5)) m
      seen=; last=; sspan=; fspan=; paused=
      for _ in $(seq 140); do
        # both in one command: two reads could fall either side of a step
        b=${EPOCHREALTIME//[!0-9]/}; v=$(ti display -p '#{DND_E}:#{DND_F}/#{DND_SE}'); a=${EPOCHREALTIME//[!0-9]/}
        # E first seen: the settle's span, from before the release
        case $v in :*) ;; *) [ -n "$sspan" ] || sspan=$((a - rel)) ;; esac
        # E with no F, then no E: the flash's span, from before that read to after this one
        case $pv in :*|'') ;; *) case ${pv#*:} in /*) case $v in :*) fspan=$((a - pb)) ;; esac ;; esac ;; esac
        [ "$v" = "$last" ] || { seen="$seen ${v#*@}"; last=$v; }
        pb=$b; pv=$v
        case $v in :*) ;; *) [ "$2" != 1 ] || [ -n "$paused" ] || { paused=1; sleep 0.3; } ;; esac # sleep: the forced blind read
        sleep 0.004 # sleep: the sampling step, frames are 16 ms
      done
      # what was seen, the window ids left out: E set, then each step, then nothing
      got=$(printf '%s' "$seen" | sed -E 's/ [0-9]+:/ E:/g')
      # the settle's frames (SE 1 2 3), each seen or missed: at least one must be (without the settle there is none: its negative)
      got=$(printf '%s' "$got" | sed -E 's#( :/[123])+# :/S#')
      # the flash's frames: those seen come in order, at least one (none without the flash: reduced's want)
      f=$(printf '%s' "$got" | grep -oE 'E:[123]/' | tr -dc 123 || true)
      [ "$f" = "$(printf '%s' "$f" | fold -w1 | sort -u | tr -d '\n')" ] || { echo "$t: drop flash, $1: its frames out of order: $got" >&2; exit 1; }
      got=$(printf '%s' "$got" | sed -E 's#( E:[123]/)+# E:F/#')
      # the finish clears SE before its moves, whose run-shell -C lets another client's command in before the flash sets E (drag.nix,
      # "Not at once"): a sample can land between (seen once, 2026-12-14)
      got=$(printf '%s' "$got" | firstRead)
      got=$(printf '%s' "$got" | sed 's#^ :/S :/ E:# :/S E:#')
      clean "a drop, $1"
    }
    # $1 the mode, $2 how many of its tries are paused: ok within five tries, else exit 1
    flashMode() {
      local try verdict blind=
      for try in 1 2 3 4 5; do
        flashDrop "$1" "$([ "$try" -le "$2" ] && echo 1 || echo 0)"
        verdict=$(flashVerdict "$1" "$got" "$sspan" "$fspan")
        [ "$verdict" != bad ] || { echo "$t: drop flash, $1: $got, not $(flashWant "$1") (settle ${sspan:-?} µs, flash ${fspan:-?} µs unseen at most); y=$y two@$xt four@$xf order: $(ti list-windows -t main -F '#W' | tr '\n' ' ') drag: $(ti display -p 'S=#{DND_S} L=#{DND_L} P=#{DND_P} I=#{DND_I}')" >&2; printf '%s\n' "$line" >&2; exit 1; }
        [ "$verdict" != ok ] || [ "$try" -gt "$2" ] || { echo "$t: drop flash, $1: try $try was paused past the flash and still saw it: $got" >&2; exit 1; }
        [ "$verdict" = blind ] || { echo "$t: drop flash, $1: ok on try $try (settle ${sspan:-?} µs, flash ${fspan:-?} µs unseen at most)"; return 0; }
        blind="$blind [$got, ${sspan:-?}/${fspan:-?} µs]"
        [ "$try" = 5 ] || echo "$t: drop flash, $1: try $try blind:$blind, again" >&2
      done
      echo "$t: drop flash, $1: blind five times:$blind" >&2; exit 1
    }
    # full: its first try paused, so that the blind path, its clean and the drop made again run every time (it must be blind, then ok)
    flashMode full 1
    flashMode reduced 0
    flashMode off 0
    # the negative of "five blind fail": every try paused
    if (flashMode full 5) 2>"$TMPDIR/blind5"; then echo "$t: five blind drops passed" >&2; exit 1; fi
    grep -qF 'blind five times' "$TMPDIR/blind5" || { echo "$t: five blind drops failed for another reason:" >&2; cat "$TMPDIR/blind5" >&2; exit 1; }
  fi
  # board 22 "Drop settle" drawn (D3d): the frames held by hand (no timer), two lifted and bound for before one. The old slot
  # closes and a new one opens at the caret: each frame is another line, none has the caret, and with SK gone it is the drag
  ti set-environment -gh DANEEL_MOTION full
  cap=$("$t" -S "$o" capture-pane -p -t lab); y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1)
  sw=$(ti display -p -t main:two '#{window_id}'); si=$(ti display -p -t main:two '#{window_index}'); oi=$(ti display -p -t main:one '#{window_index}')
  for kv in "S=$sw" "I=$si" "P=$oi" "W=9" "L=1" "C=$c" "B=$(ti display -p -t main '#{session_id}')"; do ti set-environment -gh "DND_${kv%%=*}" "${kv#*=}"; done
  frameline() { ti set-environment -gh DND_SK m; ti set-environment -gh DND_SE "$1"; redraw
    "$t" -S "$o" capture-pane -p -t lab | sed -n "${y}p"; }
  f1=$(frameline 1); f2=$(frameline 2); f3=$(frameline 3)
  ti set-environment -gu DND_SK; ti set-environment -gu DND_SE; redraw
  f0=$("$t" -S "$o" capture-pane -p -t lab | sed -n "${y}p")
  for f in "$f1" "$f2" "$f3"; do case $f in *┃*) echo "$t: a settle frame has the caret: $f" >&2; exit 1 ;; esac; done
  case $f0 in *┃*) ;; *) echo "$t: no caret in the drag: $f0" >&2; exit 1 ;; esac
  [ "$f1" != "$f2" ] && [ "$f2" != "$f3" ] && [ "$f1" != "$f3" ] || { printf '%s: the settle does not move:\n%s\n%s\n%s\n' "$t" "$f1" "$f2" "$f3" >&2; exit 1; }
  for v in S I P W L B; do ti set-environment -gu "DND_$v"; done; redraw
  # board 22 "Cancel" in full (D3d): the ghost goes back to where the tab was taken (X → D) in three frames, then the drag ends;
  # reduced: at once. "cancelled" in both.
  for mode in full reduced; do
    ti set-environment -gh DANEEL_MOTION "$mode"; redraw
    cap=$("$t" -S "$o" capture-pane -p -t lab)
    y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "${y}p")
    xt=$(col " two")
    grab; m 32 $((xt + 40)) M; hand
    d=$(ti display -p '#{DND_D}'); x0=$(ti display -p '#{DND_X}')
    # the end of a snap is its fourth frame running @daneel_drag_finish, which clears the drag: X as it was then is recorded by a
    # copy of the option with one command before it (3.7b keeps a { } block without its braces; run-shell -C does not expand it again)
    fin=$(ti show -gv @daneel_drag_finish)
    printf 'set -g @daneel_drag_finish { set-environment -gF DANEEL_TEST_X "#{DND_X}" ; %s }\n' "$fin" >"$TMPDIR/fin.conf"
    ti source-file "$TMPDIR/fin.conf"; ti set-environment -gu DANEEL_TEST_X 2>/dev/null || true
    ti send-keys -K -c "$c" Escape
    seen=; last=
    for _ in $(seq 60); do
      v=$(ti display -p '#{DND_SE}/#{DND_X}/#{DND_L}')
      [ "$v" = "$last" ] || { seen="$seen $v"; last=$v; }
      sleep 0.004 # sleep: the sampling step, frames are 16 ms
    done
    # the release of the press: no drag is on by then, so it does nothing
    m 0 $((xt + 40)) m
    ended=$(ti show-environment -g DANEEL_TEST_X 2>/dev/null || true)
    printf 'set -g @daneel_drag_finish { %s }\n' "$fin" >"$TMPDIR/fin.conf"; ti source-file "$TMPDIR/fin.conf"; ti set-environment -gu DANEEL_TEST_X 2>/dev/null || true
    # every variable goes at the end (hand check of the pane titles); a snap's end is where its last frame put X
    case $mode in
      full) want=" //"; [ "$ended" = "DANEEL_TEST_X=$((x0 + (d - x0) * 15 / 16))" ] || { echo "$t: cancel, full: the snap ended at [$ended], not $((x0 + (d - x0) * 15 / 16)) (D=$d X=$x0)" >&2; exit 1; } ;;
      reduced) want=" //"; [ -z "$ended" ] || { echo "$t: cancel, reduced: a snap ran [$ended]" >&2; exit 1; } ;;
    esac
    # any frame may be missed under load, all three too (a full check with two checks built at once saw none): each one seen at its
    # own place (1/16, 8/16, 15/16 of the way). The end alone tells the snap: without it nothing is recorded
    if [ "$mode" = full ]; then
      e3=$((x0 + (d - x0) * 15 / 16))
      frames=$(printf '%s' "$seen" | grep -oE ' [123]/[0-9]+/1' || true)
      for f in $frames; do
        v=${f#*/}; v=${v%/*}
        case ${f%%/*} in 1) e=$((x0 + (d - x0) / 16)) ;; 2) e=$((x0 + (d - x0) * 8 / 16)) ;; *) e=$e3 ;; esac
        [ "$v" = "$e" ] || { echo "$t: cancel, full: frame ${f%%/*} at $v, not $e: $seen (D=$d X=$x0)" >&2; exit 1; }
      done
      seen=$(printf '%s' "$seen" | sed -E 's#( [123]/[0-9]+/1)+##')
      # between the finish's first unset (SE, L) and the end's (X) a run-shell -C lets a sample in: X as the last frame left it
      # (3.8a, once), which the record above already proves
      seen=$(printf '%s' "$seen" | sed -E "s# /$e3/##")
    fi
    [ "$seen" = "$want" ] || { echo "$t: cancel, $mode: $seen, not $want (D=$d X=$x0)" >&2; exit 1; }
  done
  # hand check of the pane titles (2026-12-14), with a real pointer. A program that asks for the mouse (SGR) and logs what it reads,
  # in a second pane of window one: a plain click reaches it, press and release; its title's menu, "Swap with…" clicked (motion
  # first) and the other pane's number typed, swaps the two, and the item's release does not reach the program; nor does the
  # release of a tab drag cancelled with Esc over it.
  ti select-window -t main:0; ti set-environment -gh DANEEL_MOTION reduced
  # room for the whole pane menu under a title: in 10 rows 3.8a cut it at the client's edge (Close pane not drawn; 3.7b moved it up)
  "$t" -S "$o" resize-window -t lab -y 24
  await "24 for the client's height" 5 eq 24 client height
  redraw
  # A view that ends (the tab menu's Close view, its program's own end) beside a pane that somebody split off: that pane stays, and the tab is one
  # of here again, its name too where it was the host's. Alone, its tab goes. By the keys of a real client.
  vtab() { # DETACHED?: a view tab as own.rs makes it, its pane in vp
    ti new-window ${1:+"$1"} -t main: -n hostb "$TMPDIR/a dir/daneel" view hostb 1-1 7 \; set -w -t main:hostb @daneel_host hostb \; set -w -t main:hostb @daneel_target hostb/1-1/7 \; set -w -t main:hostb allow-rename off
    vp=$(ti display -p -t main:hostb '#{pane_id}'); vw=$(ti display -p -t main:hostb '#{window_id}')
  }
  here_() { ti show -w -t "$vw" | grep -cE '^(@daneel_host|@daneel_target|allow-rename|automatic-rename) ' || true; }
  alive() { ti list-panes -a -F '#{pane_id}' | grep -cx "$1" || true; }
  close_view() { ti switch-client -c "$c" -T prefix; ti send-keys -K -c "$c" u; await "the tab menu" 3 on_screen 'Close view'; ti send-keys -K -c "$c" X; }
  home_=$(ti display -p -c "$c" '#{window_id}')
  vtab; sp=$(ti split-window -hb -d -P -F '#{pane_id}' -t "$vp" /bin/sh)
  [ "$(here_)" = 4 ] || { echo "$t: a view tab with a split pane is not one: $(ti show -w -t "$vw")" >&2; exit 1; }
  close_view; await "the view's end by the menu" 3 eq 0 alive "$vp"
  [ "$(alive "$sp")" = 1 ] || { echo "$t: Close view took the pane beside the view" >&2; exit 1; }
  await "a tab of here after Close view" 3 eq 0 here_
  await "no title row for its one pane" 3 eq off ti show -wv -t "$vw" pane-border-status
  ti kill-window -t "$vw"
  vtab; close_view; await "the end of a view tab of one pane" 3 eq 0 alive "$vp"
  ! ti list-windows -a -F '#{window_id}' | grep -qx "$vw" || { echo "$t: Close view left an empty tab" >&2; exit 1; }
  # by itself, in a tab that nobody looks at, with a name that a person gave
  vtab -d; sp=$(ti split-window -d -P -F '#{pane_id}' -t "$vp" /bin/sh); ti rename-window -t "$vw" own; ti send-keys -t "$vp" C-c
  await "the end of the view's program" 3 eq 0 alive "$vp"; await "a tab of here, its own name kept" 3 eq 1 here_
  await "no title row for its one pane, by itself" 3 eq off ti show -wv -t "$vw" pane-border-status
  [ "$(ti display -p -t "$vw" '#{window_name}') $(alive "$sp")" = "own 1" ] || { echo "$t: a view that ended by itself: $(ti display -p -t "$vw" '#{window_name}'), pane $(alive "$sp")" >&2; exit 1; }
  ti kill-window -t "$vw"
  # the same end of a pane in a tab of here that nobody looks at: tmux runs the hook with the active tab as the current one
  vw=$(ti new-window -d -P -F '#{window_id}' -t main: /bin/sh); sp=$(ti split-window -d -P -F '#{pane_id}' -t "$vw" "$TMPDIR/a dir/daneel" here)
  await "the title rows of a split in the background" 3 eq top ti show -wv -t "$vw" pane-border-status
  ti send-keys -t "$sp" C-c; await "the end of its program" 3 eq 0 alive "$sp"
  await "no title row for the pane left in the background" 3 eq off ti show -wv -t "$vw" pane-border-status
  ti kill-window -t "$vw"
  # a tab that is gone before its hook runs (two panes that end together; a tab dropped on a pane): nothing is said over the bar
  gone() { ti show-messages | grep -c 'message: .*No such window' || true; }
  vw=$(ti new-window -d -P -F '#{window_id}' -t main: /bin/sh); sp=$(ti split-window -d -P -F '#{pane_id}' -t "$vw" /bin/sh)
  ti kill-pane -t "$vw" \; kill-pane -t "$sp"; vw=$(ti new-window -d -P -F '#{window_id}' -t main: /bin/sh); ti join-pane -d -s "$vw" -t main:1
  ti kill-pane -t main:1.1
  sleep 0.2 # sleep: nothing is to come
  [ "$(gone)" = 0 ] || { echo "$t: the title rows' hook spoke of a tab that is gone: $(ti show-messages | grep -m2 'No such window')" >&2; exit 1; }
  ti display-message -c "$c" 'No such window: @0'; [ "$(gone)" = 1 ] || { echo "$t: such a message would not be seen" >&2; exit 1; }
  # two views in one tab (one joined to the other by hand): Close view takes one of them, then the other
  vtab; v1=$vp; ti rename-window -t "$vw" first; vtab; ti join-pane -s "$v1" -t "$vp"; ti select-window -t "$vw"
  # shellcheck disable=SC2329 # await runs it
  both() { echo $(( $(alive "$v1") + $(alive "$vp") )); }
  close_view
  await "one of two views closed" 3 eq 1 both; close_view; await "the other one closed" 3 eq 0 both
  # a tab whose view ended before these lines were there (or under those of an older Daneel) is one of here once they are loaded
  vtab -d; sp=$(ti split-window -d -P -F '#{pane_id}' -t "$vp" /bin/sh); ti set-hook -gu 'window-layout-changed[12]'; ti kill-pane -t "$vp"
  [ "$(here_)" = 4 ] || { echo "$t: with no hook the tab was cleaned all the same: the check sees nothing" >&2; exit 1; }
  ti source-file "$BAR_ON"; ti set -g @daneel_save ''; [ "$(here_) $(alive "$sp")" = "0 1" ] || { echo "$t: a tab left by a view before the load: $(ti show -w -t "$vw")" >&2; exit 1; }
  ti kill-window -t "$vw"; ti switch-client -c "$c" -t "$home_"
  app=$(ti split-window -h -d -P -F '#{pane_id}' -t main:0 "sh -c 'printf \"\\033[?1000h\\033[?1006h\"; stty raw -echo; exec cat >$TMPDIR/app.log'")
  left=$(ti list-panes -t main:0 -F '#{pane_id}' | head -1)
  await "the program that asks for the mouse" 5 eq 1 ti display -p -t "$app" '#{mouse_any_flag}'
  await "the title rows of a split window" 5 eq 2 titles; redraw
  # columns, not bytes, of the n-th $2 on line $1 of the client
  at() { cap=$("$t" -S "$o" capture-pane -p -t lab); l=$(printf '%s\n' "$cap" | sed -n "$1p"); p=$l; for _ in $(seq "$3"); do q=${p#*"$2"}; p=$q; done
    echo $(( $(printf '%s' "${l%"$2$p"}" | LC_ALL=C.UTF-8 wc -m) + 1 )); }
  yt=$(printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | grep -n '≡' | head -1 | cut -d: -f1)
  [ -n "$yt" ] || { echo "$t: no title row on a split window" >&2; "$t" -S "$o" capture-pane -p -t lab >&2; exit 1; }
  xa=$(at "$yt" '≡' 2)
  # board 21 (hand check item 4): a band of the bar's colour, a dim idle for the shell, the clicks chip at the right end
  tl=$("$t" -S "$o" capture-pane -p -e -t lab | sed -n "${yt}p")
  printf '%s' "$tl" | grep -q '48;2;27;32;41' || { echo "$t: the title row has no band: $tl" | cat -v >&2; exit 1; }
  printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | sed -n "${yt}p" | grep -q 'sh · .* idle' || { echo "$t: no idle on the shell's title" >&2; exit 1; }
  xc=$(at "$yt" 'clicks to app' 1); [ "$xc" -gt $((xa + 40)) ] || { echo "$t: the clicks chip is not at the right end: $xc (title at $xa)" >&2; exit 1; }
  mm() { "$t" -S "$o" send-keys -t lab -l "$(printf '\033[<%s;%s;%s%s' "$1" "$2" "$3" "$4")"; hand; }
  ups() { grep -ao $'\033\[<[0-9]*;[0-9]*;[0-9]*m' "$TMPDIR/app.log" | wc -l; }
  downs() { grep -ao $'\033\[<[0-9]*;[0-9]*;[0-9]*M' "$TMPDIR/app.log" | wc -l; }
  read_so_far() { echo "$(downs) $(ups)"; }
  mm 0 $((xa + 4)) $((yt + 2)) M; mm 0 $((xa + 4)) $((yt + 2)) m
  await "a plain click in the program, a press and a release" 3 eq "1 1" read_so_far
  # a triple click: three presses and three releases (audit: the third press is TripleClick1Pane, whose release was dropped)
  for _ in 1 2 3; do mm 0 $((xa + 6)) $((yt + 3)) M; mm 0 $((xa + 6)) $((yt + 3)) m; done
  await "a triple click in the program, whole" 3 eq "4 4" read_so_far
  # a selection in its pane while its clicks are off (copy mode's own drag end runs, not the root release): it must leave nothing that
  # lets the menu item's release below through (audit)
  ti set -p -t "$app" @daneel_noclicks 1; redraw
  mm 0 $((xa + 4)) $((yt + 3)) M; mm 32 $((xa + 12)) $((yt + 3)) M
  await "copy mode, by a drag with the clicks off" 3 eq 1 ti display -p -t "$app" '#{pane_in_mode}'
  mm 0 $((xa + 12)) $((yt + 3)) m; await "the end of the selection" 3 eq 0 ti display -p -t "$app" '#{pane_in_mode}'
  ti send-keys -t "$app" -X cancel 2>/dev/null || true; ti set -pu -t "$app" @daneel_noclicks; redraw
  # a release that no press of its own came before (a menu item's in a real client; here sent bare): the program never sees it
  u0=$(ups); mm 0 $((xa + 4)) $((yt + 3)) m
  sleep 0.3 # sleep: nothing is to come
  [ "$(ups)" = "$u0" ] || { echo "$t: a release without its press reached the program after a selection ($(ups) releases, $u0 before)" >&2; exit 1; }
  # a double click: tmux 3.8a fires DoubleClick1Pane from its click timer, 300 ms after the second press and after its release
  # (server-client.c, server_client_click_timer; KEYC_CLICK_TIMEOUT): that must leave a stray release no way through. The wait before
  # ends any click sequence of the steps above, so that this press is a first one (2026-12-23: one was a SecondClick, and the check red)
  sleep 0.4 # sleep: tmux's click timer
  mm 0 $((xa + 6)) $((yt + 3)) M; mm 0 $((xa + 6)) $((yt + 3)) m; mm 0 $((xa + 6)) $((yt + 3)) M; mm 0 $((xa + 6)) $((yt + 3)) m
  # both presses and both releases in the program before the bare release (measured on 3.8a: the timer's DoubleClick gives it nothing
  # more); a fixed wait let them come late under load (seen: 4 releases before, 6 after). Then the timer, which fires 300 ms after
  await "a double click in the program, whole" 5 eq "6 6" read_so_far
  sleep 0.4 # sleep: tmux's click timer, which nothing in the program shows
  u0=$(ups); mm 0 $((xa + 4)) $((yt + 3)) m
  sleep 0.3 # sleep: nothing is to come
  [ "$(ups)" = "$u0" ] || { echo "$t: a release without its press reached the program after a double click ($(ups) releases, $u0 before)" >&2; exit 1; }
  # the same with the right button (DoubleClick3Pane, the click timer's too)
  sleep 0.4 # sleep: tmux's click timer
  mm 2 $((xa + 6)) $((yt + 3)) M; mm 2 $((xa + 6)) $((yt + 3)) m; mm 2 $((xa + 6)) $((yt + 3)) M; mm 2 $((xa + 6)) $((yt + 3)) m
  await "a right double click in the program, whole" 5 eq "8 8" read_so_far
  sleep 0.4 # sleep: tmux's click timer, which nothing in the program shows
  u0=$(ups); mm 0 $((xa + 4)) $((yt + 3)) m
  sleep 0.3 # sleep: nothing is to come
  [ "$(ups)" = "$u0" ] || { echo "$t: a release without its press reached the program after a right double click ($(ups) releases, $u0 before)" >&2; exit 1; }
  mm 2 "$xa" "$yt" M; mm 2 "$xa" "$yt" m; await "the pane menu on a right click of a title" 3 on_screen "Swap with"
  ys=$(printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | grep -n 'Swap with' | head -1 | cut -d: -f1)
  mcap=$("$t" -S "$o" capture-pane -p -t lab)
  for item in 'Clicks go to the app  ✓ *(M)' 'Peek · on the screen' 'Break out to a tab *(t)' 'Close pane *(X)'; do
    printf '%s' "$mcap" | grep -q "$item" || { echo "$t: the pane menu has no [$item]" >&2; printf '%s\n' "$mcap" >&2; exit 1; }
  done
  # the item's right end, over the program's pane: the release of the click lands there
  xs=$(at "$ys" '(s)' 1)
  mm 35 "$xs" "$ys" M; mm 0 "$xs" "$ys" M; mm 0 "$xs" "$ys" m
  sleep 1 # sleep: the item opens display-panes 0.3 s after its press; no format says it is open
  n=$(ti display -p -t "$left" '#{pane_index}'); "$t" -S "$o" send-keys -t lab "$n"
  leftmost() { ti list-panes -t main:0 -F '#{pane_id}' | head -1; }
  await "the swap of Swap with…" 3 eq "$app" leftmost
  [ "$(ups)" = "$u0" ] || { echo "$t: the release of a menu item reached the program ($(ups) releases, $u0 before)" >&2; exit 1; }
  # the app is the left pane now: a tab dragged over it, cancelled, released there
  cap=$("$t" -S "$o" capture-pane -p -t lab); y2=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); x2=$(at "$y2" ' two' 1)
  mm 0 $((x2 + 2)) "$y2" M; mm 32 $((x2 + 5)) "$y2" M; mm 32 4 $((yt + 2)) M
  ti send-keys -K -c "$c" Escape; mm 0 4 $((yt + 2)) m
  sleep 0.3 # sleep: nothing is to come
  [ "$(ups)" = "$u0" ] || { echo "$t: the release of a cancelled tab drag reached the program ($(ups) releases, $u0 before)" >&2; exit 1; }
  ti kill-pane -t "$app"; ti set-environment -gh DANEEL_MOTION full
  # past the 1 s of "cancelled", by its own end
  await "the end of cancelled" 4 eq "" ti show-environment -gh DND_V; clean "the pane checks"
  # board 21, the pane drag (the owner's option (a)): a title dragged says moving… and the bar what ends it; the release chooses.
  # Three panes: p1 the left column, p2 over p3 on the right. 200 columns: the bar's hint is drawn only where the tabs leave room.
  w0=$(ti display -p -c "$c" '#{client_width}'); "$t" -S "$o" resize-window -t lab -x 200
  await "200 for the client's width" 5 eq 200 client width
  p1=$(ti list-panes -t main:0 -F '#{pane_id}' | head -1)
  p2=$(ti split-window -h -d -P -F '#{pane_id}' -t "$p1" /bin/sh); p3=$(ti split-window -v -d -P -F '#{pane_id}' -t "$p2" /bin/sh)
  await "three title rows" 5 eq 3 titles; redraw
  geo() { ti display -p -t "$1" "#{pane_left} #{pane_top} #{pane_width} #{pane_height}"; }
  # the client's row of window row 0: the first title row is the row above the panes' top
  soff=$(( $(printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | grep -n '≡' | head -1 | cut -d: -f1) - $(geo "$p1" | cut -d' ' -f2) ))
  # SGR cells: of a pane's title (its 5th column), of a cell of its body at the given fractions of its width and height (in 8ths)
  tcell() { set -- $(geo "$1"); echo "$(( $1 + 5 )) $(( $2 + soff ))"; }
  bcell() { set -- $(geo "$1") "$2" "$3"; echo "$(( $1 + 1 + $3 * $5 / 8 )) $(( $2 + soff + 1 + $4 * $6 / 8 ))"; }
  # A press within 300 ms of the last one is a double click to tmux (KEYC_CLICK_TIMEOUT; SecondClick1Control3), which lifts nothing. Nor did one
  # right after the split that made the title (3 of 3; 90 ms later it did, every state read being right both times): not explained.
  # Lifted is seen, or a drop that moves nothing would pass where nothing was lifted (audit).
  press_and_move() {
    sleep 0.31 # sleep: past both
    set -- $(tcell "$1"); mm 0 "$1" "$2" M; mm 32 $(( $1 + 2 )) "$2" M
  }
  lift() { press_and_move "$1"; await "the lift of a title that is dragged" 3 eq "$1" dpd; }
  drop() { mm 32 "${1% *}" "${1#* }" M; mm 0 "${1% *}" "${1#* }" m; }
  dpd() { ti display -p '#{DPD_S}'; }
  ti set-environment -gh DANEEL_MOTION off
  lift "$p3"; redraw
  cap=$("$t" -S "$o" capture-pane -p -t lab)
  printf '%s' "$cap" | grep -q 'moving…' || { echo "$t: the lifted title does not say moving…" >&2; printf '%s\n' "$cap" >&2; exit 1; }
  printf '%s' "$cap" | grep -q 'esc cancels · the zone is chosen at release' || { echo "$t: the bar does not say what ends a pane drag" >&2; printf '%s\n' "$cap" >&2; exit 1; }
  [ -n "$(ti show -pv -t "$p3" window-style)" ] || { echo "$t: the lifted pane is not dimmed" >&2; exit 1; }
  # Esc, then the held button moves on over the title (Opus audit: on 3.8a every motion has the key of where the drag began)
  # "cancelled" (DND_V) is taken off by its own timer 1 s after Esc (drag.nix, run-shell -d 1, checked as text above): read with the drag's end in one call, the
  # moment Esc is handled. Read after the two moves below, it was gone beside load (seen: "cancelled []")
  ti send-keys -K -c "$c" Escape; await "the end of the drag on Esc, said cancelled" 3 eq "|$c" ti display -p '#{DPD_S}|#{DND_V}'; set -- $(tcell "$p3"); mm 32 $(( $1 + 4 )) "$2" M
  sleep 0.2 # sleep: nothing is to come
  [ -z "$(dpd)" ] || { echo "$t: a motion after Esc lifted the pane again" >&2; exit 1; }
  mm 0 4 4 m
  sleep 0.2 # sleep: nothing is to come
  [ -z "$(dpd)" ] && [ -z "$(ti show -pv -t "$p3" window-style)" ] || {
    echo "$t: Esc left the pane drag: [$(dpd)] style [$(ti show -pv -t "$p3" window-style)]" >&2; exit 1; }
  # its own pane, the status line: nothing moves, and it says cancelled
  before=$(ti list-panes -t main:0 -F '#{pane_id}#{pane_left}#{pane_top}' | tr '\n' ' ')
  lift "$p3"; drop "$(bcell "$p3" 4 4)"; await "the end of a drag dropped on itself" 3 eq "" dpd
  lift "$p3"; drop "1 $(ti display -p -c "$c" '#{client_height}')"
  await "the end of a drag dropped on the status line" 3 eq "" dpd
  [ "$(ti list-panes -t main:0 -F '#{pane_id}#{pane_left}#{pane_top}' | tr '\n' ' ')" = "$before" ] && [ -z "$(dpd)" ] || {
    echo "$t: a pane drag released on itself or the status line moved something: $before / $(ti list-panes -t main:0 -F '#{pane_id}#{pane_left}#{pane_top}' | tr '\n' ' ')" >&2; exit 1; }
  # the lower quarter of p1: p3 goes under it, in its column (ui.motion off: at once)
  lift "$p3"; drop "$(bcell "$p1" 4 7)"
  under() { set -- $(geo "$p1") $(geo "$p3"); [ "$5" = "$1" ] && [ "$6" -gt "$2" ]; }
  await "p3 under p1, dropped on its lower quarter" 3 under
  set -- $(geo "$p1"); l1=$1 t1=$2; set -- $(geo "$p3")
  [ "$1" = "$l1" ] && [ "$2" -gt "$t1" ] && [ "$(ti display -p -t main:0 '#{pane_id}')" = "$p3" ] || {
    echo "$t: dropped on p1's lower quarter, p3 is at $1 $2 (p1 $l1 $t1), active $(ti display -p -t main:0 '#{pane_id}')" >&2; exit 1; }
  # the middle of p2: p1 and p2 trade places
  set -- $(geo "$p1"); g1="$1 $2"; set -- $(geo "$p2"); g2="$1 $2"
  lift "$p1"; drop "$(bcell "$p2" 4 4)"
  place() { geo "$1" | cut -d' ' -f1,2; }
  await "p1 in p2's place, dropped on its middle" 3 eq "$g2" place "$p1"
  set -- $(geo "$p1"); [ "$1 $2" = "$g2" ] && set -- $(geo "$p2") && [ "$1 $2" = "$g1" ] || {
    echo "$t: dropped on p2's middle, no swap: p1 $(geo "$p1") p2 $(geo "$p2") (were $g1 / $g2)" >&2; exit 1; }
  # another title: a swap too
  lift "$p1"; drop "$(tcell "$p2")"; await "p1 back in its place, dropped on p2's title" 3 eq "$g1" place "$p1"
  # ui.motion reduced: the chosen part flashes, then the pane goes (polled: the flash lives 0.4 s from the release)
  ti set-environment -gh DANEEL_MOTION reduced
  lift "$p3"; drop "$(bcell "$p2" 7 4)"
  flashing() { ti list-panes -t main:0 -F '#{pane_start_command}' | grep -q daneel-pane-flash; }
  await "the flash of the chosen part" 2 flashing; await "the end of the flash" 3 not flashing
  set -- $(geo "$p2"); l2=$1; set -- $(geo "$p3")
  if [ "$1" -le "$l2" ]; then
    echo "$t: a drop on p2's right edge with ui.motion reduced: p3 at $(geo "$p3"), p2 at $(geo "$p2")" >&2; exit 1; fi
  # mouse.drag.enabled off: no lift
  ti set-environment -gh DANEEL_DRAG_ON 0; press_and_move "$p3"
  sleep 0.2 # sleep: nothing is to come
  [ -z "$(dpd)" ] || { echo "$t: a pane was lifted with mouse.drag.enabled off" >&2; exit 1; }
  set -- $(tcell "$p3"); mm 0 $(( $1 + 4 )) "$2" m; ti set-environment -gu DANEEL_DRAG_ON
  left=$(ti show-environment -gh | { grep -o '^DPD_[A-Z]*' || true; } | tr '\n' ' ')
  [ -z "$left" ] || { echo "$t: after the pane drags: $left" >&2; exit 1; }
  for p in "$p1" "$p2" "$p3"; do [ -z "$(ti show -pv -t "$p" window-style)" ] || { echo "$t: $p kept the lifted style" >&2; exit 1; }; done
  ti kill-pane -t "$p2"; ti kill-pane -t "$p3"; ti set-environment -gh DANEEL_MOTION full
  "$t" -S "$o" resize-window -t lab -x "$w0"
  await "$w0 for the client's width" 5 eq "$w0" client width
  await "the end of cancelled" 4 eq "" ti show-environment -gh DND_V; clean "the pane drags"
  "$t" -S "$o" resize-window -t lab -y 10
  await "10 for the client's height" 5 eq 10 client height
  redraw
  # audit D3d: a client that goes during the frames takes its timers with it; client-detached finishes them. A settle held
  # by hand (no timer), two bound for the end; the lab's client detaches: two is last, and no drag nor flash is left
  ti set-environment -gh DANEEL_MOTION full
  last=$(ti list-windows -t main -F '#{window_index}' | sort -n | tail -1)
  for kv in "S=$(ti display -p -t main:two '#{window_id}')" "I=$(ti display -p -t main:two '#{window_index}')" "B=$(ti display -p -t main '#{session_id}')" \
    "C=$c" "L=1" "SE=1" "SK=m" "SM=-a" "ST=$last" "P=$((last + 1))" "W=9"; do ti set-environment -gh "DND_${kv%%=*}" "${kv#*=}"; done
  ti detach-client -t "$c"
  finished() { [ "$(ti list-windows -t main -F '#W' | tail -1)" = two ] && [ -z "$(ti display -p '#{DND_L}#{DND_SE}#{DND_E}')" ]; }
  await "the finish of a settle whose client went" 3 finished
  # the lab's client is gone, and with it the outer session
  "$t" -S "$o" kill-server 2>/dev/null || true; ti kill-server; rm -f "$i" "$o"
  # board 24's pulse: the tab DANEEL_PULSE names is drawn on its state's tint, the others on the pill; with it empty, none
  pa=$TMPDIR/pa; tq() { "$t" -S "$pa" "$@"; }
  tq -f /dev/null new-session -d -s main -x 80 -y 10 /bin/sh; tq source-file "$BAR_ON"
  w1=$(tq new-window -d -P -F '#{window_id}' -t main /bin/sh); w2=$(tq new-window -d -P -F '#{window_id}' -t main /bin/sh)
  tab() { tq display-message -p -t "$1" '#{T:window-status-format}'; }
  tq set-environment -gh DANEEL_PULSE " $w1:a "
  # from a service that lives: DANEEL_UNTIL ahead; one in the past (a service that died) draws no tint
  tq set-environment -gh DANEEL_UNTIL 1
  ! tab "$w1" | grep -qF '#4d3421' || { echo "$t: a dead service's pulse tints a tab" >&2; exit 1; }
  tq set-environment -gh DANEEL_UNTIL 99999999999
  tab "$w1" | grep -qF '#4d3421' || { echo "$t: the pulsed tab is not on the asks tint: $(tab "$w1")" >&2; exit 1; }
  # A format with a % in it goes through strftime into 8192 bytes, and one longer is drawn empty ("format is too long", format.c, measured
  # on 3.8a: the pulsed tab at 8632 bytes drew nothing). Every option and format of the bar under that, and the guard can fail. Not the prefix
  # keys' records of a command (@daneel_key_<action>_cmd, _ours, _was): commands and list-keys' print of them, which `daneel keys apply`
  # reads as values (`#{@…}` inserts a value unexpanded) and binds through source-file, never drawn (the tab menu's is about 18 KB; prefix u
  # opens it below). The key itself (_at) is drawn by the hint and the strip, and is measured.
  # Nor the hover's two command lists (@daneel_hv_bind, _unbind, about 12 KB): run by run-shell -C "#{@…}", which inserts the value
  # unexpanded and runs it, never drawn; the desk tests bind through them.
  longs() {
    { tq show -g | sed -n 's/^\(@daneel_[a-z0-9_]*\|status-format\[[0-9]*\]\) .*/\1/p' | grep -vE '^@daneel_(key_[a-z_]+_(cmd|ours|was)|hv_(bind|unbind))$' | while read -r o; do echo "$(tq show -gv "$o" | wc -c) $o"; done
      tq show -gw | sed -n 's/^\(@daneel_[a-z0-9_]*\|window-status[a-z-]*format\) .*/\1/p' | while read -r o; do echo "$(tq show -gwv "$o" | wc -c) $o"; done
    } | awk '$1 >= 8192'
  }
  [ -z "$(longs)" ] || { echo "$t: drawn empty, 8192 bytes or more: $(longs)" >&2; exit 1; }
  tq set -g @daneel_too_long "$(head -c 8200 /dev/zero | tr '\0' x)"
  longs | grep -q ' @daneel_too_long$' || { echo "$t: the guard of 8192 bytes misses one of 8200" >&2; exit 1; }
  tq set -gu @daneel_too_long
  # and the records' exception is theirs alone: a key the hint draws, as long, is seen
  nextAt=$(tq show -gv @daneel_key_next_at)
  tq set -g @daneel_key_next_at "$(head -c 8200 /dev/zero | tr '\0' x)"
  longs | grep -q ' @daneel_key_next_at$' || { echo "$t: the guard of 8192 bytes misses a drawn prefix key of 8200" >&2; exit 1; }
  tq set -g @daneel_key_next_at "$nextAt"
  # and the hover's exception is its two lists alone: a hover format that is drawn, as long, is seen
  hvTab=$(tq show -gv @daneel_hv_tab)
  tq set -g @daneel_hv_tab "$(head -c 8200 /dev/zero | tr '\0' x)"
  longs | grep -q ' @daneel_hv_tab$' || { echo "$t: the guard of 8192 bytes misses a drawn hover format of 8200" >&2; exit 1; }
  tq set -g @daneel_hv_tab "$hvTab"
  ! tab "$w2" | grep -qF '#4d3421' || { echo "$t: another tab is on the asks tint" >&2; exit 1; }
  tq set-environment -gh DANEEL_PULSE ""
  ! tab "$w1" | grep -qF '#4d3421' || { echo "$t: an empty DANEEL_PULSE tints a tab" >&2; exit 1; }
  # A pane in doubt (DANEEL_DOUBT, the service's list in DANEEL_SNOOZED's form): its mark in the dim ink, and an ask is left out of the
  # plates the picture draws (@daneel_gasked, which the layout reads). A tab the list does not name, an empty list and a dead service's
  # list change nothing.
  p1=$(tq display -p -t "$w1" '#{pane_id}') p2=$(tq display -p -t "$w2" '#{pane_id}')
  tq set -p -t "$w1" @claude error; tq set -p -t "$w2" @claude ask
  # without the glyph: in the sandbox, with no UTF-8 locale, display-message prints it as _
  dimmed() { tab "$1" | grep -qF '#[fg=#949dad] '; }
  plated() { [ "$(tq display -p -t "$1" '#{E:@daneel_gasked}')" = 1 ]; }
  { tab "$w1" | grep -qF '#[fg=#f27a80]' && ! dimmed "$w1" && plated "$w2"; } || { echo "$t: without a list, not the state's mark: $(tab "$w1")" >&2; exit 1; }
  tq set-environment -gh DANEEL_DOUBT " $p1 $p2 "
  { dimmed "$w1" && ! tab "$w1" | grep -qF '#f27a80'; } || { echo "$t: the mark of a pane in doubt is not dim: $(tab "$w1")" >&2; exit 1; }
  ! plated "$w2" || { echo "$t: an ask in doubt is among the plates the picture draws" >&2; exit 1; }
  tq set-environment -gh DANEEL_DOUBT " $p2 "
  ! dimmed "$w1" || { echo "$t: a pane the list does not name has its mark dim" >&2; exit 1; }
  tq set-environment -gh DANEEL_DOUBT " $p1 $p2 "; tq set-environment -gh DANEEL_UNTIL 1
  { ! dimmed "$w1" && plated "$w2"; } || { echo "$t: a dead service's list dims a mark" >&2; exit 1; }
  tq set-environment -gh DANEEL_UNTIL 99999999999; tq set-environment -gh DANEEL_DOUBT ""
  { ! dimmed "$w1" && plated "$w2"; } || { echo "$t: an empty DANEEL_DOUBT dims a mark" >&2; exit 1; }
  tq kill-server; rm -f "$pa"
  # What the bar draws is readable in both palettes (theme.rs's dark and light, board 39): every run of text with a letter or digit
  # in it is at least 4.5:1 on its ground (WCAG 2 AA), as the tmux client draws it (capture-pane -e of a client with RGB, so the
  # colours are the theme's and not the 256 nearest). A run with the terminal's own colours (the pane's shell) is not the bar's.
  # And every colour is one of that theme's: a dark pill on a light bar reads well and is still wrong (hand check F4). Both lines of
  # the bar, without a service: the second (the hosts line) may come after the first, so both are waited for. Red on the light palette with its text made its status colour, and on the light bar held to the dark theme's colours.
  drawn() { # CONF THEME'S-COLOURS
    ci=$TMPDIR/ci co=$TMPDIR/co; tc() { "$t" -S "$ci" "$@"; }
    tc -f /dev/null new-session -d -s main -n one -x 140 -y 10 /bin/sh; tc set -g default-shell /bin/sh
    tc set -as terminal-features 'xterm-256color:RGB'; tc source-file "$1"
    for w in two three; do tc new-window -d -t main -n "$w" /bin/sh; done
    printf 'set -g status off\nset -g default-shell /bin/sh\n' >"$TMPDIR/co.conf"
    "$t" -S "$co" -f "$TMPDIR/co.conf" new-session -d -s lab -x 140 -y 12 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $ci attach -t main"
    for i in $(seq 200); do
      "$t" -S "$co" capture-pane -p -t lab >"$TMPDIR/plain"; grep -q ' two' "$TMPDIR/plain" && grep -q 'daneel is not running .*[0-9][0-9]:[0-9][0-9]' "$TMPDIR/plain" && grep -q 'prefix g daneel · prefix a next .*daneel is not running' "$TMPDIR/plain" && break
      [ "$i" -lt 200 ] || { echo "the bar never drew its two lines, with the hint on the second:"; cat "$TMPDIR/plain"; return; }
      sleep 0.05 # sleep: this loop's step (a function whose words are read: it cannot end the check)
    done
    "$t" -S "$co" capture-pane -e -p -t lab >"$TMPDIR/drawn"
    "$t" -S "$co" kill-server; tc kill-server; rm -f "$ci" "$co"
    awk -v own="$2" '
      BEGIN { no = split(own, o, " "); for (i = 1; i <= no; i++) mine[o[i]] = 1 }
      function lin(c) { c = c / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ^ 2.4 }
      function lum(rgb,  p) { split(rgb, p, ";"); return 0.2126 * lin(p[1]) + 0.7152 * lin(p[2]) + 0.0722 * lin(p[3]) }
      function ratio(a, b,  x, y) { x = lum(a) + 0.05; y = lum(b) + 0.05; return x > y ? x / y : y / x }
      function other(c) { if (run != "" && c != "" && !(c in mine)) { alien++; printf "not of this theme: %s in \"%s\"\n", c, run } }
      function flush() { other(fg); other(bg); if (run ~ /[A-Za-z0-9]/ && fg != "" && bg != "") { n++; r = ratio(fg, bg); if (r < 4.5) { bad++; printf "%.2f:1 \"%s\" fg %s bg %s\n", r, run, fg, bg } } run = "" }
      # capture-pane -e carries the colours over a line end: reset there, the hosts line had no ground and its clock went unread
      { run = ""; line = $0
        while (length(line) > 0) {
          if (substr(line, 1, 2) == "\033[" && match(line, /^\033\[[0-9;]*m/)) {
            flush(); np = split(substr(line, 3, RLENGTH - 3), q, ";")
            for (i = 1; i <= np; i++) {
              v = q[i] + 0
              if (q[i] == "" || v == 0) { fg = ""; bg = "" }
              else if (v == 38 && q[i + 1] == 2) { fg = q[i + 2] ";" q[i + 3] ";" q[i + 4]; i += 4 }
              else if (v == 48 && q[i + 1] == 2) { bg = q[i + 2] ";" q[i + 3] ";" q[i + 4]; i += 4 }
              else if (v == 38 || v == 48) { if (v == 38) fg = ""; else bg = ""; i += 2 }
              else if (v == 39 || (v >= 30 && v <= 37) || (v >= 90 && v <= 97)) fg = ""
              else if (v == 49 || (v >= 40 && v <= 47) || (v >= 100 && v <= 107)) bg = ""
              else if (v == 7) { fg = ""; bg = "" }
            }
            line = substr(line, RLENGTH + 1)
          } else { run = run substr(line, 1, 1); line = substr(line, 2) }
        }
        flush() }
      END { printf "runs %d low %d alien %d\n", n, bad, alien }' "$TMPDIR/drawn"
  }
  for theme in dark light; do
    case $theme in dark) conf=$BAR_ON own="$DARK_COLOURS" ;; light) conf=$BAR_ON_LIGHT own="$LIGHT_COLOURS" ;; esac
    seen=$(drawn "$conf" "$own")
    printf '%s\n' "$seen" | tail -1 | grep -qE '^runs [1-9][0-9]* low 0 alien 0$' || { echo "$t: the $theme bar ($conf) is hard to read, or not all of its theme:" >&2; printf '%s\n' "$seen" >&2; exit 1; }
    echo "$t: $conf: $(printf '%s\n' "$seen" | tail -1)"
  done
  seen=$(drawn "$BAR_ON_LIGHT" "$DARK_COLOURS")
  printf '%s\n' "$seen" | tail -1 | grep -qE ' alien [1-9]' || { echo "$t: a light bar passed as one of the dark theme: $seen" >&2; exit 1; }
  seen=$(drawn "$BAR_ON_LIGHT_LOW" "$LIGHT_COLOURS")
  printf '%s\n' "$seen" | tail -1 | grep -qE '^runs [1-9][0-9]* low [1-9]' || { echo "$t: a light bar with its text in the status colour passed the contrast check: $seen" >&2; exit 1; }
  # The undo holds with a client that draws, also where a configuration resets its status-format after it: line 0's #() runs the
  # layout once more meanwhile, and that run must not write its options again (14 of 15 before its guard; audit, tmux 3.8).
  ui=$TMPDIR/ui uo=$TMPDIR/uo; tu() { "$t" -S "$ui" "$@"; }
  tu -f /dev/null new-session -d -s main -x 140 -y 10 /bin/sh; tu set -g default-shell /bin/sh
  # a window with a pane-border-status of its own gets it back, one without gets none (hand check of b5b1d7c, N1)
  tu new-window -d -t main -n own /bin/sh; tu set -w -t main:own pane-border-status bottom
  borders() { tu list-windows -t main -F '#{window_id}' | while read -r w; do echo "$(tu show -wqv -t "$w" pane-border-status)/$(tu show -wqv -t "$w" @daneel_border)"; done | tr '\n' ' '; }
  # the undo on a server that never had Daneel (a configuration may load it each time) leaves them alone
  tu source-file "$BAR_OFF"; eq "/ bottom/ " borders || { echo "$t: the undo where there was no Daneel: $was" >&2; exit 1; }
  { cat "$BAR_OFF"; for n in 0 1 2 3 4; do echo "set -gu 'status-format[$n]'"; done; } >"$TMPDIR/off-then-formats.conf"
  printf 'set -g status off\nset -g default-shell /bin/sh\n' >"$TMPDIR/uo.conf"
  "$t" -S "$uo" -f "$TMPDIR/uo.conf" new-session -d -s lab -x 140 -y 12 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $ui attach -t main"
  left() { { tu show -t main; tu show -g; tu show -w -t main:0; } | grep -E '^@(daneel_(glines|gline|ggeom|l0|l11|rows_at|status_room)|hint|room) ' || true; }
  # the client may not be there yet
  ran() { [ -n "$(left)" ] || { tu refresh-client -S -t "$(tu list-clients -F '#{client_name}')" 2>/dev/null || true; false; }; }
  for i in 1 2 3 4 5; do
    tu source-file "$BAR_ON"; await "the layout's run for a client" 10 ran
    # the room, as a layout that tried it leaves it
    tu set -g @daneel_status_room 13
    sleep 1.2 # sleep: tmux runs a #() again only a second after its last run
    tu source-file "$TMPDIR/off-then-formats.conf"
    sleep 0.8 # sleep: the layout that was on its way ends
    [ -z "$(left)" ] || { echo "$t: after the undo ($i) the layout wrote again: $(left)" >&2; exit 1; }
    over=$(tu show -g status-format | grep -E '^status-format\[([5-9]|1[0-9])\]' | cut -d' ' -f1 | tr '\n' ' ' || true)
    [ -z "$over" ] || { echo "$t: after the undo ($i) our status lines are left: $over" >&2; exit 1; }
    eq "/ bottom/ " borders || { echo "$t: after the undo ($i) the windows' own pane-border-status and what was kept of it: $was" >&2; exit 1; }
    tu source-file "$BAR_OFF"; eq "/ bottom/ " borders || { echo "$t: after the undo ($i) once more: $was" >&2; exit 1; }
    # and one started after it (a hook that was on its way) writes nothing at all
    # (@row is the configuration's own layout's too, so it is only looked at here); and one of the away script's
    TMUX=$ui,1,0 sh -c "$layoutCmd"; [ -z "$(tu show -wqv -t main:0 @daneel_gline)" ] || { echo "$t: a layout run after the undo wrote @daneel_gline" >&2; exit 1; }
    for dir in out in; do TMUX=$ui,1,0 "$AWAY_SCRIPT" $dir "$(tu display -p -t main '#{s/[$]//:session_id}')"
      [ -z "$(tu show -t main | grep '^@away' || true)" ] || { echo "$t: the away script ($dir) wrote after the undo" >&2; exit 1; }
    done
    [ -z "$(left)" ] || { echo "$t: a layout run after the undo wrote: $(left)" >&2; exit 1; }
  done
  # a configuration that sets the title format itself, above these lines, and is loaded again: what was kept stays
  { echo "set -gu pane-border-format"; cat "$BAR_ON"; } >"$TMPDIR/reset-then-on.conf"
  tu split-window -d -t main:0 /bin/sh; for _ in 1 2 3; do tu source-file "$TMPDIR/reset-then-on.conf"; done; tu source-file "$BAR_OFF"
  eq "/ bottom/ " borders || { echo "$t: after three loads that reset the title format first: $was" >&2; exit 1; }
  tu kill-pane -a -t main:0
  # a global one that changes while Daneel is on: a window without its own goes on following it, one with its own (the global's now) keeps it
  tu source-file "$BAR_ON"; tu set -gw pane-border-status bottom; tu source-file "$BAR_ON"; tu source-file "$BAR_OFF"
  eq "/ bottom/ " borders || { echo "$t: after a change of the global one: $was" >&2; exit 1; }
  tu source-file "$BAR_ON"; tu set -gw pane-border-status top; tu source-file "$BAR_OFF"
  eq "/ / " borders || { echo "$t: a window with the global's value and a change of it: $was" >&2; exit 1; }
  tu set -gwu pane-border-status
  # a server where the Daneel before this one is on: what its windows have is Daneel's, not theirs; and lines loaded twice keep the first
  tu source-file "$BAR_ON"; for w in main:0 main:own; do tu set -uw -t "$w" @daneel_border; done
  tu source-file "$BAR_ON"; tu source-file "$BAR_ON"; eq "off/- off/- " borders || { echo "$t: over an older Daneel: $was" >&2; exit 1; }
  tu source-file "$BAR_OFF"; eq "/ / " borders || { echo "$t: the undo over an older Daneel left $was" >&2; exit 1; }
  # a rows_max that is no number is the default, not a bar without a layout
  tu source-file "$BAR_ON"; tu set-environment -gh DANEEL_ROWS_MAX "2 3"; tu set -qu -t main @daneel_gshown; TMUX=$ui,1,0 sh -c "$layoutCmd"
  [ -n "$(tu show -qv -t main @daneel_gshown)" ] || { echo "$t: rows_max '2 3' stopped the layout" >&2; exit 1; }
  # what the away script writes goes in tmux's own if: between a question of the script's and its write the undo may come (17 of 60 with the
  # undo 0 to 40 ms after a focus; audit). A race, so it is the text that is looked at.
  [ "$(grep -c "if -F '#{@daneel_rows}' " "$AWAY_SCRIPT")" = 2 ] || { echo "$t: the away script writes without asking in the same command" >&2; exit 1; }
  "$t" -S "$uo" kill-server; tu kill-server; rm -f "$ui" "$uo"
  # The layout again where a tab's width changes (bar.nix relayout; a release check: a view opened just after line 0's #() had run was
  # drawn with the hint of before over its end). DANEEL_FRAME set, as while the service draws a frame: line 0 runs no layout, the hooks
  # alone do. At 120 columns, tabs ab, 15 a's, b and a view v of hostb: the hint fits (room 46, it needs 33); 14 columns more and it does not.
  hi=$TMPDIR/hi ho=$TMPDIR/ho; th() { "$t" -S "$hi" "$@"; }
  long=aaaaaaaaaaaaaaa
  th -f /dev/null new-session -d -s main -n ab -x 120 -y 10 /bin/sh; th set -g default-shell /bin/sh; th source-file "$BAR_ON"
  th set-environment -gh DANEEL_FRAME 1
  th new-window -d -t main:1 -n "$long" /bin/sh; th new-window -d -t main:2 -n b /bin/sh
  th new-window -d -t main:3 -n v "$TMPDIR/a dir/daneel" view hostb 1-1 7 \; set -w -t main:3 @daneel_host hostb \; set -w -t main:3 allow-rename off
  printf 'set -g status off\nset -g default-shell /bin/sh\nset -g remain-on-exit on\n' >"$TMPDIR/ho.conf" # a client that detaches: attached again below
  "$t" -S "$ho" -f "$TMPDIR/ho.conf" new-session -d -s lab -x 120 -y 12 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $hi attach -t main"
  await "a client" 5 not eq "" th list-clients -F x
  # what a layout leaves: where every pill is
  hint() { th show -qv -t main @daneel_ggeom; }
  # the layout's own answer, from a run by hand: what the hooks must have come to
  run() { TMUX=$hi,1,0 sh -c "$layoutCmd"; }
  # HOOK: its event changes the layout; a run by hand after it says nothing else
  changed() { [ "$(hint)" != "$1" ]; }
  settled() { local now; now=$(hint); run; eq "$now" hint || { echo "$t: after $1 a run by hand says $was, not $now" >&2; exit 1; }; }
  stale() { sleep 1; eq "$2" hint || { echo "$t: $1 laid out all the same ($was): the check sees nothing" >&2; exit 1; }; } # sleep: a hook's run would have ended
  all="client-attached client-resized client-session-changed window-linked window-unlinked"
  hooked() { { th show-hooks -g; th show-hooks -gw; } | sed -n 's/\[14\] .*//p' | sort | tr '\n' ' '; }
  eq "$all " hooked || { echo "$t: the layout's hooks are $was" >&2; exit 1; }
  # arm HOOK...: those hooks of the layout's alone, their lines as BAR_ON has them
  arm() {
    local h
    for h in $all; do th set-hook -gu "${h}[14]"; done
    for h; do grep -F "set-hook -g '${h}[14]'" "$BAR_ON" >"$TMPDIR/arm.conf"; th source-file "$TMPDIR/arm.conf"; done
  }
  attach="exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $hi attach -t main"
  width() { th list-clients -F '#{client_width}'; }
  here() { th list-clients -F '#{client_session}'; }
  # Each hook: its state made with no hook armed (prep_), its event (ev_) from the hint before to the one after, and back (back_)
  prep_window_linked() { :; }; ev_window_linked() { th new-window -d -t main:4 -n "$long" /bin/sh; }; back_window_linked() { th kill-window -t main:4; }
  prep_window_unlinked() { th new-window -d -t main:4 -n "$long" /bin/sh; }; ev_window_unlinked() { th kill-window -t main:4; }; back_window_unlinked() { :; }
  prep_window_renamed() { :; }; ev_window_renamed() { th rename-window -t main:2 "$long"; }; back_window_renamed() { th rename-window -t main:2 b; }
  prep_pane_title_changed() { :; }; ev_pane_title_changed() { th select-pane -t main:3 -T "busy|$long|1 x"; }; back_pane_title_changed() { th select-pane -t main:3 -T "busy|v|1 x"; }
  prep_client_resized() { :; }
  ev_client_resized() { "$t" -S "$ho" resize-window -t lab -x 100; await "a client of 100 columns" 5 eq 100 width; }
  back_client_resized() { "$t" -S "$ho" resize-window -t lab -x 120; await "a client of 120 columns" 5 eq 120 width; }
  # a tab added while the client is on another session, whose layout then is nobody's
  prep_client_session_changed() {
    th new-session -d -s other /bin/sh; th switch-client -c "$(th list-clients -F '#{client_name}')" -t other; await "the other session" 5 eq other here
    th new-window -d -t main:4 -n "$long" /bin/sh
  }
  ev_client_session_changed() { th switch-client -c "$(th list-clients -F '#{client_name}')" -t main; await "main again" 5 eq main here; }
  back_client_session_changed() { th kill-session -t other; th kill-window -t main:4; }
  # and while no client is there
  prep_client_attached() {
    th detach-client -s main; await "no client" 5 eq "" here
    th new-window -d -t main:4 -n "$long" /bin/sh
  }
  ev_client_attached() { "$t" -S "$ho" respawn-window -k -t lab "$attach"; await "a client again" 5 eq main here; }
  back_client_attached() { th kill-window -t main:4; }
  # With that hook alone armed, its event lays out: a dead one is seen where another would catch the event too. With all but it, nothing
  # changes: an attach is a session change and a resize too, so there with none.
  hooked_by() {
    local h=$1 f=${1//-/_} others="" x before
    for x in $all; do [ "$x" = "$h" ] || others="$others $x"; done
    [ "$h" != client-attached ] || others=""
    for x in "$h" without; do
      arm; run; "prep_$f"; run; before=$(hint)
      if [ "$x" = without ]; then
        # shellcheck disable=SC2086 # hook names, split on purpose
        arm $others; "ev_$f"; stale "without $h, its event" "$before"
      else
        arm "$h"; "ev_$f"; await "the layout after $h alone" 5 changed "$before"; settled "$h"
      fi
      arm; "back_$f"; run
    done
  }
  run
  hooked_by window-linked
  hooked_by window-unlinked
  hooked_by client-resized
  hooked_by client-session-changed
  hooked_by client-attached
  # session-window-changed (scrollHook): the current tab's line comes into view
  th set-hook -gu 'session-window-changed[11]'; before=$(hint)
  grep -F "set-hook -g 'session-window-changed[11]'" "$BAR_ON" >"$TMPDIR/arm.conf"; th source-file "$TMPDIR/arm.conf"
  gcur() { th show -qv -t main @daneel_gcur; }
  th select-window -t main:2; await "a layout for the tab now current" 5 eq "$(th display -p -t main:2 '#{window_id}')" gcur
  # the ctx chip is 11 columns, and the name gives them up: the pill is as wide with it as without
  chip() { th display -p -t main:2 '#{T:window-status-current-format}' | sed 's/#\[[^]]*\]//g' | LC_ALL=C.UTF-8 wc -m; }
  th set -w -t main:2 @daneel_gcell 40; th set -w -t main:2 @daneel_gn 20; th set -p -t main:2 @claude busy; bare=$(chip)
  for pct in 5 100; do
    th set -p -t main:2 @claude_ctx "$pct"
    [ "$(chip)" = "$bare" ] || { echo "$t: the pill with ctx $pct is $(chip) columns, without it $bare" >&2; exit 1; }
  done
  th set -pu -t main:2 @claude; th set -pu -t main:2 @claude_ctx
  # all five, and the undo leaves none
  arm; th source-file "$BAR_ON"; eq "$all " hooked || { echo "$t: the layout's hooks, loaded again: $was" >&2; exit 1; }
  th source-file "$BAR_OFF"; eq "" hooked || { echo "$t: the undo left the layout's $was" >&2; exit 1; }
  "$t" -S "$ho" kill-server; th kill-server; rm -f "$hi" "$ho"
  # Foreign text at a parser, rule 1: every string that tmux expands and then parses, by itself or by sh (run-shell, run-shell -C, if-shell
  # without -F, a menu item's command, a prompt's template with -F, confirm-before's command string, a pipe of copy mode, keys that send-keys -F
  # types into a pane, #() inside any argument a command expands and inside a drawn option, a hook however it is set (set-hook, set-option
  # into a hook's name, -F, a monitor hook of set-hook -B, which is expanded when it fires), and the options that hold commands), lets out only
  # values on a list: tmux's ids, indices, sizes, client names and times; Daneel's own, by name with a reason, and what is put into one of
  # those is held to the same; #{q/s:…} over a name, standing bare, for one parser; or ## that the next command expands where it draws or
  # compares. A set -F into an option that is expanded again (tmux's formats as the server holds them, and every name that #{E:} or #{T:} reads
  # in the server's own texts) is held the same way. A variable the list does not name fails, and so does an entry of Daneel's own that nothing
  # uses, and a command name that tmux's list-commands does not have. Read from what the server holds (list-keys, show-hooks of every scope,
  # the options), so what tmux understood: list-keys prints \; between commands (a prototype that read it as a word saw half), and the same
  # \; for an argument that is a lone ; (arguments.c args_escape), so what follows it is read as a command and fails as an unknown one; #W, #T,
  # #S are values. A key as a fresh server has it is tmux's own and only told. The floor: the loaded bar gave 1351 tmux strings and 407 sh
  # ones on 3.8a (2026-12-25).
  # Judged from tmux 3.8a's cmd-*.c, command by command: expanded and then parsed or run, so walked: run-shell, if-shell, display-menu,
  # command-prompt -F, confirm-before (a string; a { } block is not expanded), set-hook -F and set -F into a hook, set-hook -B, pipe-pane,
  # source-file -F, send-keys -X copy-pipe/pipe, send-keys -F. Parsed without expanding: bind-key, if-shell's commands, set-hook and set
  # into a hook,
  # choose-tree/-client/-buffer, switch-mode and display-panes templates (%% put in, then parsed), command-alias. Given to sh as they are,
  # not expanded: new-window, new-session, new-pane, split-window, respawn-pane, respawn-window, display-popup, detach-client -E, and
  # default-command, default-shell, copy-command, editor, lock-command. Expanded and only drawn, compared or used as a name or path (a #() in
  # them still runs): display-message, rename-*, select-pane -T, the -F, -f and -T of every command, find-window's match, menu names and
  # positions, refresh-client -B, wait-for, load-buffer, save-buffer, server-access, attach-session -c and the like. Expanded nowhere: a
  # target (cmd-find.c), set-buffer's data, keys of send-keys without -F, set-option's value without -F (but a #() in a value of an option
  # that is drawn runs there).
  # Not seen: a script's own text, `%%` in a tree's or a prompt's template, command-prompt -I, a set without -F of a format into an option
  # that a command reads through #{E:} later, and whether an entry of tmux's own on the list is right.
  foreignAwk=$(cat <<'AWK'
# Rule 1 of the foreign-text guard: every string that tmux expands and then parses (by tmux or sh) lets out only values on the list.
# Input: records split by \036, fields by \037: `key LINE` (a line of list-keys), `hook LINE SCOPE` (of show-hooks), `mon NAME` (a monitor
# hook, of show-hooks -B), `opt NAME VALUE`.
# -v cmds=FILE: tmux list-commands (which flags take an argument, and the aliases). -v floor=N: fewer strings read than N fails.
# -v unused=1: an entry of the list that nothing used fails too (the loaded bar's run; not the small configuration's).
# bar.nix's guard around a program, exactly: what it runs ("$0" the program, "$@" a call's words), its message ($? its one variable) and
# the program are a path and words each
function guarded(v,   r, m, p) {
  if (v !~ /^\/bin\/sh -c '\{ .* ; \} >\/dev\/null 2>&1 \|\| PATH=[A-Za-z0-9_\/.+-]+:\$PATH tmux display-message -d [0-9]+ "[^"]*" >\/dev\/null 2>&1 ; exit 0' [^ ]+$/) return 0
  r = v; sub(/^\/bin\/sh -c '\{ /, "", r); sub(/ ; \} >\/dev\/null 2>&1 \|\| .*$/, "", r)
  m = v; sub(/^.* display-message -d [0-9]+ "/, "", m); sub(/" >\/dev\/null 2>&1 ; exit 0' [^ ]+$/, "", m)
  p = v; sub(/^.*exit 0' /, "", p)
  gsub(/"\$[0@]"/, "", r); gsub(/\(\$\?\)/, "", m)
  return r !~ /[^A-Za-z0-9 _\/.,:=@%+-]/ && m !~ /[^A-Za-z0-9 _\/.,:=@%+-]/ && p !~ /[^A-Za-z0-9 _\/.,:=@%+-]/
}
BEGIN {
  while ((getline l < cmds) > 0) {
    # list-commands prints some usages as `[-O order][-t target-session]`
    gsub(/\]\[/, "] [", l)
    n = split(l, w, " "); name = w[1]; i = 2
    if (w[2] ~ /^\(.*\)$/) { ALIAS[substr(w[2], 2, length(w[2]) - 2)] = name; i = 3 }
    ARGF[name] = ""
    for (; i <= n; i++) {
      if (w[i] ~ /^\[-[A-Za-z0-9]+\]$/) continue
      if (w[i] ~ /^\[-[A-Za-z0-9]$/) ARGF[name] = ARGF[name] substr(w[i], 3, 1)
    }
  }
  close(cmds)
  RS = "\036"; FS = "\037"
  # What tmux itself makes, which nobody else chooses: ids, indices, sizes, a client's tty path, process ids, times, flags of 0 and 1.
  split("client_name client_pid client_width client_height client_created pid start_time session_id window_id pane_id window_index pane_index " \
    "active_window_index session_windows window_panes window_width window_height pane_width pane_height pane_pid popup_width popup_mouse_x popup_mouse_y popup_mouse_top popup_mouse_centre_x pane_tty mouse_x mouse_y mouse_status_line " \
    "hook_client hook_window hook_pane hook_session popup_height window_start_flag window_end_flag window_active pane_active pane_dead " \
    "client_picture", a, " ")
  for (k in a) ALLOW[a[k]] = "tmux's own"
  # Daneel's own, each set by this configuration or its program to what the reason says (bar.nix, drag.nix, select.nix, pane.nix).
  ALLOW["DANEEL_TAB"] = "a window id: the press sets it from #{window_id}"
  ALLOW["DANEEL_SEL"] = "client names and window ids: daneel select's records"
  ALLOW["DANEEL_ESC"] = "1, 0 or unset: daneel select's mark whose Escape it is, constants (select.rs, select.nix)"
  ALLOW["DANEEL_PANEL_W"] = ALLOW["DANEEL_PANEL_H"] = "a number: the service writes panel.size's integers (bar.rs)"
  ALLOW["DND_*"] = "the drag's: ids, indices, client names, and a range's name only under a full match (drag.nix)"
  # …but these four hold what a range or the layout's option says, as it is: compared, or taken under a full match
  RAW["DND_M"] = RAW["DND_GN"] = RAW["DND_GZ"] = RAW["DND_AF"] = 1
  ALLOW["DANEEL_SWAP"] = "a pane id: the pane menu's Swap with… sets it (pane.nix)"
  ALLOW["DPD_*"] = "the pane drag's: pane ids, client names, zones (drag.nix)"
  ALLOW["@daneel_drag_finish"] = "Daneel's own commands, run by run-shell -C at a drop's end: walked as an option"
  ALLOW["@daneel_tab_hidden"] = ALLOW["@daneel_ghead"] = "this configuration's own formats (bar.nix), copied as they are into DANEEL_HV_TABH and DANEEL_HV_HEAD, which draw them (hover.nix)"
  # (a name's wildcard is cut at its first _: DANEEL_HV_C is looked up as DANEEL_*, so the hover's are named one by one)
  ALLOW["DANEEL_HV_C"] = "a client name: the hover sets it from #{client_name} (hover.nix)"
  PROG["@daneel_rows"] = PROG["@daneel_select_cmd"] = PROG["@daneel_group_cmd"] = PROG["@daneel_barmenu_cmd"] = PROG["@daneel_open_cmd"] = PROG["@daneel_menu_cmd"] = 1
  for (k in PROG) ALLOW[k] = "Daneel's program and its words, set by this configuration (checked: a path and words, nothing that sh reads)"
  PROG["@daneel_save"] = PROG["@daneel_away"] = 1
  # the layout, the save and the away note: a program and words inside this configuration's guard (bar.nix `guarded`), the form checked (END)
  ALLOW["@daneel_rows"] = ALLOW["@daneel_save"] = ALLOW["@daneel_away"] = "Daneel's program and its words in bar.nix's guard, set by this configuration (checked: the guard's form, and a path and words inside it)"
  # options that hold commands: run by run-shell -C, or put in a menu by `daneel menu` (expanded, then parsed)
  CMDOPT["@daneel_drag_finish"] = CMDOPT["@daneel_esc_on"] = CMDOPT["@daneel_panel_cmd"] = CMDOPT["@daneel_palette_cmd"] = 1
  # options run only as run-shell -C "#{@name}" alone: the value goes in unexpanded and is parsed (format.c format_replace expands a value
  # only under E:; measured on 3.8a: @x = 'set-environment -g Z "#{@y}" ; set-environment -gF ZF "#{@y}"' run so gave Z=#{@y}, ZF=hello),
  # so walked as a command list, as a key's block is
  RUNOPT["@daneel_hv_bind"] = RUNOPT["@daneel_hv_unbind"] = 1
  split("D pane_id F window_flags H host h host_short I window_index P pane_index S session_name T pane_title W window_name", s, " ")
  for (k = 1; k < length(s); k += 2) SHORT[s[k]] = s[k + 1]
  # options expanded again where they are drawn: tmux's own drawn formats, in case a configuration sets one to plain text; the rest is read
  # from the server (END)
  split("status-left status-right status-format window-status-format window-status-current-format pane-border-format", s, " ")
  for (k in s) FMTOPT[s[k]] = 1
  # take what they are given as it is: a key, data, a command given to sh unexpanded (detach-client -E)
  RAWCMD["bind-key"] = RAWCMD["unbind-key"] = RAWCMD["set-buffer"] = RAWCMD["detach-client"] = 1
  bad = 0
}
{ sub(/\n$/, "") }
$1 == "opt" { OPT[$2] = $3; NOPT++; ORD[NOPT] = $2; next }
$1 == "stock" { x = $2; gsub(/ +/, " ", x); STOCK[x] = 1; next }
$1 == "key" { NK++; KEYS[NK] = $2; next }
$1 == "hook" { NH++; HOOKS[NH] = $2; HSC[NH] = $3; next }
$1 == "mon" { MON[$2] = 1; next }
END {
  # hooks by their names: a set-option into one sets the hook; a monitor hook is an option too
  for (k = 1; k <= NH; k++) { x = HOOKS[k]; sub(/[ [].*$/, "", x); HOOKNAME[x] = 1 }
  for (x in MON) HOOKNAME[x] = 1
  # the configuration's command aliases: a string parsed later may use one
  for (o in OPT) if (o ~ /^command-alias\[/ && (c = index(OPT[o], "=")) > 1) UALIAS[substr(OPT[o], 1, c - 1)] = substr(OPT[o], c + 1)
  # options expanded again: tmux's own whose value is a format, and every name that #{E:} or #{T:} reads in what the server holds
  for (o in OPT) {
    if (o !~ /^@/ && OPT[o] ~ /#[{[(DFHhIPSTW]/) { x = o; sub(/\[.*$/, "", x); FMTOPT[x] = 1 }
    fmtReads(OPT[o])
  }
  for (k = 1; k <= NK; k++) fmtReads(KEYS[k])
  for (k = 1; k <= NH; k++) fmtReads(HOOKS[k])
  for (k = 1; k <= NK; k++) {
    # one of tmux's own, as a fresh server has it: told, but not this configuration's to fail on
    x = KEYS[k]; gsub(/ +/, " ", x); soft = (x in STOCK)
    n = tok(KEYS[k], T)
    # bind-key [-nr] [-T table] [-N note] key command…
    i = 2; tb = ""
    while (i <= n && TV[T[i]] ~ /^-/) { if (TV[T[i]] ~ /[TN]$/) { if (TV[T[i]] ~ /T$/) tb = TV[T[i + 1]]; i++ }; i++ }
    origin = "key " tb " " TV[T[i]]
    walkToks(T, i + 1, n, "", origin)
    freeToks(T, n)
  }
  soft = 0
  for (k = 1; k <= NH; k++) {
    n = tok(HOOKS[k], T); o = TV[T[1]]; x = "hook " HSC[k] o
    # a hook of tmux's holds commands, a user's hook (@name) a string: parsed when it fires, and a monitor's expanded first (hooks.c hooks_parse)
    if (n >= 2) { if (o !~ /^@/) walkToks(T, 2, n, "", x); else if (o in MON) tmuxPlace(TV[T[2]], "", x " (a monitor hook)"); else walkArg(T[2], "", x) }
    freeToks(T, n)
  }
  for (k = 1; k <= NOPT; k++) {
    o = ORD[k]
    if (o in CMDOPT) tmuxPlace(OPT[o], "", "option " o)
    if (o in RUNOPT) { NT++; walkList(OPT[o], "", "option " o) }
    if (o ~ /^command-alias\[/) { x = OPT[o]; sub(/^[^=]*=/, "", x); walkList(x, "", "option " o) }
    jobs(OPT[o], "option " o)
    if (o in PROG && OPT[o] ~ /[^A-Za-z0-9 _\/.,:=@%+-]/ && !guarded(OPT[o])) problem("option " o, "a program's option holds more than a path and words: " OPT[o])
  }
  printf "read: %d tmux, %d sh, %d menu items, %d prompts; %d unsafe in tmux's own keys, left as they are\n", NT, NS, NI, NP, NSTOCK
  total = NT + NS
  if (total < floor) { printf "fewer strings read than the floor: %d < %d\n", total, floor; bad = 1 }
  if (unused) for (k in ALLOW) if (!(k in USED) && ALLOW[k] != "tmux's own") { printf "an entry of the list that nothing uses: %s\n", k; bad = 1 }
  exit bad
}
function problem(origin, what) { if (soft) { printf "STOCK\t%s\t%s\n", origin, what; NSTOCK++; return }; printf "UNSAFE\t%s\t%s\n", origin, what; bad = 1 }
# ---- tokens of tmux's command syntax: TY[id] W word, B block, S separator; TV[id] its value (a word unquoted, a block's inner text)
function tok(s, T,    n, i, c, L, v, q, d, j, any) {
  n = 0; i = 1; L = length(s)
  while (i <= L) {
    c = substr(s, i, 1)
    if (c == " " || c == "\t" || c == "\n") { i++; continue }
    if (c == ";") { T[++n] = newTok("S", ";"); i++; continue }
    if (c == "}") { i++; continue }
    if (c == "\\" && substr(s, i + 1, 1) == ";" && (i + 2 > L || substr(s, i + 2, 1) ~ /[ \t\n]/)) { T[++n] = newTok("S", ";"); i += 2; continue }
    if (c == "{") {
      d = 1; j = i + 1; q = 0
      while (j <= L && d > 0) {
        c = substr(s, j, 1)
        if (q == 1) { if (c == "'") q = 0 }
        else if (q == 2) { if (c == "\\") j++; else if (c == "\"") q = 0 }
        else if (c == "'") q = 1
        else if (c == "\"") q = 2
        else if (c == "\\") j++
        else if (c == "{") d++
        else if (c == "}") d--
        j++
      }
      T[++n] = newTok("B", substr(s, i + 1, j - i - 2)); i = j; continue
    }
    v = ""; any = 0
    while (i <= L) {
      c = substr(s, i, 1)
      if (c == " " || c == "\t" || c == "\n" || c == ";") break
      if (c == "}" ) break
      any = 1
      if (c == "'") { j = index(substr(s, i + 1), "'"); if (!j) j = L - i + 1; v = v substr(s, i + 1, j - 1); i += j + 1; continue }
      if (c == "\"") {
        i++
        while (i <= L) {
          c = substr(s, i, 1)
          if (c == "\\") { c = substr(s, i + 1, 1); if (c ~ /[0-7uU]/) unread(s, i); v = v (c == "n" ? "\n" : c); i += 2; continue }
          if (c == "\"") { i++; break }
          if (c == "$") unread(s, i)
          v = v c; i++
        }
        continue
      }
      if (c == "\\") { if (substr(s, i + 1, 1) ~ /[0-7uU]/) unread(s, i); v = v substr(s, i + 1, 1); i += 2; continue }
      if (c == "$") unread(s, i)
      if (c == "#" && substr(s, i + 1, 1) == "{") { j = fmtEnd(s, i + 1); v = v substr(s, i, j - i + 1); i = j + 1; continue }
      v = v c; i++
    }
    if (any) T[++n] = newTok("W", v)
  }
  return n
}
# what tmux puts in while it parses, after the expansion: a variable of its environment, and a character by its number (a # too)
function unread(s, i,    m) { if (ORG != "" && match(substr(s, i, 40), /^(\$[A-Za-z_{][A-Za-z0-9_]*|\\[0-7uU][0-9A-Fa-f]*)/, m)) problem(ORG, "text that the parser itself puts in: " m[1]) }
function newTok(ty, v) { NTOK++; TY[NTOK] = ty; TV[NTOK] = v; return NTOK }
function freeToks(T, n,    k) { for (k = 1; k <= n; k++) { delete TY[T[k]]; delete TV[T[k]] }; delete T }
# ---- commands
function walkList(s, narrow, origin,    T, n) { ORG = origin; n = tok(s, T); ORG = ""; walkToks(T, 1, n, narrow, origin); freeToks(T, n) }
function walkToks(T, a, b, narrow, origin,    i, j) {
  i = a
  while (i <= b) {
    j = i
    while (j <= b && TY[T[j]] != "S") j++
    if (j > i) walkCmd(T, i, j - 1, narrow, origin)
    i = j + 1
  }
}
function walkCmd(T, a, b, narrow, origin,    name, spec, F, P, H, np, i, v, c, k, ch, nm, x, U, n) {
  name = TV[T[a]]
  # a value of the list where a name stands (run-shell -C "#{@daneel_drag_finish}"): Daneel's own commands, walked where they are set; only
  # alone: words after it would go to whatever command the value names (audit: a value set to run-shell ran a title)
  if (name == "0") { if (b > a) problem(origin, "a value of the list stands for a command and has words after it"); return }
  # a user alias comes before tmux's own name (cmd-parse.y; measured on 3.8a: command-alias select-layout=display-message made
  # select-layout -p print)
  if (name in UALIAS && ALDEPTH < 8) {
    n = tok(UALIAS[name], U); x = n; for (i = a + 1; i <= b; i++) U[++n] = T[i]
    ALDEPTH++; walkToks(U, 1, n, narrow, origin); ALDEPTH--; freeToks(U, x); return
  }
  if (name in ALIAS) name = ALIAS[name]
  else if (!(name in ARGF)) {
    # tmux takes a unique prefix (cmd.c cmd_find); anything else is no command, and fails: what list-keys prints after the \; of a lone ;
    x = ""; for (nm in ARGF) if (index(nm, name) == 1) { if (x != "") { x = ""; break }; x = nm }
    if (x == "") { problem(origin, "a command that tmux's list does not have (a word after a \\; of a lone ; is read as one): " name); return }
    name = x
  }
  spec = ARGF[name]; np = 0
  for (i = a + 1; i <= b; i++) {
    v = TV[T[i]]
    if (np == 0 && TY[T[i]] == "W" && v ~ /^-./) {
      if (v == "--") { np = -1; continue }
      for (c = 2; c <= length(v); c++) {
        ch = substr(v, c, 1)
        if (index(spec, ch)) { F[ch] = (c < length(v)) ? substr(v, c + 1) : TV[T[++i]]; break }
        F[ch] = 1
      }
      continue
    }
    if (np < 0) np = 0
    P[++np] = T[i]
  }
  # what most commands do with an argument is to expand it, and a value that q/s brought there whole is read as a format: its #(…) runs from a
  # key (measured on 3.8a: rename-window). These take it as it is; what sh gets is looked at below.
  if (!(name == "set-buffer" || (name ~ /^set-(option|window-option|environment)$/ && !("F" in F)))) {
    for (ch in F) if (index(F[ch], "\001")) problem(origin, "a quoted value that " name " -" ch " expands again")
    if (name !~ /^(send-keys|new-window|new-session|new-pane|split-window|respawn-pane|respawn-window|display-popup)$/)
      for (k = 1; k <= np; k++) if (index(TV[P[k]], "\001")) problem(origin, "a quoted value that " name " expands again: " TV[P[k]])
  }
  # H[k]: a positional walked below as a command or a place, or taken as it is
  if (name == "if-shell") {
    if ("F" in F) { if (np >= 2) walkArg(P[2], narrow narrowOf(TV[P[1]]), origin) }
    else { shPlace(TV[P[1]], narrow, origin); H[1] = 1; if (np >= 2) walkArg(P[2], narrow, origin) }
    if (np >= 3) walkArg(P[3], narrow, origin)
    H[2] = H[3] = 1
  } else if (name == "run-shell") {
    if (np >= 1) { if ("C" in F) tmuxPlace(TV[P[1]], narrow, origin); else shPlace(TV[P[1]], narrow, origin); H[1] = 1 }
  } else if (name == "display-menu") {
    k = 1
    while (k <= np) {
      if (TV[P[k]] == "") { k++; continue }
      if (k + 2 <= np) { NI++; tmuxPlace(TV[P[k + 2]], narrow, origin " (item " TV[P[k + 1]] ")"); H[k + 2] = 1 }
      k += 3
    }
  } else if (name == "command-prompt") {
    if (np >= 1) { NP++; if ("F" in F) tmuxPlace(TV[P[np]], narrow, origin); else walkArg(P[np], narrow, origin); H[np] = 1 }
  } else if (name == "confirm-before") {
    # a string is expanded and then parsed (cmd-confirm-before.c: args_make_commands_now(…, 1)); a { } block is taken as it is
    if (np >= 1) { if (TY[P[np]] == "B") walkArg(P[np], narrow, origin); else tmuxPlace(TV[P[np]], narrow, origin); H[np] = 1 }
  } else if (name ~ /^choose-/ || name == "switch-mode" || name == "display-panes") {
    if (np >= 1) { walkArg(P[np], narrow, origin); H[np] = 1 }
  } else if (name == "bind-key") {
    if (np >= 2) { if (np == 2) walkArg(P[2], narrow, origin); else walkCmdOf(P, 2, np, narrow, origin) }
  } else if (name == "set-hook") {
    # -B: the command is kept as a string and expanded when the monitor fires, then parsed (hooks.c hooks_parse); -F expands it once before
    if ("B" in F) { if (np >= 1) { x = TV[P[1]]; if ("F" in F) x = expand(x, narrow, origin); tmuxPlace(x, narrow, origin " (a monitor hook)"); H[1] = 1 } }
    else if (np >= 2) { hookSet(TV[P[1]], P[2], ("F" in F), narrow, origin); H[2] = 1 }
  } else if (name == "pipe-pane") {
    if (np >= 1) { shPlace(TV[P[np]], narrow, origin); H[np] = 1 }
  } else if (name == "send-keys") {
    # copy mode's pipes expand their command (measured on 3.8a: copy-pipe, pipe); -F expands keys, and without -X types them into the pane
    if ("X" in F) { if (np >= 2 && TV[P[1]] ~ /^(copy-)?pipe/) { shPlace(TV[P[2]], narrow, origin); H[2] = 1 } }
    else if ("F" in F) for (k = 1; k <= np; k++) { shPlace(TV[P[k]], narrow, origin " (typed into the pane)"); H[k] = 1 }
    if (!("F" in F)) for (k = 1; k <= np; k++) H[k] = 1
  } else if (name == "source-file") {
    for (k = 1; k <= np; k++) { if ("F" in F) shPlace(TV[P[k]], narrow, origin); H[k] = 1 }
  } else if (name ~ /^(new-window|new-session|new-pane|split-window|respawn-pane|respawn-window|display-popup)$/) {
    # sh runs one argument and does not expand it (measured on 3.8a); several are a program and its arguments
    if (np >= 1) taken(TV[P[1]], origin)
    for (k = 1; k <= np; k++) H[k] = 1
  } else if (name == "detach-client") {
    if ("E" in F) taken(F["E"], origin)
  } else if (name == "set-option" || name == "set-window-option" || name == "set-environment") {
    # what goes into an option that is run, or into a variable the list trusts; the name itself is expanded
    v = TV[P[1]]; sub(/\[.*$/, "", v); ch = v; sub(/_.*$/, "_*", ch)
    if (!("F" in F)) H[2] = 1
    if (np < 2) ;
    else if (name != "set-environment" && v in HOOKNAME) { hookSet(v, P[2], ("F" in F), narrow, origin); H[2] = 1 }
    else if (name != "set-environment" && v in CMDOPT) { tmuxPlace(TV[P[2]], narrow, origin); H[2] = 1 }
    else if (name != "set-environment" && v == "command-alias") {
      # NAME=COMMANDS, parsed by tmux where the name is used (cmd-parse.c), expanded first only by -F
      x = TV[P[2]]; sub(/^[^=]*=/, "", x)
      if ("F" in F) tmuxPlace(x, narrow, origin); else { taken(x, origin); walkList(x, narrow, origin) }
      H[2] = 1
    }
    else if (name != "set-environment" && v ~ /^(copy-command|default-command|default-shell|editor|lock-command)$/) { shPlace(TV[P[2]], narrow, origin); H[2] = 1 }
    else if (v in FMTOPT) {
      # expanded again where it is drawn or read with #{E:} (a window named #(x) ran at the next draw after set -gF status-left "#{window_name}"),
      # so what -F lets in is held as for a parser, and a #() in what is stored runs there
      x = TV[P[2]]
      if ("F" in F) { x = expand(x, narrow, origin " (into " v ", expanded again)"); taken(x, origin " (into " v ")") }
      jobs(x, origin " (into " v ")"); H[2] = 1
    }
    else if (!(v in RAW) && (v in ALLOW || ch in ALLOW)) { taken(TV[P[2]], origin); if ("F" in F) { expand(TV[P[2]], narrow, origin " (into " v ")"); H[2] = 1 } }
  }
  # #(…) in an argument that the command expands: its text is expanded and then run by sh (format.c format_job_get)
  if (!(name in RAWCMD)) {
    for (ch in F) jobs(F[ch], origin)
    for (k = 1; k <= np; k++) if (!(k in H)) jobs(TV[P[k]], origin)
  }
  delete F; delete P; delete H
}
# a command set into a hook: a hook of tmux's parses it when it is set, after -F's expansion; a monitor hook keeps it, expanded when it fires
function hookSet(h, t, f, narrow, origin,    x) {
  sub(/\[.*$/, "", h)
  if (h in MON) { x = TV[t]; if (f) x = expand(x, narrow, origin); tmuxPlace(x, narrow, origin " (a monitor hook)") }
  else if (f) tmuxPlace(TV[t], narrow, origin)
  else walkArg(t, narrow, origin)
}
# the names that #{E:…} and #{T:…} expand once more, in a text of the server
function fmtReads(s,    m) {
  while (match(s, /[{;][ET](;[^:]*)?:([A-Za-z_@][A-Za-z0-9_@-]*)\}/, m)) { FMTOPT[m[2]] = 1; s = substr(s, RSTART + RLENGTH) }
}
# a command given as several words (bind-key's in a block)
function walkCmdOf(P, a, b, narrow, origin,    U, i, n) { n = 0; for (i = a; i <= b; i++) U[++n] = P[i]; walkCmd(U, 1, n, narrow, origin) }
# a command argument: a block, or a string, which is parsed when it runs and not expanded (measured on 3.8a: if-shell's, set-hook's)
function walkArg(t, narrow, origin) { taken(TV[t], origin); walkList(TV[t], narrow, origin) }
# ---- what a condition proves of a variable inside its first branch: a full match of letters and digits, or an equality with a word
function narrowOf(c,    m, A, n, x, y, v, k) {
  if (match(c, /^#\{m\/r:\^[a-z-]*(\[[a-z]+\])?\[0-9\]\+\$,#\{([A-Za-z_@][A-Za-z0-9_]*)\}\}$/, m)) return " " m[2] " "
  # (none|@N) and the layout's machine lines (none|m?@N): letters, an @ and digits only
  if (match(c, /^#\{m\/r:\^\([a-z]+\|(m\?)?@\[0-9\]\+\)\$,#\{([A-Za-z_@][A-Za-z0-9_]*)\}\}$/, m)) return " " m[2] " "
  if (match(c, /^#\{==:#\{([A-Za-z_@][A-Za-z0-9_]*)\},[A-Za-z0-9_-]*\}$/, m)) return " " m[1] " "
  if (match(c, /^#\{(\|\||&&):(.*)\}$/, m)) {
    n = splitTop(m[2], ",", A)
    if (n != 2) return ""
    x = narrowOf(A[1]); y = narrowOf(A[2])
    if (m[1] == "&&") return x y
    v = ""
    n = split(x, A, " "); for (k = 1; k <= n; k++) if (index(y, " " A[k] " ")) v = v " " A[k] " "
    return v
  }
  return ""
}
# ---- places: a string expanded once, then parsed by tmux (its commands walked again) or by sh
function tmuxPlace(s, narrow, origin) { NT++; taken(s, origin); walkList(expand(s, narrow, origin), narrow, origin) }
function shPlace(s, narrow, origin) { NS++; taken(s, origin); expand(s, narrow, origin) }
# q/s holds for one parser: a value it quoted (\001, fmt) that the first one hands on to a second is as it was
function taken(s, origin) { if (index(s, "\001")) problem(origin, "a value quoted for one parser reaches a second: " s) }
# #( in a format that is drawn: its text is expanded and then run by sh
function jobs(s, origin,    i, L, r, d, j, c) {
  L = length(s); i = 1
  while (i <= L) {
    if (substr(s, i, 1) != "#") { i++; continue }
    r = 0; while (substr(s, i + r, 1) == "#") r++
    if (r % 2 == 1 && substr(s, i + r, 1) == "(") {
      d = 1; j = i + r + 1
      while (j <= L && d > 0) { c = substr(s, j, 1); if (c == "(") d++; else if (c == ")") d--; j++ }
      shPlace(substr(s, i + r + 1, j - i - r - 2), "", origin " #()")
      i = j; continue
    }
    i += r
  }
}
# One expansion: every value that comes out is checked; the text is given back with ## as #, for the next parser. q: the quote state of the
# place's own language (tmux's and sh's are alike enough here: '…' with nothing escaped, "…" and bare with \ escaping).
function expand(s, narrow, origin,    out, i, L, c, q, r, n, j, F) {
  out = ""; L = length(s); q = 0; i = 1
  while (i <= L) {
    c = substr(s, i, 1)
    if (c == "#") {
      r = 0; while (substr(s, i + r, 1) == "#") r++
      if (substr(s, i + r, 1) == "[") { out = out substr(s, i, r + 1); i += r + 1; continue }
      out = out substr("################################################################", 1, int(r / 2)); i += r - (r % 2)
      if (r % 2 == 0) continue
      n = substr(s, i + 1, 1)
      if (n == "{") { j = fmtEnd(s, i + 1); out = out fmt(substr(s, i + 2, j - i - 2), q, narrow, origin); i = j + 1; continue }
      # #(…): its text is expanded and then run by sh (format.c format_job_get), in any string tmux expands
      if (n == "(") { j = i + 2; r = 1; while (j <= L && r > 0) { c = substr(s, j, 1); if (c == "(") r++; else if (c == ")") r--; j++ }; shPlace(substr(s, i + 2, j - i - 3), narrow, origin " #()"); i = j; continue }
      if (n in SHORT) { checkName(SHORT[n], narrow, origin, "#" n); out = out "0"; i += 2; continue }
      # measured on 3.8a: #, and #} give the character alone, any other # keeps both (a#'b gives a#'b): '#''(…)' is a #() to what parses it
      out = out (n == "," || n == "}" ? "" : "#") n; i += 2; continue
    }
    if (q == 1) { if (c == "'") q = 0 }
    else if (c == "\\") { out = out c; i++; c = substr(s, i, 1) }
    else if (q == 2) { if (c == "\"") q = 0 }
    else if (c == "'") q = 1
    else if (c == "\"") q = 2
    out = out c; i++
  }
  return out
}
# the end of the #{…} whose { is at i
function fmtEnd(s, i,    d, L, c) {
  d = 0; L = length(s)
  for (; i <= L; i++) {
    c = substr(s, i, 1)
    if (c == "#" && substr(s, i + 1, 1) ~ /[#,}{]/) { if (substr(s, i + 1, 1) == "{") { d++; i++ } else i++; continue }
    if (c == "{") d++
    else if (c == "}") { d--; if (d == 0) return i }
  }
  return L
}
# split s at ch where it stands outside every #{…}
function splitTop(s, ch, A,    n, d, i, L, c, st) {
  n = 0; d = 0; st = 1; L = length(s); delete A
  for (i = 1; i <= L; i++) {
    c = substr(s, i, 1)
    if (c == "#" && substr(s, i + 1, 1) == "{") { d++; i++; continue }
    if (c == "#" && substr(s, i + 1, 1) ~ /[#,}]/) { i++; continue }
    if (c == "}" && d > 0) { d--; continue }
    if (c == ch && d == 0) { A[++n] = substr(s, st, i - st); st = i + 1 }
  }
  A[++n] = substr(s, st)
  return n
}
# the values in a text of a format (a branch, a loop's body, a replacement): each #{…} and #X in it
# What it leaves for a second expansion (##W, #{l:…}) is not followed out of it: told.
function values(s, q, narrow, origin, own,    i, L, j, n, v, w, c, w2) {
  L = length(s)
  w = q
  for (i = 1; i <= L; i++) {
    c = substr(s, i, 1)
    # a branch's own quotes; an option's text (own 0) is drawn, and has it's and the like
    if (own && c != "#") {
      if (q == 1) { if (c == "'") q = 0 }
      else if (c == "\\") i++
      else if (q == 2) { if (c == "\"") q = 0 }
      else if (c == "'") q = 1
      else if (c == "\"") q = 2
    }
    if (c != "#") continue
    n = substr(s, i + 1, 1)
    if (n == "{") {
      j = fmtEnd(s, i + 1); v = fmt(substr(s, i + 2, j - i - 2), q, narrow, origin); i = j
      if (v ~ /#/) problem(origin, "a value read late inside a branch or a loop: " v)
      continue
    }
    if (n == "(") { j = i + 2; w2 = 1; while (j <= L && w2 > 0) { c = substr(s, j, 1); if (c == "(") w2++; else if (c == ")") w2--; j++ }; shPlace(substr(s, i + 2, j - i - 3), narrow, origin " #()"); i = j - 1; continue }
    if (n in SHORT) checkName(SHORT[n], narrow, origin, "#" n)
    if (n == "#") {
      j = i; while (substr(s, j, 1) == "#") j++
      n = substr(s, j, 1)
      if (n == "{" || n == "(" || n in SHORT) problem(origin, "a value read late inside a branch or a loop: " substr(s, i, 30))
      i = j - ((j - i) % 2 ? 2 : 1); continue
    }
    i++
  }
  if (q != w) problem(origin, "a quote that a branch leaves open: " s)
}
# One #{F}: what it gives, checked; returns the text it stands for in the parsed result.
function fmt(F, q, narrow, origin,    A, n, k, c, mods, rest, M, nm, m, sep, P) {
  # a choice whose every value is nothing or "" is a menu's rule that a short room leaves out (bar.nix menu): read as the rule, which takes
  # one word or none and so moves no item; as "0" it was read as an item's name and every item after it went one word along
  if (F ~ /^\?/) {
    n = splitTop(substr(F, 2), ",", A); P = 1
    for (k = 2; k <= n; k++) if (k == n || k % 2 == 0) { values(A[k], q, narrow (k < n ? narrowOf(A[k - 1]) : ""), origin, 1); if (A[k] !~ /^(""|\\"\\")?$/) P = 0 }
    return P ? "\"\"" : "0"
  }
  c = colon(F)
  if (!c) { checkName(F, narrow, origin, "#{" F "}"); return "0" }
  mods = substr(F, 1, c - 1); rest = substr(F, c + 1)
  nm = splitTop(mods, ";", M)
  for (k = 1; k <= nm; k++) {
    m = M[k]
    # a number, a comparison, a length, a time, a colour: no text of anybody's comes out
    if (m ~ /^(==|!=|<=|>=|<|>|\|\||&&|!|m|C|e|n|w|t|c|N)/) return "0"
    # alone and over a name: over a #{…} it quotes nothing, and =, s and E work on what it quoted (measured on 3.8a)
    if (m == "q/s") {
      if (q) problem(origin, "#{q/s:…} inside quotes: #{" F "}")
      if (nm > 1 || rest !~ /^[A-Za-z_@][A-Za-z0-9_@-]*$/) problem(origin, "q/s with another modifier, or over more than a name: #{" F "}")
      return "\001"
    }
    if (m == "l" && nm == 1) return rest
  }
  for (k = 1; k <= nm; k++) {
    m = M[k]
    if (m ~ /^s/) { sep = substr(m, 2, 1); split(substr(m, 3), P, sep); values(P[2], q, narrow, origin); continue }
    # an option's format: its values once (the drag's formats read each other many times over)
    if (m ~ /^[ET]$/) { if (rest in OPT) { if (!((rest, narrow, q, soft) in DONEOPT)) { DONEOPT[rest, narrow, q, soft] = 1; values(OPT[rest], q, narrow, origin " #{" m ":" rest "}") }; return "0" }; continue }
    if (m ~ /^[WSPL](\/.*)?$/) { n = splitTop(rest, ",", A); for (k = 1; k <= n; k++) values(A[k], q, narrow, origin, 1); return "0" }
    if (m ~ /^(=|p|b|d|q|a)/) continue
    problem(origin, "a modifier this check does not know: #{" F "}"); return "0"
  }
  if (rest ~ /#/) values(rest, q, narrow, origin); else checkName(rest, narrow, origin, "#{" F "}")
  return "0"
}
function colon(F,    d, i, L, c) {
  d = 0; L = length(F)
  for (i = 1; i <= L; i++) {
    c = substr(F, i, 1)
    if (c == "#" && substr(F, i + 1, 1) == "{") { d++; i++; continue }
    if (c == "}" && d > 0) { d--; continue }
    if (c == ":" && d == 0) return i
  }
  return 0
}
function checkName(v, narrow, origin, as,    p) {
  if (index(narrow, " " v " ")) return
  if (v in ALLOW) { USED[v] = 1; return }
  if (v in RAW) { problem(origin, "a value held as it came: " as); return }
  p = v; sub(/_.*$/, "_*", p)
  if (p in ALLOW) { USED[p] = 1; return }
  problem(origin, "a value that is not on the list: " as)
}
AWK
)
  # foreignRecords SOCKET STOCK: what a server holds, as the guard's records; STOCK: list-keys of a fresh server
  foreignRecords() {
    local l o sc x
    while IFS= read -r l; do printf 'stock\037%s\036' "$l"; done <<<"$2"
    "$t" -S "$1" list-keys | while IFS= read -r l; do printf 'key\037%s\036' "$l"; done
    # hooks of every scope: the global ones, and what a session, a window or a pane holds of its own
    for sc in -g -gw; do
      "$t" -S "$1" show-hooks "$sc" | while IFS= read -r l; do printf 'hook\037%s\037\036' "$l"; done
      "$t" -S "$1" show-hooks "$sc" -B | while IFS= read -r l; do printf 'mon\037%s\036' "${l%%:*}"; done
    done
    while read -r sc x; do
      "$t" -S "$1" show-hooks "$sc" "$x" </dev/null | while IFS= read -r l; do printf 'hook\037%s\037(%s) \036' "$l" "$x"; done
      "$t" -S "$1" show-hooks -B "$sc" "$x" </dev/null | while IFS= read -r l; do printf 'mon\037%s\036' "${l%%:*}"; done
    done < <("$t" -S "$1" list-sessions -F '-t #{session_id}'; "$t" -S "$1" list-windows -a -F '-wt #{window_id}'; "$t" -S "$1" list-panes -a -F '-pt #{pane_id}')
    # by line, not by a for over words: an array option's name (status-format[0], command-alias[31]) is a glob, and under nullglob it was
    # dropped, so the guard never read one (found 2026-12-25 by a negative of a command alias that it did not see)
    for sc in -g -gw -gs; do
      "$t" -S "$1" show "$sc" | sed -E 's/ .*//' | while IFS= read -r o; do printf 'opt\037%s\037%s\036' "$o" "$("$t" -S "$1" show "$sc" -qv "$o" </dev/null)"; done
    done
  }
  # foreignGuard SOCKET STOCK FLOOR UNUSED: its report on stdout, its verdict as the exit code
  foreignGuard() {
    "$t" -S "$1" list-commands >"$TMPDIR/foreign-cmds"; foreignRecords "$1" "$2" >"$TMPDIR/foreign-records"
    awk -v cmds="$TMPDIR/foreign-cmds" -v floor="$3" -v unused="$4" "$foreignAwk" "$TMPDIR/foreign-records"
  }
  # Foreign text at a parser. A client of its own, and x on its server's PATH: a command short enough for a range's name (tmux cuts one at
  # 15 characters) that leaves a witness file, so a name that sh or tmux parses is seen. The steps that close a menu a click may open:
  # `daneel menu` opens one from its run-shell -b, in its own time.
  fs=$TMPDIR/fs fo=$TMPDIR/fo fw=$TMPDIR/foreign-hit; tf() { "$t" -S "$fs" "$@"; }
  mkdir -p "$TMPDIR/fbin"; printf '#!/bin/sh\ntouch %s\n' "$fw" >"$TMPDIR/fbin/x"; chmod +x "$TMPDIR/fbin/x"
  PATH="$TMPDIR/fbin:$PATH" "$t" -S "$fs" -f /dev/null new-session -d -s main -n one -x 140 -y 27 /bin/sh
  tf set -g default-shell /bin/sh; fstock=$(tf list-keys); tf source-file "$BAR_ON"; tf set -g mouse on
  tf new-window -d -t main -n two /bin/sh
  # rule 1 over the loaded bar, before the tests below bind anything of their own
  foreignGuard "$fs" "$fstock" 1400 1 >"$TMPDIR/foreign-guard" || { echo "$t: foreign text reaches a parser (rule 1):" >&2; grep -v '^STOCK' "$TMPDIR/foreign-guard" >&2; exit 1; }
  grep -q '^read: ' "$TMPDIR/foreign-guard" || { echo "$t: the guard said nothing: $(head -c 300 "$TMPDIR/foreign-guard")" >&2; exit 1; }
  # The guard's negatives, in a configuration of their own: a to m must each be found (a title in a menu's command, one after list-keys'
  # \;, a bare folder, a cut name, a name through s///, in an if inside a menu, with q/h, as a branch of #{?…}, in a #{W:} loop, late but
  # into the next command, #W, under a glob, q/s inside quotes), n to t must pass (q/s bare for sh and for tmux, ids, ## landing in a drawn
  # place, under a full match, a drawn title and label, compared and counted), and a program's option with a ; is told. A to M and Q to T got
  # past the guard's first form: q/s of a value that a second parser gets (A), over a #{…} (B), with a cut (C); a late value in a branch (D);
  # a $ of tmux's environment (E); a character by its number (F); a pipe of copy mode (G); an option that is run (H); a variable the list
  # trusts (I), and one it does not (L); display-panes' template (J); a quote a branch leaves open (K); copy-command (M); an option's format
  # first seen under a full match (P, Q); source-file -F (R); a value quoted for a command that expands it again (S, T). A, B, E to G, M, R, S and T ran x with a text made for each, and H ran it as a command of tmux (measured on 3.8a). N to P
  # must pass. U to Z and u to z got past the second form: #() in a sh place (U) and in an argument that is only expanded (V);
  # confirm-before's string (W); a hook set by set-option (X), by set -F (y), and a monitor hook (Y, and @fgmon as loaded); set -F into a
  # drawn format (Z) and into an option a drawn format reads with #{E:} (u); a lone ";" whose \; hides the rest (v, w); a command alias,
  # parsed by tmux (x); send-keys -F typing a title into the pane (z); and a session's own hook. 3 to 5 got past the third form: words after a
  # value of the list that stands for a command (3, measured running x), a user alias over tmux's own name in a string parsed later (4; a bound command is parsed, alias and all, at bind time), a #' that tmux keeps (5). An audit measured U, V, W, X, Z, v and w
  # running x on 3.8a; the rest are read from its source (hooks.c, cmd-set-option.c, cmd-send-keys.c, cmd-parse.c). 0 to 2 and 6 must pass (confirm-before's block, an index into a drawn format, a #() of our own, a menu's rule that a short room leaves out).
  # The same run is under the floor, and leaves the list unused.
  cat >"$TMPDIR/foreign-neg.conf" <<'NEG'
bind -T fg a display-menu -x 0 -y 0 t t { display-message "#{pane_title}" }
bind -T fg b set -g @a 1 \; run-shell "echo #{pane_title}"
bind -T fg c run-shell "cd #{pane_current_path}"
bind -T fg d run-shell "echo '#{=5:window_name}'"
bind -T fg e run-shell "echo '#{s/a/b/:window_name}'"
bind -T fg f display-menu -x 0 -y 0 t t { if-shell -F 1 { run-shell "echo #{pane_title}" } }
bind -T fg g run-shell "echo #{q/h:pane_title}"
bind -T fg h run-shell "echo #{?pane_active,#{pane_title},x}"
bind -T fg i run-shell "echo #{W:#{window_name} }"
bind -T fg j run-shell -C "run-shell 'echo ##{pane_title}'"
bind -T fg k run-shell "echo #W"
bind -T fg l if-shell -F "#{m:g[0-9]*,#{mouse_status_range}}" { run-shell "echo '#{mouse_status_range}'" }
bind -T fg m run-shell "echo '#{q/s:pane_title}'"
bind -T fg n run-shell "echo #{q/s:pane_title}"
bind -T fg o run-shell -C "set-buffer -- #{q/s:pane_title}"
bind -T fg p run-shell "echo '#{pane_id}' #{window_index} #{client_name}"
bind -T fg q run-shell -C "display-message '##{pane_title}'"
bind -T fg r if-shell -F "#{m/r:^g[0-9]+$,#{mouse_status_range}}" { run-shell "echo '#{mouse_status_range}'" }
bind -T fg s display-menu -T "#{pane_title}" -x 0 -y 0 "#{window_name}" t { display-message "##{pane_title}" }
bind -T fg t if-shell -F "#{==:#{pane_title},x}" { run-shell "echo #{e|+|:#{n:pane_title},1}" }
bind -T fg A run-shell -C "run-shell #{q/s:pane_title}"
bind -T fg B run-shell "echo #{q/s:#{pane_title}}"
bind -T fg C run-shell "echo #{=-2;q/s:pane_title}"
bind -T fg D run-shell -C "run-shell 'echo #{?1,##W,}'"
bind -T fg E run-shell -C 'run-shell "echo $T"'
bind -T fg F run-shell "echo #{a:#{pane_title}}"
bind -T fg G send-keys -X copy-pipe "cat #{pane_title}"
bind -T fg H set -gF @daneel_esc_on "run-shell 'echo #{pane_title}'"
bind -T fg I set-environment -ghF DND_ZZ "#{pane_title}"
bind -T fg J display-panes "run-shell 'echo #{pane_title}'"
bind -T fg K run-shell "echo #{?pane_active,',}#{q/s:pane_title}'"
bind -T fg L run-shell "echo '#{DND_GZ}'"
bind -T fg M set -sF copy-command "cat #{pane_title}"
bind -T fg R source-file -qF "#{pane_title}"
bind -T fg S run-shell -C "rename-window -- #{q/s:pane_title}"
bind -T fg T run-shell -C "new-window -n #{q/s:pane_title}"
bind -T fg N run-shell "echo '#{?#{m/r:^(none|@[0-9]+)$,#{DND_GZ}},#{DND_GZ},}'"
bind -T fg O run-shell -C "new-window less #{q/s:pane_title}"
bind -T fg P if-shell -F "#{m/r:^g[0-9]+$,#{mouse_status_range}}" { run-shell "echo '#{E:@fgrange}'" }
bind -T fg Q run-shell "echo '#{E:@fgrange}'"
bind -T fg U run-shell "true #(echo #{pane_title})"
bind -T fg V rename-window "#(echo #{pane_title})"
bind -T fg W confirm-before -b "display-message '#{pane_title}'"
bind -T fg X set -g pane-title-changed[9] "run-shell 'echo #{pane_title}'"
bind -T fg Y set-hook -g -B "@fgm:%0:#{pane_title}" "display-message '#{pane_title}'"
bind -T fg Z set -gF status-left "#{window_name}"
bind -T fg u set -gF @fgdrawn "#{pane_title}"
bind -T fg v { if-shell -F 0 ";" "run-shell 'echo #{pane_title}'" }
bind -T fg w { display-menu -x 0 -y 0 ";" k "run-shell 'echo #{pane_title}'" }
bind -T fg x set -g command-alias[30] "fgz=run-shell -C 'run-shell \"echo ##{pane_title}\"'"
bind -T fg y set -gF client-attached[9] "display-message '#{pane_title}'"
bind -T fg z send-keys -F "#{pane_title}" Enter
bind -T fg 3 run-shell -C "#{@daneel_drag_finish} 'echo ##{pane_title}'"
bind -T fg 4 run-shell -C "select-layout 'echo ##{pane_title}'"
bind -T fg 5 run-shell -C "display-message '#''(echo ##{pane_title})'"
bind -T fg 6 run-shell -C "display-menu -x 0 -y 0 t t { display-message ok } #{?#{e|<|:#{client_height},13},,\"\"} u u { display-message ok }"
bind -T fg 0 confirm-before -b { display-message "#{pane_title}" }
bind -T fg 1 set -gF status-left "#{window_index}"
bind -T fg 2 set -g status-left "#(date) #{pane_title}"
set -g status-right "#{E:@fgdrawn}"
set -g command-alias[31] "select-layout=run-shell"
set-hook -g -B "@fgmon:%0:#{pane_title}" "display-message '#{pane_title}'"
set-hook -t main client-attached "run-shell 'echo #{pane_title}'"
set -g @fgrange "#{mouse_status_range}"
set -g @daneel_select_cmd "/bin/true;x"
set -g @daneel_save "/bin/sh -c '{ x; y ; } >/dev/null 2>&1 || PATH=/a:\$PATH tmux display-message -d 1 \"m\" >/dev/null 2>&1 ; exit 0' /p"
set -g @daneel_hv_bind 'run-shell -C "display-message #{pane_title}"'
set -g @daneel_hv_unbind 'set-environment -g FGZ "#{pane_title}"'
NEG
  fn=$TMPDIR/fn; "$t" -S "$fn" -f /dev/null new-session -d -s main /bin/sh; "$t" -S "$fn" set -g default-shell /bin/sh
  nstock=$("$t" -S "$fn" list-keys); "$t" -S "$fn" source-file "$TMPDIR/foreign-neg.conf"
  if foreignGuard "$fn" "$nstock" 0 0 >"$TMPDIR/foreign-neg"; then echo "$t: the guard passed its bad commands" >&2; exit 1; fi
  found=$({ grep '^UNSAFE' "$TMPDIR/foreign-neg" || :; } | cut -f2 | awk '$1 == "key" { print $3 }' | LC_ALL=C sort -u | tr -d '\n')
  grep -qF 'option @daneel_select_cmd	a program' "$TMPDIR/foreign-neg" || { echo "$t: the guard let a program's option with a ; through" >&2; exit 1; }
  grep -qF 'option @daneel_save	a program' "$TMPDIR/foreign-neg" || { echo "$t: the guard let bar.nix's guard with a ; inside through" >&2; exit 1; }
  # the hover's lists are parsed as they are: a title that one of their commands expands is seen, and one that only goes in as text is not
  grep -qF 'UNSAFE	option @daneel_hv_bind	' "$TMPDIR/foreign-neg" || { echo "$t: the guard let a hover list that runs a title through" >&2; exit 1; }
  ! grep -qF 'option @daneel_hv_unbind' "$TMPDIR/foreign-neg" || { echo "$t: the guard expanded a hover list before parsing it" >&2; exit 1; }
  grep -qF 'UNSAFE	hook @fgmon (a monitor hook)	' "$TMPDIR/foreign-neg" || { echo "$t: the guard let a monitor hook that expands a title through" >&2; exit 1; }
  grep -qE '^UNSAFE	hook \(\$[0-9]+\) client-attached' "$TMPDIR/foreign-neg" || { echo "$t: the guard did not read a session's own hook" >&2; exit 1; }
  [ "$found" = 345ABCDEFGHIJKLMQRSTUVWXYZabcdefghijklmuvwxyz ] || { echo "$t: the guard found [$found] of its bad (a to m, u to z, 3 to 5, A to M, Q to Z) and good (n to t, 0 to 2, 6, N to P) commands:" >&2; cat "$TMPDIR/foreign-neg" >&2; exit 1; }
  if foreignGuard "$fn" "$nstock" 1400 0 >"$TMPDIR/foreign-neg"; [ "$(grep -c '^UNSAFE' "$TMPDIR/foreign-neg")" -gt 0 ] && grep -q '^fewer strings read than the floor' "$TMPDIR/foreign-neg"; then :; else echo "$t: the guard's floor let a small configuration through" >&2; exit 1; fi
  grep -q '^an entry of the list that nothing uses' <(foreignGuard "$fn" "$nstock" 0 1 || :) || { echo "$t: the guard did not tell an entry that nothing uses" >&2; exit 1; }
  "$t" -S "$fn" kill-server; rm -f "$fn"
  printf 'set -g status off\nset -g default-shell /bin/sh\n' >"$TMPDIR/fo.conf"
  "$t" -S "$fo" -f "$TMPDIR/fo.conf" new-session -d -s lab -x 140 -y 30 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $fs attach -t main"
  await "a client" 5 not eq "" tf list-clients -F x
  fc=$(tf list-clients -F '#{client_name}')
  fo2() { "$t" -S "$fo" "$@"; }
  onScreen() { fo2 capture-pane -p -t lab | grep -qF -- "$1"; }
  noMenu() { ! onScreen '╭'; }
  # at WORD: fx fy, the column of WORD's second letter on the last line that has it
  at() { local cap line; cap=$(fo2 capture-pane -p -t lab); fy=$(printf '%s\n' "$cap" | { grep -nF -- "$1" || :; } | tail -1 | cut -d: -f1); [ -n "$fy" ] || { echo "$t: no '$1' on the screen to click" >&2; exit 1; }; line=$(printf '%s\n' "$cap" | sed -n "${fy}p"); fx=$(( $(printf '%s' "${line%%"$1"*}" | LC_ALL=C.UTF-8 wc -m) + 2 )); }
  # click WORD BUTTON: a press and its release (SGR: 0 left, 2 right, 16 Ctrl+left)
  click() { at "$1"; fo2 send-keys -t lab -l "$(printf '\033[<%s;%s;%sM\033[<%s;%s;%sm' "$2" "$fx" "$fy" "$2" "$fx" "$fy")"; }
  # after WHAT: what a click started has had its time; no file, and no menu left open for the next click
  after() {
    sleep 0.5 # sleep: a run-shell -b that a click starts has run by then, and nothing says it did not
    [ ! -e "$fw" ] || { echo "$t: $1 ran what the name says" >&2; exit 1; }
    noMenu || fo2 send-keys -t lab Escape
    await "no menu after $1" 3 noMenu
  }
  # hit WHAT: the negative's: the file comes
  hit() {
    await "the file from $1: the check above sees nothing" 5 test -e "$fw"
    sleep 0.5 # sleep: the item as it was runs x twice, and the second one, after the rm, was taken for the next check's (2 of 5 runs)
    rm -f "$fw"; noMenu || fo2 send-keys -t lab Escape; await "no menu after $1" 3 noMenu
  }
  # U5: a clicked range's name is any text a status line draws, and the bar put g0';x;' (it passed the glob g[0-9]*) and h1;x; into shell words.
  # Ranges of their own on the hosts line, where a service draws its chips (DANEEL_HOSTS, while DANEEL_UNTIL is ahead): a left, a Ctrl+ and a
  # right click on g0';x;', a right click on h1;x;, and no file (each made it before, measured on 3.8a).
  tf set-environment -gh DANEEL_UNTIL $(( $(date +%s) + 3600 ))
  # A remote pill's range (remote.rs `o<I>`) the same: its press opens it, Ctrl+click chooses it and its right click opens its menu, each with
  # the range's digits in shell words (B2: the right click's `menu remote`, the selection's Ctrl+click).
  tf set-environment -gh DANEEL_HOSTS "#[range=user|g0';x;']GGG#[norange] #[range=user|h1;x;]HHH#[norange] #[range=user|o0';x;']OOO#[norange]"
  # drawn at once: a status line is drawn again at status-interval or an event, and the first draw of the attach may be before the variables
  drawnNow() { tf refresh-client -S -t "$fc"; onScreen "$1"; }
  await "the three ranges on the hosts line" 10 drawnNow 'GGG HHH OOO'
  click GGG 0; after "a left click on the range g0';x;'"
  click GGG 16; after "a Ctrl+click on the range g0';x;'"
  click GGG 2; after "a right click on the range g0';x;'"
  click HHH 2; after "a right click on the range h1;x;"
  click OOO 0; after "a left click on the range o0';x;'"
  click OOO 16; after "a Ctrl+click on the range o0';x;'"
  click OOO 2; after "a right click on the range o0';x;'"
  # its negative: the same bindings with the globs of before (and the host's @N bare) make the file, by the same clicks
  # (and the drag table's MouseUp1Status: B4 opens a remote pill's view on release, drag.nix `remoteOr`, its full match in that table's line)
  grep -E '^bind (-n|-T [^ ]+) (C-)?Mouse(Down1|Up1|Up3)Status ' "$BAR_ON" | sed -E "s|#\{m/r:\^([gho])\[0-9\]\+\\\$,|#{m:\1[0-9]*,|g; s|'@#\{s/\^h//:mouse_status_range\}'|@#{s/^h//:mouse_status_range}|g" >"$TMPDIR/globs.conf"
  [ "$(grep -oF '#{m:g[0-9]*,' "$TMPDIR/globs.conf" | wc -l)" -ge 3 ] || { echo "$t: the negative put no glob back: $(head -c 300 "$TMPDIR/globs.conf")" >&2; exit 1; }
  [ "$(grep -oF '#{m:o[0-9]*,' "$TMPDIR/globs.conf" | wc -l)" -ge 3 ] || { echo "$t: the negative put no glob back for o: $(grep -oF '#{m:o' "$TMPDIR/globs.conf" | wc -l) of 3" >&2; exit 1; }
  tf source-file "$TMPDIR/globs.conf"
  click GGG 0; hit "a left click with the glob"
  click GGG 16; hit "a Ctrl+click with the glob"
  click GGG 2; hit "a right click with the glob"
  click HHH 2; hit "a right click on h1;x; with the glob and @N bare"
  click OOO 0; hit "a left click on o0';x;' with the glob"
  click OOO 16; hit "a Ctrl+click on o0';x;' with the glob"
  click OOO 2; hit "a right click on o0';x;' with the glob"
  # U4: Copy target id pasted @daneel_target into two commands, and whatever can set that option chooses it. prefix u, Y on a tab whose
  # target says `a" ; run-shell "x`: no file, and the buffer is the target whole (measured on 3.8a: x ran twice before); then a plain one.
  tf set -w -t main:0 @daneel_target 'a" ; run-shell "x'
  copied() { tf send-keys -K -c "$fc" C-b u; await "the tab menu of prefix u" 3 onScreen 'Copy target id'; tf send-keys -K -c "$fc" Y; await "the menu gone after Y" 3 noMenu; }
  copied; after "Copy target id of a target with a quote and a command"
  eq 'a" ; run-shell "x' tf show-buffer || { echo "$t: Copy target id copied [$was], not the target whole" >&2; exit 1; }
  tf set -w -t main:0 @daneel_target 'host-a/12-34/5'; copied
  eq 'host-a/12-34/5' tf show-buffer || { echo "$t: Copy target id of a plain target copied [$was]" >&2; exit 1; }
  [ -z "$(tf show -gqv @daneel_copy)" ] || { echo "$t: Copy target id left its option set" >&2; exit 1; }
  # its negative: the item as it was, the target in its two commands, makes the file by the same keys
  tf set -w -t main:0 @daneel_target 'a" ; run-shell "x'
  printf '%s\n' 'bind U { display-menu -x 0 -y 0 "Copy target id" Y { set-buffer -w -- "#{@daneel_target}" ; display-message -d 1500 "copied: #{@daneel_target}" } }' >"$TMPDIR/copy-before.conf"
  tf source-file "$TMPDIR/copy-before.conf"
  tf send-keys -K -c "$fc" C-b U; await "the item as it was" 3 onScreen 'Copy target id'; tf send-keys -K -c "$fc" Y
  hit "Copy target id as it was"
  tf set -wu -t main:0 @daneel_target
  # A drop on a blank of the bar takes the group that @daneel_gdrop names for that line, and hands it to `daneel group drop` in shell words
  # (drag.nix onBlank): the option saying `';x;'` for every line, the tab two dragged past the last pill makes no file.
  tf run-shell "#{@daneel_rows}"; await "the layout's drop zones" 5 not eq "" tf show -qv -t main @daneel_gdrop
  await "the tab two in the bar" 5 drawnNow ' two'
  hand() { sleep 0.05; } # sleep: a hand's pace between two events (the pre-arm check above has the reason)
  # the press, the lift and the drop lay the bar out again, which writes the option: no layout from here to the end of the two drags
  tf set-environment -gh DANEEL_FRAME 1; tf set -g @daneel_rows true
  dropped() {
    await "the tab two" 5 drawnNow ' two'; tf set -t main @daneel_gdrop " 0=';x;' 1=';x;' 2=';x;' 3=';x;' "; at ' two'
    fo2 send-keys -t lab -l "$(printf '\033[<0;%s;%sM' $((fx + 2)) "$fy")"; hand
    fo2 send-keys -t lab -l "$(printf '\033[<32;%s;%sM' $((fx + 5)) "$fy")"; hand
    fo2 send-keys -t lab -l "$(printf '\033[<32;%s;%sM' 100 "$fy")"; hand
    lifted=$(tf display -p '#{DND_L}|#{DND_GZ}|#{DND_GT}')
    fo2 send-keys -t lab -l "$(printf '\033[<0;%s;%sm' 100 "$fy")"
  }
  dragOver() { ! tf show-environment -gh | grep -q '^DND_S='; }
  dropped; after "a drop on a blank whose line says ';x;'"
  [ "$lifted" = "1|';x;'|" ] || { echo "$t: the drag over the blank was [$lifted]: lifted, the line's word, no group" >&2; exit 1; }
  await "the drag over" 5 dragOver
  # its negative: the glob of before makes the file by the same drag
  { grep -F '^(none|m?@[0-9]+)$' "$BAR_ON" || :; } | sed 's/m\/r:^(none|m?@\[0-9\]+)\$,/m:?*,/g' >"$TMPDIR/zone-before.conf"
  [ "$(grep -cF 'm:?*,#{DND_GZ}' "$TMPDIR/zone-before.conf")" -ge 3 ] || { echo "$t: the negative put no glob back in the drag's bindings" >&2; exit 1; }
  tf source-file "$TMPDIR/zone-before.conf"
  dropped; [ "$lifted" = "1|';x;'|';x;'" ] || { echo "$t: with the glob the drag over the blank was [$lifted]" >&2; exit 1; }
  hit "a drop on a blank with the glob"
  await "the drag over" 5 dragOver
  tf source-file "$BAR_ON"; tf set -g mouse on
  # U6: the side column drew a group's name without q/h, so `#[range=user|g0';x;']CLICKME` drew a range of its own there, which U5's
  # sinks took (measured on 3.8a: with both, a left click ran x). Both tabs in that group, the form with the side column: a left click on
  # the name makes no file, and the range under it is the group's own, g and its ordinal (a middle click of this check's says which). The
  # layout takes such a name for no group, so a plain one is laid out first and the name changes after it, as the bar draws it until the next.
  # DANEEL_FRAME: line 0's #() would lay out again as it is drawn
  tf set-environment -gu DANEEL_HOSTS; tf set-environment -gh DANEEL_FRAME 1
  for w in 0 1; do tf set -w -t "main:$w" @daneel_group plain; done
  tf set-environment -gh DANEEL_BAR_GROUPS side; tf run-shell "#{@daneel_rows}"
  await "the side column" 10 drawnNow '▾ plain'
  for w in 0 1; do tf set -w -t "main:$w" @daneel_group "#[range=user|g0';x;']CLICKME"; done
  await "the side column with the other name" 10 not drawnNow '▾ plain'
  tf bind -n MouseDown2Status run-shell -b "printf '%s' #{q/s:mouse_status_range} >$TMPDIR/frange"
  # the name's first column: two after the ▾
  nameAt() { at '▾ '; fx=$((fx + 1)); }
  press() { fo2 send-keys -t lab -l "$(printf '\033[<%s;%s;%sM\033[<%s;%s;%sm' "$1" "$fx" "$fy" "$1" "$fx" "$fy")"; }
  rm -f "$TMPDIR/frange"; nameAt; press 1
  await "the range under the group's name" 3 test -s "$TMPDIR/frange"
  grep -qxE 'g[0-9]+' "$TMPDIR/frange" || { echo "$t: the group's name draws a range of its own: [$(cat "$TMPDIR/frange")]" >&2; exit 1; }
  # last: on the group's own range a left click folds it, and the layout then takes the name for no group
  nameAt; press 0; after "a left click on the group's name"
  # its negative: the same probe on a text that draws its range (the hosts line, where a service's text is a format) says it
  tf set-environment -gh DANEEL_HOSTS "#[range=user|g0';x;']GGG#[norange]"; await "the range on the hosts line" 10 drawnNow GGG
  rm -f "$TMPDIR/frange"; at GGG; press 1
  await "the probe's range" 3 test -s "$TMPDIR/frange"
  eq "g0';x;'" cat "$TMPDIR/frange" || { echo "$t: the middle click's probe says [$was] on the range g0';x;': it sees nothing" >&2; exit 1; }
  for w in 0 1; do tf set -wu -t "main:$w" @daneel_group; done; tf set-environment -gu DANEEL_BAR_GROUPS
  tf set-environment -gu DANEEL_HOSTS
  fo2 kill-server; tf kill-server; rm -f "$fs" "$fo" "$fw"
  # A right click on a tab that is not the current one: that tab's menu, over the current window (tmux 3.8 shows a menu on its
  # target's window only, and opened none: bar.nix ofTab), and what it does is about that tab, the current one staying. Servers of
  # its own, a window as high as the menu (3.7b opens no menu taller than the terminal, measured).
  ri=$TMPDIR/ri ro=$TMPDIR/ro; tr2() { "$t" -S "$ri" "$@"; }
  tr2 -f /dev/null new-session -d -s main -n one -x 140 -y 27 /bin/sh; tr2 set -g default-shell /bin/sh; tr2 source-file "$BAR_ON"; tr2 set -g mouse on
  for w in three four two five; do tr2 new-window -d -t main -n "$w" /bin/sh; done
  printf 'set -g status off\nset -g default-shell /bin/sh\n' >"$TMPDIR/ro.conf"
  "$t" -S "$ro" -f "$TMPDIR/ro.conf" new-session -d -s lab -x 140 -y 30 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $ri attach -t main"
  await "a client" 5 not eq "" tr2 list-clients -F x
  rc=$(tr2 list-clients -F '#{client_name}')
  ro2() { "$t" -S "$ro" "$@"; }
  # both lines: the hosts line comes after the tabs' and moves them up by one, and a click on the row of before found no tab
  both() { ro2 capture-pane -p -t lab >"$TMPDIR/rcap"; grep -q ' two' "$TMPDIR/rcap" && grep -q 'daneel is not running' "$TMPDIR/rcap"; }
  await "the two lines of the bar" 10 both
  cap=$(ro2 capture-pane -p -t lab); y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "${y}p")
  xt=$(( $(printf '%s' "${line%%" two"*}" | LC_ALL=C.UTF-8 wc -m) + 1 ))
  before=$(tr2 list-windows -t main -F '#W' | tr '\n' ' ')
  ro2 send-keys -t lab -l "$(printf '\033[<2;%s;%sM\033[<2;%s;%sm' $((xt + 2)) "$y" $((xt + 2)) "$y")"
  menu() { cap=$(ro2 capture-pane -p -t lab); printf '%s\n' "$cap" | grep -qE 'two .{1,3} (idle|asks|done|working|error)' && printf '%s\n' "$cap" | grep -q 'Swap right'; }
  await "the menu of a tab that is not the current one, on a right click (at $((xt + 2)),$y)" 3 menu
  tr2 send-keys -K -c "$rc" '>'
  order() { tr2 list-windows -t main -F '#W' | tr '\n' ' '; }
  await "its Swap right, from [$before]" 3 eq "one three four five two " order
  eq one tr2 display -p -t main '#W' || { echo "$t: its Swap right changed the current tab: $was" >&2; exit 1; }
  ro2 kill-server; tr2 kill-server; rm -f "$ri" "$ro"
  # The right presses Daneel binds. tmux's own menus there, as Daneel bound them until 2026-12-25 (menu-stock.conf behind unpressed), had
  # holes, measured on 3.8a: a tab named `cat1 #(touch …)`, Alt+right click, Rename, Enter made the file (-F -I "#W", then rename-window
  # "%%", which expands its argument); Respawn was respawn-window -k (3.8a ends the whole server on a tab of two panes a client looks at);
  # the session menu is a run-shell -C with the sessions' names in its text; the pane menu put #{q:mouse_word} and the line and the link into
  # commands. The whole root table, then the tab's Rename driven.
  hs=$TMPDIR/hs ho=$TMPDIR/ho; th() { "$t" -S "$hs" "$@"; }
  th -f /dev/null new-session -d -s main -n one -x 140 -y 27 /bin/sh
  # the check can fail: tmux's own root table has every one of them
  [ "$(th list-keys -T root | grep -cE "$holes")" -ge 4 ] || { echo "$t: tmux's own right-press menus have none of the holes: the check sees nothing" >&2; exit 1; }
  th set -g default-shell /bin/sh; th source-file "$BAR_ON"; th set -g mouse on
  bad=$(th list-keys -T root | grep -E "$holes" || :)
  [ -z "$bad" ] || { echo "$t: a right press Daneel binds runs a name, a word or a whole tab's respawn: $bad" >&2; exit 1; }
  for k in MouseDown3StatusLeft M-MouseDown3StatusLeft M-MouseDown3Status MouseDown3Pane M-MouseDown3Pane MouseDown3Empty M-MouseDown3Empty; do
    th list-keys -T root | grep -E "^bind-key +-T root +$k " | grep -qF 'set-environment -gu DANEEL_PRESSED' || { echo "$t: $k is not Daneel's press" >&2; exit 1; }
  done
  th rename-window -t main:0 "cat1 ##(touch $TMPDIR/hostile)"
  eq "cat1 #(touch $TMPDIR/hostile)" th display -p -t main:0 '#{window_name}' || { echo "$t: the hostile name is not $was" >&2; exit 1; }
  printf 'set -g status off\nset -g default-shell /bin/sh\n' >"$TMPDIR/ho.conf"
  "$t" -S "$ho" -f "$TMPDIR/ho.conf" new-session -d -s lab -x 140 -y 30 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $hs attach -t main"
  await "a client" 5 not eq "" th list-clients -F x
  hc=$(th list-clients -F '#{client_name}')
  ho2() { "$t" -S "$ho" "$@"; }
  named() { ho2 capture-pane -p -t lab | grep -q 'cat1'; }
  await "the hostile tab in the bar" 10 named
  [ ! -e "$TMPDIR/hostile" ] || { echo "$t: drawing a tab ran what its name says" >&2; exit 1; }
  cap=$(ho2 capture-pane -p -t lab); y=$(printf '%s\n' "$cap" | grep -n 'cat1' | tail -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "${y}p")
  xh=$(( $(printf '%s' "${line%%cat1*}" | LC_ALL=C.UTF-8 wc -m) + 2 ))
  # Alt: the button's 8. The press alone, as a hand holds it: tmux's menu, opened at the press without -O, closes at a release on no item
  # (measured on 3.8a: press and release at once showed no menu, the press alone did)
  ho2 send-keys -t lab -l "$(printf '\033[<10;%s;%sM' "$xh" "$y")"
  tabmenu() { ho2 capture-pane -p -t lab | grep -q 'Rename'; }
  await "the tab menu of an Alt+right click (at $xh,$y)" 3 tabmenu
  th send-keys -K -c "$hc" n
  prompt() { ho2 capture-pane -p -t lab | grep -q '(rename-window)'; }
  await "its Rename's prompt" 3 prompt
  th send-keys -K -c "$hc" Enter
  await "the prompt gone" 3 not prompt
  th refresh-client -S
  sleep 0.5 # sleep: a #() job tmux would have started runs in its own time, and nothing shows it did not
  [ ! -e "$TMPDIR/hostile" ] || { echo "$t: Alt+right click, Rename, Enter ran what the tab's name says" >&2; exit 1; }
  eq "cat1 #(touch $TMPDIR/hostile)" th display -p -t main:0 '#{window_name}' || { echo "$t: Rename, Enter did not keep the name as it was: $was" >&2; exit 1; }
  # its negative: tmux's own tab menu on the same press, the same steps, makes the file
  grep ' M-MouseDown3Status ' "$MENU_STOCK" >"$TMPDIR/stock-tab.conf"; th source-file "$TMPDIR/stock-tab.conf"
  ho2 send-keys -t lab -l "$(printf '\033[<10;%s;%sM' "$xh" "$y")"
  await "tmux's own tab menu of an Alt+right click" 3 tabmenu
  th send-keys -K -c "$hc" n
  await "tmux's own Rename's prompt" 3 prompt
  th send-keys -K -c "$hc" Enter
  await "the file tmux's own Rename makes: the check above sees nothing" 5 test -e "$TMPDIR/hostile"
  ho2 kill-server; th kill-server; rm -f "$hs" "$ho" "$TMPDIR/hostile"
  # bar.rows_max 12 with thirty tabs and the twenty-fifth current: twelve lines of tabs where the server takes thirteen status lines (our
  # patch 0001), four on a stock tmux, which the layout learns from its own `status 13` (the room, @daneel_status_room). The current tab is on
  # the bar on both.
  if [ "$t" = "$SUPPORTED_TMUX" ]; then
    for w in "$SUPPORTED_TMUX 13 12 13" "$STOCK_TMUX 5 4 5"; do
      read -r u room shown status <<<"$w"
      ri=$TMPDIR/ri ro=$TMPDIR/ro; tr_() { "$u" -S "$ri" "$@"; }
      attached="exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $u -u -S $ri attach -t"
      tr_ -f /dev/null new-session -d -s main -n t01 -x 45 -y 30 /bin/sh
      tr_ set -g default-shell /bin/sh
      tr_ set-environment -gh DANEEL_ROWS_MAX 12
      tr_ set-environment -gh DANEEL_FRAME 1
      tr_ source-file "$BAR_ON"
      # nor the hooks': client-attached lays it out before the run below could be the first
      for h in window-linked window-unlinked client-attached client-resized client-session-changed; do tr_ set-hook -gu "${h}[14]"; done
      for n in $(seq -w 2 30); do tr_ new-window -d -t main -n "t$n" /bin/sh; done
      tr_ select-window -t main:t25
      "$u" -S "$ro" -f "$TMPDIR/o.conf" new-session -d -s lab -x 45 -y 30 "$attached main"
      await "a client of $u" 5 not eq "" tr_ list-clients -F x
      # One layout run, this one (no hook, and DANEEL_FRAME, set before the client: line 0's #() starts none). On a stock tmux it is right at
      # once; on ours it asks for another, in the same command list
      [ -z "$(tr_ show -qv -t main @daneel_gshown)" ] || { echo "$t: the layout ran before its first run on $u" >&2; exit 1; }
      tr_ run-shell "#{@daneel_rows}"
      tallIs() { echo "$(tr_ show -qv -t main @daneel_gshown) $(tr_ display -p -t main '#{status}') $(tr_ show -gqv @daneel_status_room)"; }
      [ "$u" != "$STOCK_TMUX" ] || eq "$shown $status $room" tallIs || { echo "$t: the first run on $u: lines of tabs, status, room $was, not $shown $status $room" >&2; exit 1; }
      await "$shown lines of tabs, status $status, room $room ($u)" 10 eq "$shown $status $room" tallIs
      current() { "$u" -S "$ro" capture-pane -p -t lab | grep -qF t25; }
      await "the current tab on the bar ($u)" 5 current
      # and it stays: a later run does not follow again
      tr_ run-shell "#{@daneel_rows}"; tr_ run-shell "#{@daneel_rows}"
      eq "$shown $status $room" tallIs || { echo "$t: after two more runs on $u: $was" >&2; exit 1; }
      await "the current tab still on the bar ($u)" 5 current
      if [ "$u" = "$STOCK_TMUX" ]; then
        # a room of 13 set by hand (or wrong): the status this tmux refuses ends its list, after every other write, a second session's too
        tr_ new-session -d -s two -x 45 -y 30 /bin/sh
        "$u" -S "$ro" new-window -d -t lab "$attached two"
        two() { [ "$(tr_ list-clients -F x | wc -l)" = 2 ]; }
        await "a client of the second session" 5 two
        # laid out at the top (the hook off, so the runs are these); then a tab far down is made current with a room of 13 said
        tr_ set-hook -gu 'session-window-changed[11]'
        tr_ select-window -t main:t01
        tr_ run-shell "#{@daneel_rows}"
        tr_ set -g @daneel_status_room 13
        tr_ select-window -t main:t25
        tr_ set -qu -t main @daneel_gshown
        tr_ run-shell "#{@daneel_rows}"
        eq 1 tr_ show -qv -t two @daneel_gshown || { echo "$t: with a room of 13 on $u the second session's lines were not written: $was" >&2; exit 1; }
        # and the refusal says the room again: the next run holds to it
        eq 5 tr_ show -gqv @daneel_status_room || { echo "$t: a room of 13 stays on $u after a status it refused: $was" >&2; exit 1; }
        tr_ run-shell "#{@daneel_rows}"
        eq "4 5 5" tallIs || { echo "$t: after the room is found again on $u: lines of tabs, status, room $was" >&2; exit 1; }
        await "the current tab on the bar after a status $u refused" 5 current
      else
        # the lines a menu takes off its room
        for n in off on 2 5 6 9 10 13; do
          case $n in off) want=0 ;; on) want=1 ;; *) want=$n ;; esac
          tr_ set -t main status "$n"
          eq "$want" tr_ display -p -t main "$STATUS_LINES" || { echo "$t: a status of $n counts as $was lines for a menu" >&2; exit 1; }
        done
      fi
      "$u" -S "$ro" kill-server; tr_ kill-server; rm -f "$ri" "$ro"
    done
  fi
  # The hover (hover.nix): our tmux binds its three keys and sets its seven hooks; with bar.hover false (DANEEL_HOVER 0) it binds and sets none,
  # and a stock tmux none either; the bar's lines load without a word on each. Negatives: lines whose hover runs whatever bar.hover says bind
  # on ours with it false (the count sees it), and the hover's binds without the unbind before them fail on a stock tmux and say so (what
  # the guard keeps from a person's screen and a deploy's exit code).
  if [ "$t" = "$SUPPORTED_TMUX" ]; then
    hk=$TMPDIR/hk
    hoverKeys() { "$1" -S "$hk" list-keys -T root | grep -cE '^bind-key +-T root +(MouseMoveStatus|MouseMoveStatusDefault|MouseLeaveStatus) .*DANEEL_HV_' || true; }
    hoverHooks() { "$1" -S "$hk" show-hooks -g | grep -c '\[17\]' || true; }
    # the rename's own detach hook (bar.nix renameGone) beside the hover's: the two once shared client-detached[16] and the later took it
    renameHook() { "$1" -S "$hk" show-hooks -g client-detached | grep -c '^client-detached\[16\].*DANEEL_RENAMES' || true; }
    # loadOn TMUX CONF HOVER: a fresh server with DANEEL_HOVER (- unset) and CONF; what loading it said is in $said
    loadOn() {
      "$1" -S "$hk" -f /dev/null new-session -d -s main /bin/sh
      [ "$3" = - ] || "$1" -S "$hk" set-environment -gh DANEEL_HOVER "$3"
      said=$("$1" -S "$hk" source-file "$2" 2>&1) || said="failed: $said"
    }
    for w in "$SUPPORTED_TMUX - 3 7" "$SUPPORTED_TMUX 0 0 0" "$SUPPORTED_TMUX 1 3 7" "$STOCK_TMUX - 0 0"; do
      read -r u hover keys hooks <<<"$w"
      loadOn "$u" "$BAR_ON" "$hover"
      [ -z "$said" ] || { echo "$t: the bar's lines on $u (bar.hover $hover) said: $said" >&2; exit 1; }
      eq "$keys" hoverKeys "$u" || { echo "$t: $was hover keys on $u with bar.hover $hover, not $keys" >&2; exit 1; }
      eq "$hooks" hoverHooks "$u" || { echo "$t: $was hover hooks on $u with bar.hover $hover, not $hooks" >&2; exit 1; }
      eq 1 renameHook "$u" || { echo "$t: the rename's detach hook is gone on $u with bar.hover $hover ($was)" >&2; exit 1; }
      "$u" -S "$hk" kill-server; rm -f "$hk"
    done
    guard=' { run-shell -C "#{@daneel_hv_bind}" } { set-environment -gh DANEEL_HV_ON 0 }'
    grep -cF "$guard" "$BAR_ON" | grep -qx 1 || { echo "$t: the hover's guarded run is not in the bar's lines once" >&2; exit 1; }
    awk -v g="$guard" 'index($0, g) == length($0) - length(g) + 1 { print "run-shell -C \"#{@daneel_hv_bind}\""; next } { print }' "$BAR_ON" >"$TMPDIR/hover-always.conf"
    loadOn "$SUPPORTED_TMUX" "$TMPDIR/hover-always.conf" 0
    eq 3 hoverKeys "$SUPPORTED_TMUX" || { echo "$t: lines that bind the hover whatever bar.hover says bind $was keys with it false: the check above sees nothing" >&2; exit 1; }
    "$SUPPORTED_TMUX" -S "$hk" kill-server; rm -f "$hk"
    sed 's/^\(set -g @daneel_hv_bind { set-environment -gh DANEEL_HV_ON 1 ; \)unbind -q -n MouseLeaveStatus ; /\1/' "$BAR_ON" >"$TMPDIR/unguarded.conf"
    ! cmp -s "$BAR_ON" "$TMPDIR/unguarded.conf" || { echo "$t: the hover's guard is not where this check takes it out" >&2; exit 1; }
    loadOn "$STOCK_TMUX" "$TMPDIR/unguarded.conf" -
    case $said in *"unknown key: MouseMoveStatus"*) ;; *) echo "$t: the hover's binds without their guard loaded on a stock tmux as: $said" >&2; exit 1 ;; esac
    "$STOCK_TMUX" -S "$hk" kill-server; rm -f "$hk"
  fi
  # A layout held between its read and its write while Daneel goes off writes nothing after it (bar_layout.rs `lists`): the status it wrote
  # resized the windows, under hooks of the pane titles that were not all gone. Its tmux waits, for a write, while `hold` is there.
  li=$TMPDIR/li lo=$TMPDIR/lo b=$TMPDIR/between; tl() { "$t" -S "$li" "$@"; }
  mkdir -p "$b"; rm -f "$b/hold" "$b/held" "$b/wrote"
  cat >"$b/tmux" <<EOF
#!/bin/sh
case "\$*" in *set-option*)
  while [ -e "$b/hold" ]; do : >"$b/held"; sleep 0.02; done # sleep: until the undo is in
  "$t" "\$@"; : >"$b/wrote"; exit ;;
esac
exec "$t" "\$@"
EOF
  chmod +x "$b/tmux"
  tl -f /dev/null new-session -d -s main -x 80 -y 10 /bin/sh; tl set -g default-shell /bin/sh
  for _ in $(seq 29); do tl new-window -d -t main /bin/sh; done
  tl split-window -d -t main:0 /bin/sh
  "$t" -S "$lo" -f "$TMPDIR/o.conf" new-session -d -s lab -x 120 -y 30 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $li attach -t main"
  await "the client of the held layout" 5 not eq "" tl list-clients -F x
  tl source-file "$BAR_ON"; tl set-environment -gh DANEEL_FRAME 1; tl run-shell "#{@daneel_rows}"
  # the layout's PATH, inside bar.nix's guard
  rows=$(tl show -gv @daneel_rows); [ "${rows/"{ PATH="/}" != "$rows" ] || { echo "$t: the layout's line has no PATH: $rows" >&2; exit 1; }
  tl set -g @daneel_rows "${rows/"{ PATH="/"{ PATH=$b:"}"
  # the layout's own; the undo takes it back (a session where the bar set lines: the undo is whole), before the held write is let through.
  # That write changes no status here (the same rows): what it would write is the grid's options, `left` below (negative: the undo without
  # its first line, `set -gu @daneel_rows`, is red there)
  before=$(tl show -qv -t main status); [ -n "$before" ] || { echo "$t: the layout gave the session no status: nothing to see" >&2; exit 1; }
  : >"$b/hold"; tl set-environment -gh DANEEL_CELL_MIN 60; tl run-shell -b "#{@daneel_rows}"
  await "a layout at its write" 10 test -e "$b/held"
  # the write is let through in the middle of the undo, after the last line that unsets the grid's options, where the undo waits for it
  sed "/^run-shell -C \"#{S:#{W:.*@daneel_gcol /a run-shell 'rm $b/hold; n=0; while [ ! -e $b/wrote ] \&\& [ \$n -lt 500 ]; do sleep 0.02; n=\$((n+1)); done'" "$BAR_OFF" >"$b/off.conf" # sleep: the undo waits there for the held write
  [ "$(grep -c "rm $b/hold" "$b/off.conf")" = 1 ] || { echo "$t: the wait was not put into the undo" >&2; exit 1; }
  tl source-file "$b/off.conf"
  [ -e "$b/wrote" ] || { echo "$t: the layout did not write during the undo" >&2; exit 1; }
  [ -z "$(tl show -qv -t main status)" ] || { echo "$t: the undo left the session the status the layout gave it: $(tl show -qv -t main status)" >&2; exit 1; }
  left=$({ tl list-windows -t main -F '#{@daneel_gcol}#{@daneel_border}'; for w in $(tl list-windows -t main -F '#{window_id}'); do tl show -wqv -t "$w" pane-border-status; done; } | tr '\n' ' ')
  [ -z "${left// /}" ] || { echo "$t: a layout that read before the undo wrote after it: $left" >&2; exit 1; }
  "$t" -S "$lo" kill-server; tl kill-server; rm -f "$li" "$lo"
  # The title hook's commands come after a `run-shell -C` of theirs has yielded: one that a layout change queued before the undo ran after
  # the undo had restored the windows, and left a title row (seen at load: the status lines shrinking as Daneel went off resize the windows).
  # A hook before it holds the server's own queue, where its commands then wait; the undo removes the hook and restores, and lets them go.
  # Its negative is this scene on a hook that does not ask (the flake's assert holds the asking).
  hi=$TMPDIR/hk; th_() { "$t" -S "$hi" "$@"; }
  rm -f "$b/hold" "$b/held" "$b/ran"
  th_ -f /dev/null new-session -d -s main -x 80 -y 10 /bin/sh; th_ set -g default-shell /bin/sh
  th_ split-window -d -t main:0 /bin/sh
  th_ source-file "$BAR_ON"
  th_ set-hook -g 'window-layout-changed[11]' "run-shell 'while [ -e $b/hold ]; do : >$b/held; sleep 0.02; done'" # sleep: until the undo is in
  th_ set-hook -g 'window-layout-changed[16]' "run-shell ': >$b/ran'"
  : >"$b/hold"; th_ split-window -d -t main:0 /bin/sh
  await "a title hook held before its commands" 10 test -e "$b/held"
  sed "/^run-shell -C \"#{S:#{W:.*set -uw -t #{window_id} @daneel_border/a run-shell 'rm $b/hold; n=0; while [ ! -e $b/ran ] \&\& [ \$n -lt 500 ]; do sleep 0.02; n=\$((n+1)); done'" "$BAR_OFF" >"$b/off-hook.conf" # sleep: the undo waits there for the held hook
  [ "$(grep -c "rm $b/hold" "$b/off-hook.conf")" = 1 ] || { echo "$t: the wait was not put into the undo" >&2; exit 1; }
  th_ source-file "$b/off-hook.conf"
  [ -e "$b/ran" ] || { echo "$t: the held title hook did not run during the undo" >&2; exit 1; }
  left=$({ th_ show -wqv -t main:0 @daneel_border; th_ show -wqv -t main:0 pane-border-status; } | tr '\n' ' ')
  [ -z "${left// /}" ] || { echo "$t: a title hook queued before the undo wrote after it: $left" >&2; exit 1; }
  th_ kill-server; rm -f "$hi"
  # The pane titles without the bar's lines: a new split gets its title row, and their own undo takes it out.
  pa=$TMPDIR/pa; tp_() { "$t" -S "$pa" "$@"; }
  tp_ -f /dev/null new-session -d -s main -x 80 -y 10 /bin/sh; tp_ set -g default-shell /bin/sh
  tp_ source-file "$PANES_ON"
  titleRow() { echo "$(tp_ show -wqv -t main:0 @daneel_border)/$(tp_ show -wqv -t main:0 pane-border-status)"; }
  eq "-/off" titleRow || { echo "$t: the pane titles alone, a window of one pane: $was" >&2; exit 1; }
  tp_ split-window -d -t main:0 /bin/sh
  await "a title row on a new split, the pane titles alone" 10 eq "-/top" titleRow
  tp_ source-file "$PANES_OFF"
  eq "/" titleRow || { echo "$t: the pane titles' own undo left $was" >&2; exit 1; }
  [ -z "$(tp_ show -gqv @daneel_panes)" ] || { echo "$t: the pane titles' own undo left their switch" >&2; exit 1; }
  tp_ kill-server; rm -f "$pa"
  # D3 frame cost: what the tmux server does for one redraw of the bar (refresh-client -S), 30 tabs at 160 columns, a client
  # attached; how it is counted is at `pairs` below. Measured on a laptop: ≈ 11 ms with the formats before the D3 cuts, 7.0 after;
  # board 22's 1.4 and the 5 asked for are not reachable with formats (plan d3-motion, "Frame cost (b)"). Bounded by tmux's own bar in the same place, not in µs: CPU time moves with the machine
  # (2026-12-14, the laptop at load 1: 3.7b 9400 µs, over the 9000 that was the bound; 16 busy cores: 18300) and a full flake
  # check failed on it at load 10.6. Daneel over tmux's own: 3.9, 4.2, 3.4 on 3.7b, 3.8, 3.8a at load 1; 3.8 and 3.8 at load 12.
  declare -A perfPid perfClient perfBest
  # perfStart NAME MODE TABS [tall]: a server with the bar (MODE stock: tmux's own) and a client attached through a server of its own
  perfStart() {
    local name=$1 mode=$2 tabs=$3 tall=${4:-} height=14 c k w sp
    i=$TMPDIR/pi-$name o=$TMPDIR/po-$name; tp() { "$t" -S "$i" "$@"; }
    tp -f /dev/null new-session -d -s main -x 160 -y 12 /bin/sh
    tp set -g default-shell /bin/sh; [ "$mode" = stock ] || tp source-file "$BAR_ON"; tp set -g status-interval 0
    if [ "$mode" = slow ]; then
      # a resting tab six times (its format is short, references to options), the current one three times (strftime blanks past 8191 bytes)
      v=$(tp show -gv window-status-format); for _ in 1 2 3 4 5; do tp setw -ga window-status-format "$v"; done
      v=$(tp show -gv window-status-current-format); tp setw -ga window-status-current-format "$v"; tp setw -ga window-status-current-format "$v"
    fi
    # heavy: the state marks and both ends of a pill expanded once more in each resting tab, drawing nothing
    [ "$mode" != heavy ] || tp setw -ga window-status-format '#{?#{E:@daneel_tab_state}#{E:@daneel_lcap}#{E:@daneel_rcap},,}'
    for _ in $(seq 29); do tp new-window -d -t main /bin/sh; done
    # tall: twelve lines of tabs in a client with room for them, in cells wide enough that sixty tabs take more
    [ "$tall" != tall ] || { height=30; tp set-environment -gh DANEEL_ROWS_MAX 12; tp set-environment -gh DANEEL_CELL_MIN 30; }
    # rtall: bar.rows_max 12 and the room for it, the cells as they are: 30 tabs on 5 lines
    [ "$tall" != rtall ] || { height=30; tp set-environment -gh DANEEL_ROWS_MAX 12; }
    if [[ $mode == remote* ]]; then
      # 40 sessions of another machine in no group (crates/daneel-client/src/remote.rs): its block, on the 7 lines after the tabs' 5, with
      # names to cut and a mark each, as the service pushes them; its lease far ahead
      # remotehidden: 48, the eighth line of them hidden and each one working, so that ▼ reads their states (DANEEL_RMT_UB)
      n=39; [ "$mode" != remotehidden ] || n=47
      rec=""; for k in $(seq 0 $n); do rec="$rec␞$k␟host-b␟100-200␟$k␟␟1"; tp set-environment -gh "DANEEL_RMT_N$k" "remote-$k-session-name"; tp set-environment -gh "DANEEL_RMT_M$k" ' #[fg=#e6c07b]⧗'; [ "$mode" != remotehidden ] || tp set-environment -gh "DANEEL_RMT_U$k" _busy_; done
      tp set-environment -gh DANEEL_UNTIL 9999999999; tp set-environment -gh DANEEL_RMT "$rec"
    fi
    "$t" -S "$o" -f "$TMPDIR/o.conf" new-session -d -s lab -x 160 -y "$height" "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
    await "a client" 5 not eq "" tp list-clients -F x
    c=$(tp list-clients -F '#{client_name}'); [ -n "$c" ] || { echo "$t: no client attached for the frame cost" >&2; exit 1; }
    for _ in $(seq $((tabs - 30))); do tp new-window -d -t main /bin/sh; done
    if [[ $mode == worst* || $mode == split* ]]; then
      # what costs most: the side form, eight groups, none folded, filled pills, a state on three tabs in four, lines hidden at both ends
      # split: and the fourth tab of every four (no state of its active pane) in three panes, an inactive one asking and the other busy: the
      # tab says ask by its window's word (bar.nix wclaudeLines)
      k=0; for w in $(tp list-windows -t main -F '#{window_id}'); do
        k=$((k + 1)); [ $k -le 2 ] || tp set -w -t "$w" @daneel_group "group$((k % 8))"
        case $((k % 4)) in 0) tp set -p -t "$w" @claude ask ;; 1) tp set -p -t "$w" @claude 'done' ;; 2) tp set -p -t "$w" @claude busy ;; esac
        if [[ $mode == split* ]] && [ $((k % 4)) = 3 ]; then
          sp=$(tp split-window -d -P -F '#{pane_id}' -t "$w" /bin/sh); tp set -p -t "$sp" @claude blocked:permission
          sp=$(tp split-window -d -P -F '#{pane_id}' -t "$w" /bin/sh); tp set -p -t "$sp" @claude busy
        fi
      done
      if [[ $mode == split* ]]; then
        [ "$(tp list-windows -t main -F '#{window_panes}#{@daneel_wclaude}' | grep -c '^3ask$')" = 15 ] || { echo "$t: the split form has not 15 tabs of three panes that say ask: $(tp list-windows -t main -F '#{window_panes}#{@daneel_wclaude}' | sort | uniq -c | tr '\n' ' ')" >&2; exit 1; }
      fi
      tp set-environment -gh DANEEL_PILL_STYLE fill
    fi
    # worstheavy: one more walk of the windows with the test a mark makes of each tab's line, drawing nothing: what only a form with hidden
    # lines does. (Both marks once more were 20 % more work, 7.599 times tmux's own: too much to show what the bound sees.)
    [ "$mode" != worstheavy ] && [ "$mode" != splitheavy ] || tp set -ga @daneel_gmarks '#{?#{W:#{?#{e|<|:#{@daneel_gline},#{@daneel_bar_top}},_,}},,}'
    [ "$mode" = stock ] || { tp run-shell "#{@daneel_rows}"; tp set-environment -gh DANEEL_FRAME 1; }
    if [ "$mode" = selected ]; then
      # every other tab chosen by this client: each pill is matched against the records, and the count walks the windows once more
      k=" "; for w in $(tp list-windows -t main -F '#{window_id}' | awk 'NR % 2'); do k="$k$c$w "; done
      tp set-environment -gh DANEEL_SEL "$k"
    fi
    if [ "$tall" = tall ]; then
      # the run above can be the one that tries the room, and then the twelve lines come from the run it asks for, in the background: waited
      # for, or that run writes over the wheel's place set below
      # shellcheck disable=SC2329 # await calls it
      tallNow() { echo "$(tp show -v -t main @daneel_gshown) $(tp display -p -t main '#{status}')"; }
      await "twelve lines of tabs in a status of 13" 10 eq "12 13" tallNow
    fi
    if [[ $mode == worst* || $mode == split* ]]; then
      # the wheel's place in the middle, so that both marks are worked out (the side form has no header: no line has a head)
      tp set -t main @daneel_bar_top 1; for k in $(seq 0 11); do tp set -t main @daneel_l"$k" $((1 + k)); done
      { [ "$(tp show -v -t main @daneel_ghidden_any)" = 1 ] && tp list-windows -t main -F '#{@daneel_gslot}' | grep -q .; } || { echo "$t: the worst case has no group or nothing hidden" >&2; exit 1; }
    fi
    if [ "$tall" = rtall ]; then
      # the layout that tries the room asks for the next one in the background, as above: its lines waited for
      # shellcheck disable=SC2329 # await calls it
      rtallNow() { tp show -v -t main @daneel_gshown; }
      await "the lines of the remote case" 10 eq "$([[ $mode == remote* ]] && echo 12 || echo 5)" rtallNow
      # remoteheavy: the layout's flag ignored, every line walks its windows (the negative of the case's bound)
      [ "$mode" != remoteheavy ] || for k in $(seq 0 11); do tp set -u -t main "@daneel_gr$k"; done
    fi
    perfPid[$name]=$(tp display -p '#{pid}') perfClient[$name]=$c
  }
  perfStop() { local n; for n; do "$t" -S "$TMPDIR/po-$n" kill-server; "$t" -S "$TMPDIR/pi-$n" kill-server; rm -f "$TMPDIR/pi-$n" "$TMPDIR/po-$n"; done; }
  # pairs "LABEL NAME..."...: what the server of each NAME retires for one redraw, in user-space instructions (icount.c, perf_event_open), into
  # perfBest[LABEL.NAME], from nothing. 3 rounds, in each one every group in turn; in a group, 25 frames of its servers, frame by frame in turn;
  # the fewest of the 3 counts. Instructions and not CPU time (/proc's schedstat, until 2026-12-25): that moved with the load by more than the
  # bound's room, the bar over tmux's own 6.31 alone and 6.09 to 7.37 at load 20-30 against a bound of 6.458. What was measured of that way:
  # the groups take turns so that one group's 7 pairs lie across the whole measuring: taken one
  # after the other they fell inside one spell of load, and the bar read 6.44 times tmux's own (a run at load 10, 2026-12-24).
  # Measured in batches of 100 one after the other, /proc's 10 ms ticks were also 100 µs a frame, a tenth of tmux's own: the same bar read 5.5
  # to 6.6 times it. Hence /proc's schedstat, whose first field is the process's time on a CPU in ns.
  # A round's count can read some 6 % high for tmux's own (the first after its server starts, mostly), never low: hence the fewest.
  # frames TMUX SOCKET CLIENT...: 25 frames of each server
  # shellcheck disable=SC2329 # run by icount through export -f
  frames() {
    local t=$1 f i a; shift; a=("$@")
    for ((f = 0; f < 25; f++)); do
      for ((i = 0; i < ${#a[@]}; i += 2)); do
        "$t" -S "${a[i]}" refresh-client -S -t "${a[i + 1]}" || exit 1; sleep 0.01 # sleep: the pause between two frames
      done
    done
    sleep 0.05 # sleep: what the last frames started ends in this count
  }
  export -f frames
  # counted COUNT: a redraw that was counted at all
  counted() { [ "$1" -gt 0 ]; }
  pairs() {
    local k g label names n i v; local -a pids args got
    perfBest=()
    for k in 1 2 3; do
      for g; do
        read -r label names <<<"$g"
        pids=() args=()
        for n in $names; do pids+=("${perfPid[$n]}"); args+=("$TMPDIR/pi-$n" "${perfClient[$n]}"); done
        read -ra got <<<"$("$ICOUNT" "${pids[@]}" -- "$BASH" -c 'frames "$@"' frames "$t" "${args[@]}")"
        [ "${#got[@]}" -eq "${#pids[@]}" ] || { echo "$t: the redraw cannot be counted" >&2; exit 1; }
        i=0
        for n in $names; do
          v=$((got[i] / 25)) i=$((i + 1))
          counted "$v" || { echo "$t: no instructions counted for $n" >&2; exit 1; }
          [ -n "${perfBest[$label.$n]:-}" ] && [ "$v" -ge "${perfBest[$label.$n]}" ] || perfBest[$label.$n]=$v
        done
      done
    done
  }
  ratio() { local r=$(($1 * 1000 / $2)); printf '%d.%03d' $((r / 1000)) $((r % 1000)); }
  # within LABEL NAME OWN BOUND: NAME's count is at most BOUND thousandths of OWN's
  within() {
    local x=${perfBest[$1.$2]} y=${perfBest[$1.$3]}
    [ $((x * 1000)) -le $((y * $4)) ]
  }
  # refused STATUS ARGUMENT...: the counter gives STATUS for these
  refused() { local want=$1 rc=0; shift; "$ICOUNT" "$@" >/dev/null 2>&1 || rc=$?; [ "$rc" = "$want" ]; }
  # the counter says it when it cannot count, and does not answer 0: no such process, a command that failed, no number, more than 16 of them
  { refused 1 999999999 -- true && refused 1 $$ -- false && refused 2 x -- true && refused 2 $(for _ in $(seq 17); do echo $$; done) -- true; } ||
    { echo "$t: the instruction counter takes what it must refuse" >&2; exit 1; }
  # and a server that does nothing reads 0, which `pairs` refuses: an idle process, counted once it is asleep
  sleep 30 & idle=$! # sleep: the idle process
  await "an idle process" 5 grep -q nanosleep "/proc/$idle/wchan"
  v=$("$ICOUNT" "$idle" -- sleep 0.1) # sleep: the time it is counted
  kill "$idle"
  if [ "$v" != 0 ] || counted "$v"; then echo "$t: an idle process counted $v instructions" >&2; exit 1; fi
  perfStart own stock 30; perfStart us bar 30; perfStart slow slow 30; perfStart heavy heavy 30
  pairs "main us own" "slow slow own" "heavy heavy own"
  # The bar over tmux's own: 8.028 to 8.079 (0.6 % wide) in ten tries at load 17 to 44 and one at load 7, the best of 3 rounds in each
  # (2026-12-25, this check's own code, a Zen 3 laptop; in µs of CPU time it was 20 % wide). The heavier format below, same tries: 8.955 to
  # 9.005. 8.500 is between them, 5 % over the highest and 5 % under the lowest heavier one: not the ratio + 25 % of the CPU-time bounds,
  # which the heavier one would pass. A compiler or a tmux that moves the ratio: measured again then. After the cut of 2026-12-26 (below) the bar
  # reads 7.875 to 7.915, some 7 % under 8.500: a growth of that much would pass here; re-setting it is its own decision (backlog).
  within main us own 8500 || { echo "$t: a redraw of the bar takes ${perfBest[main.us]} instructions, $(ratio "${perfBest[main.us]}" "${perfBest[main.own]}") times tmux's own (${perfBest[main.own]}), over 8.500" >&2; exit 1; }
  us=${perfBest[main.us]} own=${perfBest[main.own]}
  # And it counts the work: the tabs' formats several times over are over the bound by the same path, and take more than 1.8 times as many
  if within slow slow own 8500; then echo "$t: the frame-cost check measures nothing: with each tab several times ${perfBest[slow.slow]} instructions are within the bound (tmux's own ${perfBest[slow.own]})" >&2; exit 1; fi
  slow=${perfBest[slow.slow]} ownSlow=${perfBest[slow.own]}
  [ $(( slow * 10 )) -gt $(( us * 18 )) ] || { echo "$t: the frame-cost check measures nothing: $slow instructions with each tab several times, $us once" >&2; exit 1; }
  # and the bound itself is red for a little more work: a format some 15 % heavier in CPU time (13 to 20 % in four runs), 12 % in instructions
  if within heavy heavy own 8500; then echo "$t: the frame-cost bound does not see a heavier format: ${perfBest[heavy.heavy]} instructions, $(ratio "${perfBest[heavy.heavy]}" "${perfBest[heavy.own]}") times tmux's own (${perfBest[heavy.own]}), within 8.500" >&2; exit 1; fi
  heavy=${perfBest[heavy.heavy]} ownHeavy=${perfBest[heavy.own]}
  perfStop own us slow heavy
  echo "$t: a redraw $us instructions, tmux's own $own: $(ratio "$us" "$own") (bound 8.500; the slowed one $(ratio "$slow" "$ownSlow"); the heavier one $(ratio "$heavy" "$ownHeavy"), red against the bound)"
  # With half the 30 tabs chosen (select.nix): measured alone in batches (2026-12-24, after the picture and the twelve lines) 8000 µs where the
  # bar with nothing chosen took 7400 and tmux's own 1200. No bound.
  perfStart own30 stock 30; perfStart sel selected 30
  pairs "sel sel own30"
  sel=${perfBest[sel.sel]} own30=${perfBest[sel.own30]}
  perfStop own30 sel
  echo "$t: a redraw with half the 30 tabs chosen $sel instructions, tmux's own $own30: $(ratio "$sel" "$own30") (no bound)"
  # the grid's worst case at 60 tabs, within the bound below of tmux's own with 60; worstheavy is its negative
  perfStart own60 stock 60; perfStart worst worst 60; perfStart worstheavy worstheavy 60
  tall="not measured"
  if [ "$t" = "$SUPPORTED_TMUX" ]; then
    perfStart tall worst 60 tall
    pairs "worst worst own60" "tall tall own60" "worstheavy worstheavy own60"
    tall=$(ratio "${perfBest[tall.tall]}" "${perfBest[tall.own60]}")
    perfStop tall
  else
    pairs "worst worst own60" "worstheavy worstheavy own60"
  fi
  # Before the cut of 2026-12-26 (history; the bound now is below): 6.257 to 6.323 (1.1 % wide) in the same eleven tries, best of 3; 6.500 was 2.7 % over the highest seen (6.328, another run's), not 5 %: the
  # spread is 1.1 %, and the resting tabs' format expanded once more (the 30-tab negative: 6.631 to 6.661 times here) must be red. The negative
  # here is heavier in what only this form draws (worstheavy,
  # perfStart): 6.615 to 6.644 in three runs, about 2 % over the bound, the form itself 6.299 to 6.317 in them. Twelve lines of tabs (bar.rows_max 12, the same 60 tabs, lines still hidden; on the supported
  # tmux only, which has patch 0001) have no bound: 14.6 times in the same tries. In µs of CPU time, measured alone on a laptop (2026-12-24, load
  # 0.4-1.7, this check twice): 20900 and 21000 µs over 1900 and 2000, against 9500 and
  # 9300 at four lines in the same runs; in pairs the same day, 24095, 23853, 22620 and 22570 µs. Mostly the 40 pills more that are drawn (about 220 µs each, estimated); the walks are about a sixth:
  # a bare #{W:} of the 60 windows is about 100 µs a line, about 240 µs with the line test each pill's format starts with (measured alone,
  # formats only).
  worst=${perfBest[worst.worst]} own60=${perfBest[worst.own60]}
  # 2026-12-26: 6.500 -> 6.600, decided. The measured forms were 6.463 to 6.516 on three trees whose bar draws the same instructions; tmux's own
  # redraw (the denominator) moved up to 0.58 % between runs, and 6.516 plus the known 1.1 % spread is 6.59: 6.500 flipped on that noise for
  # every landing. No licence to grow: the next step cuts the worst form (the doubt, hover and remote parts per tab at 60 tabs) to 6.3 or less
  # and sets the bound to that measure plus 1.5 %. worstheavy (6.809 that day) stays red against it.
  # 2026-12-26, the cut (bar.nix pillOf and @daneel_tab_rest): each pill and the resting tab are read from options, so that a line's loop
  # scans an option's name for every window of another line, and strftime a shorter tab format. Nothing drawn changed (each status line
  # compared, old against new, at 60, 30 and 6 tabs: at rest, a choice, a pulse, a rename, a hover, a drag, a view tab, window names with #,
  # }, #[..], #{..}, %H and #(..), bare pills, each group form, folded groups, a 40-column client, 40 remote pills, and a doubt and a hidden
  # machine that match a client: the audit's run; the first script's doubt and hidden machine drew nothing different and proved nothing).
  # The form here 6.165 and 6.172 in two runs (worstheavy 6.468 to 6.493); the bound is the highest plus 1.5 %: 6.265, worstheavy some 3.6 %
  # over it. The bar's own count is steady (0.2 %); tmux's own moves 1.2 % between runs. What the parts cost a frame
  # at 60 tabs, each taken out of the format, before -> after the cut (a lab copy of this harness, best of 3, million instructions of
  # 105.3 -> 100.1, tmux's own 16.3): the doubt's test 0.45 -> 0.47; the hover's hidden test 2.23 -> 1.35 (the bar's own hidden test
  # before the hover: 1.99 -> 0.98); the remote parts (@daneel_gr<k>, DANEEL_RMT_S<k>) 0.85 -> 0.67; each tab's chosen test
  # (@daneel_chosen) 1.37 -> 1.36; the four together 4.84 -> 3.21. The 30 tabs above went from 8.333 to 8.413 (four earlier runs) to 7.890
  # and 7.915 (their heavier one 8.849 and 8.841, still red at 8.500). The remote bound's denominator, that bar at 12 lines, is cheaper
  # too: the same 40 pills read 1.125 times it (1.095 before), against 1.150.
  within worst worst own60 6265 || { echo "$t: the worst form at 60 tabs takes $worst instructions, $(ratio "$worst" "$own60") times tmux's own ($own60), over 6.265" >&2; exit 1; }
  heavy=$(ratio "${perfBest[worstheavy.worstheavy]}" "${perfBest[worstheavy.own60]}")
  if within worstheavy worstheavy own60 6265; then echo "$t: the bound at 60 tabs does not see a heavier format: $heavy times tmux's own, within 6.265" >&2; exit 1; fi
  echo "$t: the grid's worst at 60 tabs: a redraw $worst instructions, tmux's own $own60: $(ratio "$worst" "$own60") (bound 6.265; the heavier one $heavy, red against it); with twelve lines of tabs $tall (no bound)"
  perfStop worst worstheavy
  # The same with 15 of the 60 tabs in three panes, each asking from an inactive pane (bar.nix stateText, the window's word): a case of its own,
  # with its bound (the coordinator's decision, 2026-12-27: the worst form without split tabs keeps its 6.265; this one, if 6.450 or under,
  # its measure + 1.5 %). Measured by this check, 3.8a, 2026-12-27, a laptop: 6.351 (the worst form beside it 6.187, its heavier one 6.513;
  # splitheavy 6.683), so 6.446, splitheavy some 3.7 % over it. What it costs over the worst form: the 15 asks drawn (main's bar draws none
  # there: an inactive pane's state was not read) and their path, the window's word read through @daneel_tab_other.
  perfStart split split 60; perfStart splitheavy splitheavy 60
  pairs "split split own60" "splitheavy splitheavy own60"
  split=${perfBest[split.split]} own60=${perfBest[split.own60]}
  # The coordinator's cap of 6.450 sets this bound, not the usual highest + 1.5 % (6.478 by three samples, 6.326 to 6.382): a red run here
  # means the decision is to be revisited with the numbers, not retried.
  within split split own60 6446 || { echo "$t: the worst form with split tabs takes $split instructions, $(ratio "$split" "$own60") times tmux's own ($own60), over 6.446" >&2; exit 1; }
  heavy=$(ratio "${perfBest[splitheavy.splitheavy]}" "${perfBest[splitheavy.own60]}")
  if within splitheavy splitheavy own60 6446; then echo "$t: the split bound does not see a heavier format: $heavy times tmux's own, within 6.446" >&2; exit 1; fi
  echo "$t: the worst form with split tabs at 60 tabs: a redraw $split instructions, tmux's own $own60: $(ratio "$split" "$own60") (bound 6.446; the heavier one $heavy, red against it)"
  perfStop own60 split splitheavy
  # Other machines' sessions (crates/daneel-client/src/remote.rs), on the tmux that draws twelve lines of tabs (patch 0001).
  if [ "$t" = "$SUPPORTED_TMUX" ]; then
    perfStart rown stock 30; perfStart rtall bar 30 rtall; perfStart rem remote 30 rtall; perfStart remheavy remoteheavy 30 rtall; perfStart remhidden remotehidden 30 rtall
    tr_() { "$t" -S "$TMPDIR/pi-rem" "$@"; }
    # Range prefixes stay disjoint (the plan's audit, HIGH 1: a remote pill's `r<I>` was the drag's right half of tab I, which drag.nix takes
    # by `[lr][0-9]*`, `r*` and `^[lr][0-9]+$`): every test the bar makes of #{mouse_status_range}, in its bindings and options, takes the
    # ranges of one kind at most. A kind's samples: each range the bar draws, and the remote pill's as the layout wrote it.
    rangeTests() { { tr_ list-keys; tr_ show -g; } 2>/dev/null | grep -oE '#\{(m(/r)?:[^,]*,#\{mouse_status_range\}|==:#\{mouse_status_range\},[^}]*)\}' | sort -u; }
    # disjoint KIND:SAMPLE...: what a test takes of more than one kind is told
    disjoint() {
      local m s k kinds f pat='#{mouse_status_range}' n
      n=$(rangeTests | wc -l); [ "$n" -ge 15 ] || { echo "$t: only $n tests of the range found" >&2; return 1; }
      while IFS= read -r m; do
        kinds=""
        for s; do
          k=${s%%:*} f=${m//"$pat"/${s#*:}}
          [ "$(tr_ display -p "$f")" = 1 ] || continue
          case " $kinds " in *" $k "*) ;; *) kinds="$kinds $k" ;; esac
        done
        [ "$(wc -w <<<"$kinds")" -le 1 ] || { echo "$t: $m takes$kinds" >&2; return 1; }
      done < <(rangeTests)
    }
    remoteRange=$(tr_ show-environment -h -t main DANEEL_RMT_X5 | grep -oE 'range=user[|]o?[a-z]*[0-9]+' | head -1); remoteRange=${remoteRange#*|}
    [ -n "$remoteRange" ] || { echo "$t: no remote pill on layout line 5: $(tr_ show-environment -h -t main | cut -c1-120)" >&2; exit 1; }
    kinds=(window:window drag:l5 drag:r5 drag:s group:g5 host:h5 scroll:scroll-u scroll:scroll-d counts:daneel counts:daneel-asks toast:toast)
    disjoint "${kinds[@]}" "remote:$remoteRange" || { echo "$t: the remote pill's range $remoteRange is taken by another kind's test" >&2; exit 1; }
    # its own branch takes it (the press chain's): a test of no kind would pass the check above
    [ "$(rangeTests | while IFS= read -r m; do tr_ display -p "${m//"#{mouse_status_range}"/$remoteRange}"; done | grep -c 1)" -ge 1 ] || { echo "$t: no test takes $remoteRange" >&2; exit 1; }
    # negative: a remote range named as the drag's right half is told
    if disjoint "${kinds[@]}" "remote:r5" 2>/dev/null; then echo "$t: a remote pill named r5 passed the disjoint check" >&2; exit 1; fi
    # The lease (the plan's audit, MEDIUM 2): a status line draws the remote pills only while DANEEL_UNTIL is ahead, as the host chips; its
    # negative, the same line without the lease, draws them past it, so the check sees what it is for.
    drawsRemote() { tr_ display -p -t main "$1" | grep -q 'range=user|o'; }
    line6=$(tr_ show -gv 'status-format[6]')
    drawsRemote "$line6" || { echo "$t: status line 6 draws no remote pill" >&2; exit 1; }
    tr_ set-environment -gh DANEEL_UNTIL 1
    if drawsRemote "$line6"; then echo "$t: status line 6 draws remote pills past the lease" >&2; exit 1; fi
    unleased=${line6//'#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{E:DANEEL_RMT_S6},}'/'#{E:DANEEL_RMT_S6}'}
    if [ "$unleased" = "$line6" ] || ! drawsRemote "$unleased"; then echo "$t: the lease's negative draws nothing: the check sees nothing" >&2; exit 1; fi
    tr_ set-environment -gh DANEEL_UNTIL 9999999999
    # 30 tabs at bar.rows_max 12 and 40 remote pills on the 7 lines after them, against the same bar without them (rtall): measured on a
    # laptop (2026-12-26, 3.8a, load 1) 1.095 times it, and the flag ignored (remoteheavy: each of those lines walks the 30 windows) 1.339.
    # Over tmux's own that is 9.45 times, over the 8.500 of four lines: the 7 lines more cost about 0.67 million instructions each to draw
    # whatever they hold (lines of 160 plain x's: 82.4 million against 77.7 without them), the pills' styles 0.6 and their names and marks
    # by lookup 2.1 (67 thousand a pill, as the plan's audit measured). 1.150 was 5 % over the highest seen, 14 % under the negative. After
    # the bar's cut of 2026-12-26 its denominator is cheaper: 1.120 to 1.125, 2.2 % under 1.150 (spread 0.45 %); each further cut of the bar
    # raises this ratio, so re-measure it with the next one. With B3's pills (groups' looks, the picture's blank ends, the hover's S
    # form, the marks' states; 2026-12-27, 3.8a, laptop): 1.134, 1.135 and 1.140 in three runs, the flag ignored 1.327 to 1.334; 48 pills
    # with a line hidden 1.233 to 1.237.
    pairs "rem rtall rem remheavy rown remhidden"
    # The bound is absolute since 2026-12-27 (coordinator, after B3's re-audit): the instructions the 40 pills ADD to the same bar, a pill,
    # at most 300 thousand. A ratio against the bar without them grew with every cut of that bar and would go red in an unrelated land.
    # Measured from the three runs above: 247, 249 and 259 thousand a pill; the line flag ignored about 600 thousand, red against it.
    # The ratio stays printed, with no verdict.
    perPill() { local x=${perfBest[rem.$1]} y=${perfBest[rem.rtall]}; echo $(((x - y) / 40)); }
    [ "$(perPill rem)" -le 300000 ] || { echo "$t: 40 remote pills add $(perPill rem) instructions a pill to the bar without them, over 300000" >&2; exit 1; }
    if [ "$(perPill remheavy)" -le 300000 ]; then echo "$t: the remote bound does not see the line flag ignored: $(perPill remheavy) a pill, within 300000" >&2; exit 1; fi
    echo "$t: 40 remote pills at bar.rows_max 12: a redraw ${perfBest[rem.rem]} instructions, $(perPill rem) added a pill (bound 300000; the line flag ignored $(perPill remheavy), red against it); $(ratio "${perfBest[rem.rem]}" "${perfBest[rem.rtall]}") times the same bar without them (no verdict), $(ratio "${perfBest[rem.rem]}" "${perfBest[rem.rown]}") times tmux's own"
    # with a line of them hidden: the same 42 pills drawn and ▼ coloured by the states under it (the local tabs' walk of the mark and the
    # remote lines' formats): no bound, said
    echo "$t: 48 remote pills, a line of them hidden: $(ratio "${perfBest[rem.remhidden]}" "${perfBest[rem.rtall]}") times the same bar without them (no bound)"
    # The layout's wall time (the plan measured 15 ms a run with nothing changed and 27 after a rename, 30 tabs, no remote pill), now that
    # it writes X, P, V and W a line of them: ten runs each, best/median in ms, said, no bound (wall time). `changed`: a name with a `#` that
    # differs each run, so every run pads and writes again what holds it.
    layoutMs() {
      local s=$1 k t0 a=()
      for k in $(seq 10); do
        [ "${2:-}" != changed ] || "$t" -S "$TMPDIR/pi-$s" set-environment -gh DANEEL_RMT_N3 "remote-3-#$k"
        t0=${EPOCHREALTIME/./}; "$t" -S "$TMPDIR/pi-$s" run-shell "#{@daneel_rows}"; a+=($(( ${EPOCHREALTIME/./} - t0 )))
      done
      printf '%s\n' "${a[@]}" | sort -n | awk '{v[NR]=$1} END {printf "%.1f/%.1f", v[1]/1000, v[int((NR+1)/2)]/1000}'
    }
    echo "$t: the layout's wall time, best/median of ten in ms: 30 tabs $(layoutMs rtall), with 40 remote pills $(layoutMs rem), and a remote name changed each run $(layoutMs rem changed) (no bound)"
    perfStop rown rtall rem remheavy remhidden
  fi
  echo "$t: ok"
done
