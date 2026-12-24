# A title row on each pane (board 21 · Pane drag): grip, index, program · the folder it is in, its agent's state and context. A click on it
# selects the pane; a right-click opens the pane's menu. Drawn as control range 3, the title gets keys of its own (MouseDown1Control3,
# MouseDown3Control3; measured on 3.7b and 3.8a), while a click on any other part of a border is still MouseDown1Border: resizing stays as
# it is. Ranges 7 (3.8a), 8 and 9 are tmux's own border buttons (zoom, kill), which this format replaces.
# Names chosen by programs go through q/h: a folder named `q#[norange]#[range=control|9]K` made a click on K kill the pane (measured on
# 3.8a, entry audit 2026-12-13); #{b:} does not take a nested format, hence s|^.*/||. Menu commands carry ids only (see bar.nix).
# A title is redrawn with the bar (refresh-client -S) and every status-interval, not when its folder or program changes (measured on
# 3.7b and 3.8a): it lags as the bar does.
# Only in a window of two panes or more, and not while one is zoomed (the owner's answer, 2026-12-13): with pane-border-status top a
# window of one pane and a zoomed pane lose a row to the title too (measured, 3.7b and 3.8a), so the option is the window's, set by a
# window-layout-changed hook (which fires once on a split, a zoom, its end and a kill, measured; setting it fires nothing more) and,
# for the windows there already, by one pass over all of them (run-shell -C with #{S:#{W:…}}: tmux commands only, measured). respawn-window
# -k fires no hook (measured; there is no after-respawn-window): the tab menu's Respawn turns the row off itself (bar.nix). The undo resets
# pane-border-format to tmux's default, a user's own global one too; while Daneel is on, the windows' values hide a global pane-border-status,
# and a window's own is put back by the undo.
{ lib, bar }:
let
  inherit (bar) ui ground text active dim working asks done error menuStyle short unbuilt pill bright status host hostTag ctxChip slot selection view alone aloneArgs runs sure quiet;
  # Board 21: the title row is a band of the bar's colour across the pane, the clicks chip at its right end. Measured on 3.7b: #[fill=…] carries
  # the band's colour through the space between, and #[align=right] puts the chip at the end; tmux still draws its own two cells of border
  # before the format and a corner after it, and the board's line under the active pane's band has no row to be drawn in (the border is one).
  band = status;
  folder = "#{s|^.*/||:#{q/h:pane_current_path}}";
  program = "#{q/h:pane_current_command}";
  # the core's words for the same states (state.rs from_wire; hand check D4, round 3): blocked and blocked:* are ask, working is busy
  is = s: if s == "ask" then "#{||:#{==:#{@claude},ask},#{m:blocked*,#{@claude}}}" else if s == "busy" then "#{||:#{==:#{@claude},busy},#{==:#{@claude},working}}" else "#{==:#{@claude},${s}}";
  # what its agent said, as the tabs show it; a dim idle for a pane without one, or one that waits (board 21)
  # (the chain only where there is a state: a border of every pane is drawn with each redraw)
  state = "#{?#{@claude},#{?${is "ask"}, #[fg=${asks}]#[bold]! asks#[nobold],#{?${is "busy"}, #[fg=${working}]⧗ working,#{?${is "done"}, #[fg=${done}]✓ done,#{?${is "error"}, #[fg=${error}]✗ error, #[fg=${dim}]idle}}}}, #[fg=${dim}]#{?${quiet},idle,runs}}";
  # only digits, as anything can set a pane option (bar.nix, hasCtx); % doubled: the format goes through strftime
  ctx = "#{?#{m/r:^[0-9][0-9]?[0-9]?$,#{@claude_ctx}}, #[bg=${ctxChip}]#[fg=${working}]#[bold] ctx #{@claude_ctx}%% #[nobold]#[bg=${band}],}";
  # A release reaches a pane only after its press did (or the start of its drag): the press of a menu item is the menu's and that of a
  # tab drag the status line's, and their releases reached a program that wants the mouse (hand check, 2026-12-14: cat got ^[[<0;95;3m).
  # The pane is in a hidden variable of the server, set where a press is handed on and taken by any release.
  pressed = ''set-environment -ghF DANEEL_PRESSED "#{pane_id}"'';
  # A press not handed on takes it (audit: copy mode's own MouseDragEnd1Pane binding runs instead of the root one, so a selection left it set
  # for the next stray release): every press of Daneel's takes it first, whichever branch then runs, and one handed on sets it again
  # (bar-check holds every one so). A double click is no press: tmux fires it after the second release (below). Not covered: tmux's own
  # presses but its right-press menus (menuPresses, below) and copy mode's own table. Two buttons at once (hold one in a program, press another
  # where it is not handed on): the first one's release no longer reaches it; the program sees its next press (audit, accepted).
  unpressed = "set-environment -gu DANEEL_PRESSED";
  isPress = k: lib.hasPrefix "MouseDown" k || lib.hasPrefix "SecondClick" k || lib.hasPrefix "TripleClick" k;
  # board 21, clicks to app: a pane whose program wants the mouse gets plain clicks and drags unless its menu turned that off
  # (@daneel_noclicks); then they are tmux's selection and Daneel's menu, as in a shell. The wheel is not a click: the user's tmux configuration has it.
  app = "#{&&:#{mouse_any_flag},#{!:#{@daneel_noclicks}}}";
  chip = "#{?${app},#[bg=${hostTag}]#[fg=${host}] ↖ clicks to app #[bg=${band}] ,}";
  index = "#{?pane_active,#[bg=${active}]#[fg=${ground}],#[bg=${pill}]#[fg=${bright}]}#[bold] #{pane_index} #[nobold]#[bg=${band}]";
  # the right end a range of its own: one range across two alignments is cut by tmux at the first
  resting = "#[range=control|3]#[fill=${band}]#[bg=${band}]#[fg=${dim}] ≡ ${index}#[fg=${text}] ${program} · ${folder}${state}${ctx} #[norange]#[align=right]#[range=control|3]${chip}#[norange]#[default]";
  # Board 21: the pane being dragged (drag.nix keeps it in DPD_S): the drag's colour, its name dim, moving…
  moving = "#[range=control|3]#[fill=${slot}]#[bg=${slot}]#[fg=${dim}] ≡ #[bg=${selection}]#[bold] #{pane_index} #[nobold]#[bg=${slot}] ${program} · ${folder} #[fg=${ui}]moving… #[norange]#[default]";
  title = "#{?#{==:#{pane_id},#{DPD_S}},${moving},${resting}}";
  # Board 21 and the letter table: M ␣ │ s | t │ X. s | t greyed in a window of one pane, and everything but M and ␣ on a view's own
  # pane.
  # tiled panes, as `titled` counts them: window_panes counts the floating ones too
  single = "#{||:#{e|<:#{n:#{P:#{?pane_floating_flag,,x}}},2},${view}}";
  grey = c: "#{?${c},-,}";
  # a greyed item says why, after " · " or as its words (Panel release check F5, closed for every menu of Daneel's): `single` is a view's
  # pane too. No greyed label is longer than the longest lit one, "Clicks go to the app  ✓" (23): the menu's place beside the pointer and
  # its Split submenu count on 31 columns (menu_clicks: at 36 the menu closed under the pointer at column 40 of 80)
  why = c: "#{?${c}, · #{?${view},a view,one pane},}";
  id = "#{pane_id}";
  # the tiled panes: window_panes counts the floating ones too, and the tab drag's shadow is one (audit: every drag over a window of one
  # pane gave it a title row; measured on 3.7b and 3.8a)
  # A view tab (a window with @daneel_host) always has the row, one pane or not: its header is the view's line (board 45, ANSWER d5b-header (a)).
  titled = "#{?#{@daneel_host},top,#{?#{&&:#{e|>:#{n:#{P:#{?pane_floating_flag,,x}}},1},#{!:#{window_zoomed_flag}}},top,off}}";
  # A view that ends beside other panes, in whatever way (Close view, kill-pane, its program's end, its host gone), leaves a tab of here: its
  # name follows its program again unless a person gave it one. The view's end changes the layout, so the hook sees each of them.
  unview = ''if -F -t WINDOW "#{&&:#{@daneel_host},#{!:#{P:#{?${view},1,}}}}" { if -F -t WINDOW "#{==:#{window_name},#{@daneel_host}}" { set -wu -t WINDOW automatic-rename } ; set -wu -t WINDOW @daneel_host ; set -wu -t WINDOW @daneel_target ; set -wu -t WINDOW allow-rename }'';
  # the same for the tabs that one left before these lines were loaded
  unviewed = perWindow "#{?#{&&:#{@daneel_host},#{!:#{P:#{?${view},1,}}}},#{?#{==:#{window_name},#{@daneel_host}},set -wu -t #{window_id} automatic-rename ; ,}set -wu -t #{window_id} @daneel_host ; set -wu -t #{window_id} @daneel_target ; set -wu -t #{window_id} allow-rename ; ,}";
  # Commands of a hook about its own window. Measured on 3.8: when a pane's program ends by itself in a tab that nobody looks at,
  # window-layout-changed runs with the active window as the current one (a split or kill-pane there: with its own), and only hook_window is
  # right: the title row stayed on the wrong tab. -t takes no format, run-shell -C does; ## is for the command in it to expand.
  # The window may be gone by then (both panes ended, a tab dropped on a pane), and tmux says so over the bar: only if it is there (audit).
  ofHook = commands: ''run-shell -C "${lib.replaceStrings [ "\"" "#{" "WINDOW" ] [ "\\\"" "##{" "#{hook_window}" ] ''if -F "#{S:#{W:#{?#{==:#{window_id},WINDOW},1,}}}" { ${commands} }''}"'';
  # @daneel_border: what a window had for pane-border-status before Daneel, for the undo (hand check of b5b1d7c, N1: a person's own was lost);
  # `-` where it had none of its own. A change that a person makes while Daneel is on is not kept.
  # With something kept, or Daneel's title format there already (a Daneel from before this), what a window has is Daneel's. The format alone does
  # not tell: a configuration may set it above these lines, and is loaded again (audit).
  mine = "#{m:*control|3*,#{pane-border-format}}";
  perWindow = commands: ''run-shell -C "#{S:#{W:${commands}}}"'';
  # daneel-client's VIEW_HEADER (a Rust test holds the file equal to it); no quote in it, so it goes inside the option's double quotes.
  # It is written in theme.rs's dark colours; here each becomes this bar's (tmux-bar refuses one that stays).
  viewHeader =
    let
      dark = (import ./palette.nix { inherit lib; }).dark;
      # active: View only's blue (board 45)
      inks = [ "bright" "dim" "working" "asks" "error" "done" "ground" "host" "hostTag" "ui" "active" ];
    in
    lib.replaceStrings (map (n: dark.${n}) inks) (map (n: bar.${n}) inks) (lib.removeSuffix "\n" (builtins.readFile ../view-header.txt));
  # Under the pointer, or beside it where there is no room below: tmux moves a menu up that does not fit, the pointer is then in it, and the
  # release of the click that opened it chooses there, which closed it at once (measured on 3.8: every right click in the lowest rows).
  # -y is the menu's bottom edge: popup_mouse_top is the pointer's row and the height, popup_mouse_y the row itself (measured on 3.8).
  # window_height: a menu is drawn in the window, which another client may keep smaller than this one, and does not go over the bar's lines.
  # Beside is to the right, or to the left where the window ends.
  below = "#{?${fits},#{popup_mouse_top},#{popup_mouse_y}}";
  fits = "#{e|<|:#{e|+|:#{popup_mouse_y},#{popup_height}},#{window_height}}";
  beside = "#{?${fits},#{popup_mouse_centre_x},#{?#{e|<|:#{e|+|:#{popup_mouse_x},#{e|+|:#{popup_width},2}},#{window_width}},#{e|+|:#{popup_mouse_x},2},#{e|-|:#{popup_mouse_x},#{e|+|:#{popup_width},1}}}}";
  # 7 rows (Peek's rule included) and its border
  paneNeed = "9";
  # Split's menu ends over its item, or begins under it where the pane menu is at the top of the window: the release of the click that chose it is
  # on neither, also where the hand slipped by a row. popup_last_y is the first menu's top and this one's height, 6; Split is its fifth row, the fourth where Peek is left out (the same condition).
  # A window under 11 rows has no room under it.
  splitAt = "#{?#{||:#{e|>|:#{popup_last_y},#{popup_height}},#{e|<|:#{window_height},11}},#{e|-|:#{popup_last_y},1},#{e|+|:#{popup_last_y},#{?${short paneNeed},6,7}}}";
  # Where no menu is left out the submenu is at the left edge. Where Peek is out (a window of 8 lines or less, or a client short enough for it)
  # the submenu, clamped to rows 1 to 6, covers the Split row whatever -y is, and the release of the click chose its item there (measured: Above,
  # 3 of 3). It then opens beside the pane menu: to its right (popup_last_x is that menu's left edge; its longest item has 31 columns) where it fits
  # in the window, else to its left, else (no room on either side) against the window's right edge, where it covers least of the menu. Before this, a submenu that tmux pulled back from the edge covered the right end of the
  # Split row and a press there was lost (measured at 80 and 45 columns). Left now, measured on 3.8a at 45 columns: a 26-wide
  # menu and a 16-wide submenu leave no side with room, so the last 3 columns of the Split row lose a press (the submenu closes,
  # nothing runs; | works). The menu flush against the side away from the pointer would leave room down to about 42 columns.
  splitX = "#{?${short paneNeed},#{?#{e|<=|:#{e|+|:#{popup_last_x},#{e|+|:32,#{popup_width}}},#{window_width}},#{e|+|:#{popup_last_x},32},#{?#{e|>=|:#{popup_last_x},#{popup_width}},#{e|-|:#{popup_last_x},#{popup_width}},#{e|-|:#{window_width},#{popup_width}}}},L}";
  # expanded when that menu opens, not with this one
  late = lib.replaceStrings [ "#" ] [ "##" ];
  # At most half a window with its frame, so that there is room for it beside the pointer (from 66 columns: the longest item, a ticked one, has 31).
  menuTitle = "#{=/#{e|-|:#{e|/|:#{window_width},2},8}/…:pane #{pane_index} · ${program} · ${folder}}";
  menu = lib.concatStringsSep " " [
    "display-menu -O ${menuStyle}"
    ''-T "#[fg=${ui}]#[bold]${menuTitle}" -t = -x "${beside}" -y "${below}"''
    # ✓ while its clicks go to it: only a program that asks for the mouse gets them
    # greyed where it would change nothing to be seen: a program that does not ask for the mouse, its clicks not turned off
    ''"#{?#{||:#{mouse_any_flag},#{@daneel_noclicks}},Clicks go to the app#{?${app},  ✓,},-The app takes no clicks}" M { if -F "#{@daneel_noclicks}" { set -pu -t "${id}" @daneel_noclicks } { set -p -t "${id}" @daneel_noclicks 1 } ; refresh-client -S }''
    # Peek of the pane under the pointer would show what is on the screen: greyed, and said; left out where the menu is short, as before. As
    # wide as "Peek · not built yet" was: a wider item made the menu wider than its placement allows (at 60 columns a click at the 29th left it
    # under the pointer, and the release chose in it)
    '' ${unbuilt paneNeed "Peek · on the screen"} Space "" ""''
    # After the release: opened at the press (display-menu -O), the release of the same click closed it (hand check, 2026-12-14). The
    # pane is not in the template: a template replaces %1 to %9 as well as %%, so `swap-pane -s %12 -t '%%'` swapped the chosen pane with
    # itself plus a 2 (measured on 3.7b: no swap, by key or by click). It goes in a hidden variable that run-shell -C reads after.
    ''"${grey single}Swap with…${why single}" s { set-environment -gh DANEEL_SWAP "${id}" ; run-shell -d 0.3 ; display-panes -d 0 "run-shell -C \"swap-pane -s '##{DANEEL_SWAP}' -t '%%' ; set-environment -gu DANEEL_SWAP\"" }''
    ''"${grey view}Split ▸${why view}" | { display-menu -O ${menuStyle} -T "#[fg=${ui}]#[bold]split pane ##{pane_index}" -t "${id}" -x "${late splitX}" -y "${late splitAt}" "Right" r { split-window -h -t "${id}" } "Below" b { split-window -v -t "${id}" } "Left" l { split-window -hb -t "${id}" } "Above" a { split-window -vb -t "${id}" } }''
    ''"#{?${single},-Break out${why single},Break out to a tab}" t { break-pane -s "${id}" }''
    ""
    ''"${grey view}Close pane${why view}" X { ${sure {
      on = ''-t "${id}"'';
      is = aloneArgs alone;
      what = "close pane #{pane_index}?${runs}";
      verb = "Close";
      yes = ''kill-pane -t "${id}"'';
    }} }''
  ];
  # tmux's own bindings of these, with mouse_any_flag where the program asks (tmux -f /dev/null list-keys); flag off puts back
  # tmux's own (pane-stock.conf, below)
  mouse = {
    MouseDown1Pane = ''set-environment -gu DPD_A ; select-pane -t = ; if -F -t = "#{!:#{@daneel_noclicks}}" { send-keys -M ; ${pressed} }'';
    MouseDown2Pane = ''select-pane -t = ; if -F -t = "#{||:#{pane_in_mode},${app}}" { send-keys -M ; ${pressed} } { paste-buffer -p }'';
    # copy mode's drag too, whose end must reach it
    # the drag's press set it already (MouseDown1Pane), and a motion is not one; copy mode's drag end, not the root release, ends a drag
    # into it, so the mark goes as the drag starts it (audit)
    MouseDrag1Pane = ''if -F -t = "#{||:#{pane_in_mode},${app}}" { send-keys -M } { ${unpressed} ; copy-mode -M }'';
    # a triple click's press is one too (3.4 and later: the third press is TripleClick1Pane, not MouseDown1Pane; audit). A double click's is
    # not: tmux 3.8a fires DoubleClick1Pane from its click timer, 300 ms after the second press (SecondClick1Pane, passed), when its
    # release has taken it already (server-client.c, server_client_click_timer): taking it again let the next stray release through
    # (checks.tmux-bar red under load, 2026-12-23)
    DoubleClick1Pane = ''select-pane -t = ; if -F -t = "#{||:#{pane_in_mode},${app}}" { send-keys -M } { copy-mode -H ; send-keys -X select-word ; run-shell -d 0.3 ; send-keys -X copy-pipe-and-cancel }'';
    TripleClick1Pane = ''select-pane -t = ; if -F -t = "#{||:#{pane_in_mode},${app}}" { send-keys -M ; ${pressed} } { copy-mode -H ; send-keys -X select-line ; run-shell -d 0.3 ; send-keys -X copy-pipe-and-cancel }'';
    MouseDown3Pane = ''if -F -t = "#{||:${app},#{&&:#{pane_in_mode},#{?#{m/r:(copy|view)-mode,#{pane_mode}},0,1}}}" { select-pane -t = ; send-keys -M ; ${pressed} } { ${unpressed} ; ${menu} }'';
  };
  # tmux binds none of these, and an event no binding takes goes to a pane that wants the mouse (measured: the release of a click that the
  # switch kept from the program reached it); a pane in copy mode gets them as before
  releases = lib.concatMap (n: [ "MouseUp${n}Pane" "MouseDragEnd${n}Pane" ]) [ "1" "2" "3" ];
  passed = map (n: "SecondClick${n}Pane") [ "1" "2" "3" ]
    ++ [ "MouseDrag2Pane" "MouseDrag3Pane" "TripleClick2Pane" "TripleClick3Pane" ];
  # the passed motions (MouseDrag2Pane, MouseDrag3Pane) share it on purpose: a motion back into the program's pane sets it again
  pass = ''${unpressed} ; if -F -t = "#{||:#{pane_in_mode},${app}}" { send-keys -M ; ${pressed} }'';
  # the click timer's, after the release (DoubleClick1Pane, above): handed on, taking no press (audit: a right double click left it set,
  # and a tab menu item's release reached the program)
  echoed = [ "DoubleClick2Pane" "DoubleClick3Pane" ];
  echo = ''if -F -t = "#{||:#{pane_in_mode},${app}}" { send-keys -M }'';
  release = ''if -F -t = "#{&&:#{||:#{pane_in_mode},${app}},#{==:#{DANEEL_PRESSED},#{pane_id}}}" { send-keys -M } ; set-environment -gu DANEEL_PRESSED ; set-environment -gu DPD_A ; set-environment -gu DANEEL_RDOWN'';
  # tmux's own bindings of those keys, as list-keys prints them on the supported tmux: nothing in tmux puts a key back. checks.tmux-bar
  # compares the file with a fresh server. Sourced, not written into the block: tmux parses a { } block when it reads the file, even where
  # it does not run. A file's store path is its name and content: a copy of it elsewhere is the same path.
  stock = [ "source-file ${./pane-stock.conf}" "source-file ${./menu-stock.conf}" ];
  # tmux's own menus on a right press that stay bound under Daneel, as list-keys prints them (checks.tmux-bar holds the file to a fresh
  # server): a press of theirs takes DANEEL_PRESSED too, as each of Daneel's does. The undo sources the file.
  menuPresses = map
    (l:
      let m = builtins.match "bind-key +-T root ([^ ]+) +(.*)" l;
      in "bind-key -T root ${builtins.elemAt m 0} ${unpressed} \\; ${builtins.elemAt m 1}")
    (lib.filter (l: l != "") (lib.splitString "\n" (builtins.readFile ./menu-stock.conf)));
