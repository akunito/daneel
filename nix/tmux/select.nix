# Choosing several tabs on the bar: the clicks, what ends a selection and what says how many are chosen. crates/daneel-client/src/select.rs
# (`daneel select`) keeps it, and says the records of DANEEL_SEL and how to read them; bar.nix draws a chosen pill.
#
# No key table of its own for Esc, as the drag has one: with a client in a custom table a bracketed paste loses its start marker, whether the
# table has an Any that hands keys on with `send-keys -K` or not, and the pasted lines are then typed ones (measured on tmux 3.8a, a selection
# lasting minutes is a time when somebody pastes). Escape is bound in root instead, only while some client has something chosen (a root Escape
# stands between every Esc and vim or an agent's screen), and handed to the pane where this client has nothing chosen in its session.
# DANEEL_ESC 1 says the binding is ours, 0 that `daneel select` declined to bind over a person's own (no format reads a key table), and it is
# unset where neither: what binds asks for unset, never for false. Every list of commands that changes DANEEL_SEL ends by binding or unbinding it. An Escape that a person
# bound themselves is left: `daneel select` reads the root table before the binding is made (`list-keys -T root`; `list-keys -T root Escape`
# fails where it is unbound and would end the call, measured on 3.8a), ours being the one that names @daneel_chosen. No format reads a key
# table, so one bound over ours while tabs are chosen goes with the selection.
# A selection that the screen does not show would keep the binding for good: a switch to a session that has none of the chosen tabs ends it, and
# an Esc from a client that has records and no marks (its chosen tab closed) takes them out as it is handed on. `client-session-changed` also
# fires for a `switch-client` to a tab of the same session (measured on 3.8a), so the hook looks at the marks first.
{ lib, program, pushed, dim, bright, undoKeys }:
let
  # this client's record of a window, `w` a format of its id (a glob: exact between the blanks)
  chosenOf = w: "#{?#{DANEEL_SEL},#{m:* #{client_name}${w} *,#{DANEEL_SEL}},0}";
  chosen = chosenOf "#{window_id}";
  # an x for each chosen tab of the client's session and a ~ for each other machine's session it has chosen (select.rs `~` records, which
  # every session's bar draws): empty when none is. The client's remote records become a lone `~`, every other record goes, then the blanks
  # (measured on 3.8a: 2 for a client with two, beside another client's whose name it begins).
  marks = "#{W:#{?#{E:@daneel_chosen},x,}}#{s/ //:#{s|[^ ~][^ ]*||:#{s| #{s/[.]/[.]/:client_name}~[^ ]*| ~|:DANEEL_SEL}}}";
  # once no client has anything chosen: ours is unbound (1 alone is true), and the variable goes, the mark of a declined one too
  escOff = ''if -F "#{==:#{DANEEL_SEL},}" { if -F "#{DANEEL_ESC}" { unbind -q -n Escape } ; set-environment -gu DANEEL_ESC }'';
  # nothing left but the blank the value begins with: no variable
  tidy = ''if -F "#{==:#{DANEEL_SEL}, }" { set-environment -gu DANEEL_SEL } ; ${escOff}'';
  # the records of the client named by `who` out; a `.` in the name is only a `.` (measured: unescaped, `a.b` took `axb`'s)
  # (a record's rest is digits or a remote key, never a blank: select.rs `written`)
  without = who: ''set-environment -ghF DANEEL_SEL "#{s| #{s/[.]/[.]/:${who}}[@^~][0-9a-z/-]*||:DANEEL_SEL}" ; ${tidy}'';
  # any record of this client's, shown or not
  has = "#{m:* #{client_name}[@^~]*,#{DANEEL_SEL}}";
  # the picture draws the chosen pills (picture.rs), and no hook fires on a variable: this client's layout, one running and at most one
  # waiting (the wheel's). Nothing without a picture. Measured, release build: click → the new picture given to tmux, median 42 ms, p90 50 ms, max 60 (30 clicks, harness's sends included).
  redraw = ''if -F "#{&&:#{client_picture},#{@daneel_rows}}" { run-shell -b "#{@daneel_rows} wheel" }'';
  clear = "${without "client_name"} ; ${redraw}";
  # mouse.select_one: the modifier that takes one tab; the other one takes the range, and Shift always does (kitty keeps Shift+click unless told)
  one = "#{==:${pushed "SELECT_ONE" "mouse.select_one"},alt}";
  keys = [
    { m = "C"; how = "#{?${one},range,one}"; }
    { m = "M"; how = "#{?${one},one,range}"; }
    { m = "S"; how = "range"; }
  ];
  # a second and a third press within 300 ms are keys of their own; DoubleClick1 comes late, as a copy of the second, and is left unbound
  # (measured: plans' groups, three fast Ctrl+clicks on three tabs)
  presses = [ "MouseDown1Status" "SecondClick1Status" "TripleClick1Status" ];
  each = f: lib.concatMap (k: map (p: f k "${k.m}-${p}") presses) keys;
  # Not -b: the client's next click waits for this one (measured), so three fast clicks are three changes, one after another. Ids, a range
  # name of the bar's and the client's tty only.
  act = how: ''run-shell "#{@daneel_select_cmd} ${how} '#{client_name}' '#{session_id}' '#{mouse_status_range}' '#{window_id}' >/dev/null 2>&1 || :"'';
  # a tab, a group's name, or another machine's session (remote.rs `o<I>`: `daneel select` takes its record as checked, select.rs)
  # by a full match: the range's name goes into act's shell words (bar.nix foldClick)
  onTab = "#{||:#{==:#{mouse_status_range},window},#{||:#{m/r:^g[0-9]+$,#{mouse_status_range}},#{m/r:^o[0-9]+$,#{mouse_status_range}}}}";
  dragOn = "#{!=:${pushed "DRAG_ON" "mouse.drag.enabled"},0}";
  stock = { "root:C-MouseDown1Status" = "swap-window -t @"; };
