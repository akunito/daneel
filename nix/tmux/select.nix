# Choosing several tabs on the bar: the clicks, what ends a selection and what says how many are chosen. crates/daneel-client/src/select.rs
# (`daneel select`) keeps it, and says the records of DANEEL_SEL and how to read them; bar.nix draws a chosen pill.
#
# No key table of its own for Esc, as the drag has one: with a client in a custom table a bracketed paste loses its start marker, whether the
# table has an Any that hands keys on with `send-keys -K` or not, and the pasted lines are then typed ones (measured on tmux 3.8a, a selection
# lasting minutes is a time when somebody pastes). Escape is bound in root instead and handed to the pane where this client has nothing
# chosen in its session.
{ lib, program, pushed, dim, bright }:
let
  # this client's record of this window (a glob: exact between the blanks)
  chosen = "#{?#{DANEEL_SEL},#{m:* #{client_name}#{window_id} *,#{DANEEL_SEL}},0}";
  # an x for each chosen tab of the client's session: empty when none is
  marks = "#{W:#{?#{E:@daneel_chosen},x,}}";
  # nothing left but the blank the value begins with: no variable
  tidy = ''if -F "#{==:#{DANEEL_SEL}, }" { set-environment -gu DANEEL_SEL }'';
  # the records of the client named by `who` out
  without = who: ''set-environment -ghF DANEEL_SEL "#{s| ${who}[@^][0-9]*||:DANEEL_SEL}" ; ${tidy}'';
  clear = without "#{client_name}";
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
  # a tab, or a group's name
  onTab = "#{||:#{==:#{mouse_status_range},window},#{m:g[0-9]*,#{mouse_status_range}}}";
in
{
  inherit chosen;
  # on the left of the hosts line while something is chosen; `fits`: the line has room for it
  says = "#{?#{DANEEL_SEL},#{n:${marks}},0}";
  text = count: "#[fg=${bright}]#[bold]${count}#[nobold]#[fg=${dim}] selected · esc";
  # what a plain press on the bar does first: on a tab, what was chosen is not any more
  plain = ''if -F "#{&&:#{DANEEL_SEL},#{==:#{mouse_status_range},window}}" { ${clear} ; refresh-client -S }'';
  lines = [
    ''set -g @daneel_chosen "${chosen}"''
    ''set -g @daneel_select_cmd "${program} select"''
    ''bind -n Escape { if -F "#{?#{DANEEL_SEL},${marks},}" { ${clear} ; refresh-client -S } { send-keys Escape } }''
    ''set-hook -g 'client-detached[15]' { if -F "#{DANEEL_SEL}" { ${without "#{hook_client}"} } }''
  ] ++ each (k: key: ''bind -n ${key} { set-environment -gu DANEEL_PRESSED ; if -F "${onTab}" { ${act k.how} } }'');
  # tmux's own Ctrl+click swaps windows (list-keys of a fresh 3.8a); the other keys it binds to nothing
  undo = lib.filter (l: l != "") (each (_: key: if key == "C-MouseDown1Status" then "" else "unbind -q -n ${key}"))
    ++ [ "bind -n C-MouseDown1Status swap-window -t @" "unbind -q -n Escape" "set-hook -gu 'client-detached[15]'" "set -gu @daneel_chosen" "set -gu @daneel_select_cmd" ];
}