in
{
  lines = [
    "set -g @daneel_panes 1"
    # a window made from now on has none of its own; -o sets nothing where there is something
    # The hook's commands come after run-shell -C has yielded (measured on 3.8a), and by then Daneel may be off: removing the hook does not
    # take back what it queued, which ran after the undo's restore and left a title row (seen as Daneel went off at load, its status lines
    # shrinking and the windows with them). So they ask, in tmux's own if, for @daneel_panes: these lines' own switch, as they are a piece a
    # configuration may take without the bar's. Both undos unset it before anything that resizes (undo below, bar.nix undrag).
    # A hook that writes after a run-shell -C asks too (the flake's assert); window-linked's below writes at once.
    ''set-hook -g 'window-layout-changed[12]' '${ofHook ''if -F "#{@daneel_panes}" { ${unview} ; set -woq -t WINDOW @daneel_border - ; set -wF -t WINDOW pane-border-status "${titled}" }''}' ''
    # A view tab is made by one list, new-window then set-option -w @daneel_host (own.rs): window-layout-changed does not fire after it, and
    # window-linked runs after the set-option, with the new window as its target (measured on 3.7b and 3.8, 2026-12-15).
    ''set-hook -g 'window-linked[12]' 'set -woq @daneel_border - ; set -wF pane-border-status "${titled}"' ''
    unviewed
    # What each has is kept and taken off; then what is still there without it was the global one's (a format cannot tell a window's own from it).
    # `new:` is what this load took: the second pass is about that alone.
    (perWindow "#{?#{||:${mine},#{!=:#{@daneel_border},}},set -woq -t #{window_id} @daneel_border - ; ,set -w -t #{window_id} @daneel_border new:#{pane-border-status} ; set -uw -t #{window_id} pane-border-status ; }")
    (perWindow "#{?#{m:new:*,#{@daneel_border}},set -w -t #{window_id} @daneel_border #{?#{==:#{@daneel_border},new:#{pane-border-status}},-,#{s/^new.//:@daneel_border}} ; ,}")
    (perWindow "set -w -t #{window_id} pane-border-status ${titled} ; ")
    ''set -g pane-border-format "#{?${view},${viewHeader},${title}}"''
    # the press arms the pane drag (drag.nix, DPD_A); any other press and any release take it
    ''bind -n MouseDown1Control3 { ${unpressed} ; select-pane -t = ; set-environment -ghF DPD_A "#{client_name}" }''
    "bind -n MouseDown3Control3 { ${unpressed} ; set-environment -gu DPD_A ; ${menu} }"
    # a title's click, or a drag of it that did not lift (mouse.drag.enabled off), ends there
    "bind -n MouseUp1Control3 { set-environment -gu DPD_A ; ${unpressed} }"
    "bind -n MouseDragEnd1Control3 { set-environment -gu DPD_A ; ${unpressed} }"
  ] ++ lib.mapAttrsToList (k: v: "bind -n ${k} { ${lib.optionalString (isPress k) "${unpressed} ; "}${v} }") mouse ++ map (k: "bind -n ${k} { ${pass} }") passed
    ++ map (k: "bind -n ${k} { ${echo} }") echoed ++ map (k: "bind -n ${k} { ${release} }") releases ++ menuPresses;
  # nothing in tmux puts a key back; 3 is none of tmux's own control ranges
  undo = [
    "set -gu @daneel_panes"
    "set-hook -gu 'window-layout-changed[12]'"
    "set-hook -gu 'window-linked[12]'"
    # Only what Daneel set: the undo may be loaded twice, or where there never was one (audit: that took a person's own away).
    (perWindow "#{?#{||:#{!=:#{@daneel_border},},${mine}},set -uw -t #{window_id} pane-border-status ; #{?#{||:#{==:#{@daneel_border},},#{==:#{@daneel_border},-}},,set -w -t #{window_id} pane-border-status #{@daneel_border} ; }set -uw -t #{window_id} @daneel_border ; ,}")
    # and the menu's switch, which is the pane's (audit: it stayed)
    ''run-shell -C "#{S:#{W:#{P:set -pu -t #{pane_id} @daneel_noclicks ; }}}"''
    "set -gu pane-border-format"
    "unbind -q -n MouseDown1Control3"
    "unbind -q -n MouseDown3Control3"
    "unbind -q -n MouseUp1Control3"
    "unbind -q -n MouseDragEnd1Control3"
    "set-environment -gu DANEEL_PRESSED"
    "set-environment -gu DANEEL_SWAP"
  ] ++ stock ++ map (k: "unbind -q -n ${k}") (passed ++ echoed ++ releases);
  inherit title pressed;
}