in
{
  inherit chosen chosenOf;
  # on the left of the hosts line while something is chosen; `fits`: the line has room for it
  # (the marks by an option: @daneel_gleft holds this twice and a frame scans it whole even while nothing is chosen; with the remote count
  # written out there the grid's worst form at 60 tabs took 0.18 % more, 6.510 times tmux's own against main's 6.498, bound 6.500: measured on 3.8a)
  says = "#{?#{DANEEL_SEL},#{n:#{E:@daneel_sel_marks}},0}";
  # ` ·` at its end: the daneel ? chip follows, and "esc daneel ?" read as one phrase
  text = count: "#[fg=${bright}]#[bold]${count}#[nobold]#[fg=${dim}] selected#{?#{DANEEL_ESC}, · esc,} ·";
  # what a plain press on the bar does first: on a tab, what was chosen is not any more. Not on a chosen tab while tabs can be dragged: that
  # press may begin the drag of the selection (drag.nix), and its release without a drag ends the selection there (`ends`).
  plain = ''if -F "#{&&:${has},#{&&:#{==:#{mouse_status_range},window},#{?#{&&:${dragOn},${chosen}},0,1}}}" { ${clear} ; refresh-client -S }'';
  ends = ''if -F "${has}" { ${clear} ; refresh-client -S }'';
  lines = [
    ''set -g @daneel_chosen "${chosen}"''
    ''set -g @daneel_sel_marks "${marks}"''
    ''set -g @daneel_select_cmd "${program} select"''
    # run by `daneel select` with `run-shell -C`, which is done before the next command of its list (measured)
    ''set -g @daneel_esc_on { if -F "#{&&:#{DANEEL_SEL},#{==:#{DANEEL_ESC},}}" { bind -n Escape { if -F "#{?#{DANEEL_SEL},${marks},}" { ${clear} ; refresh-client -S } { send-keys Escape ; if -F "${has}" { ${clear} ; refresh-client -S } } } ; set-environment -gh DANEEL_ESC 1 } }''
    ''set-hook -g 'client-detached[15]' { if -F "#{DANEEL_SEL}" { ${without "hook_client"} } }''
    ''set-hook -g 'client-session-changed[15]' { if -F "${has}" { if -F "#{?${marks},0,1}" { ${without "hook_client"} ; refresh-client -S ; ${redraw} } } }''
  ] ++ each (k: key: ''bind -n ${key} { set-environment -gu DANEEL_PRESSED ; if -F "${onTab}" { ${act k.how} ; ${redraw} } }'');
  # Before the undo asks whose the keys are: a click's `daneel select` that is still on its way binds no Escape after that.
  first = "set -gu @daneel_esc_on";
  # tmux's own Ctrl+click swaps windows (list-keys of a fresh 3.8a); the other keys it binds to nothing. Escape goes where the binding is the
  # selection's, not where DANEEL_ESC says so: a person may have bound theirs over it since.
  inherit stock;
  undo = map (undoKeys.back stock) (each (_: key: "root:${key}") ++ [ "root:Escape" ])
    ++ [ "set-hook -gu 'client-detached[15]'" "set-hook -gu 'client-session-changed[15]'" "set -gu @daneel_chosen" "set -gu @daneel_sel_marks" "set -gu @daneel_select_cmd" ];
}
